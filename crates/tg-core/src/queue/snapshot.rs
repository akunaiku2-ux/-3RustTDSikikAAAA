mod audit;

use super::{Lease, Queue, QueueError, READY, RUNNING, Space, UploadStep, require_one};
use crate::manifest::MAX_PARTS;
use crate::transfer::CheckedPart;
use crate::{Manifest, PartStore, TransferError, UploadPlan};
pub use audit::{SnapshotAudit, SnapshotReferencePage};
use rusqlite::{OptionalExtension, params};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
pub struct SnapshotPolicy {
    pub part_bytes: NonZeroU64,
    /// Hard limit on bytes copied for this snapshot, not an aggregate cache quota.
    /// The manifest part limit can lower the effective cap.
    pub max_bytes: u64,
}

impl Queue {
    /// Stage a copy under a named app-private root whose parent already exists and
    /// has been durably established. The same root must be reused by
    /// the worker; callers must prevent concurrent modification of finished snapshots.
    /// Cancellation is cooperative between reads and before the final link. A failed
    /// insert can leave an unreferenced complete file; never delete it on ambiguous commit.
    pub fn enqueue_snapshot_upload(
        &self,
        root: &Path,
        space: Space,
        object: i64,
        source: impl Read,
        policy: SnapshotPolicy,
        keep_going: impl FnMut() -> bool,
    ) -> Result<i64, TransferError> {
        if space.account <= 0 || space.room <= 0 || object <= 0 {
            return Err(QueueError::InvalidInput.into());
        }
        let (key, plan) = self.stage_snapshot(root, space, source, policy, keep_going, None)?;
        let id = self
            .db
            .query_row(
                "INSERT INTO jobs (account, space, object, upload_plan, plan_bytes, snapshot_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) RETURNING id",
                params![
                    space.account,
                    space.room,
                    object,
                    plan.fingerprint(),
                    plan.encode(),
                    key
                ],
                |row| row.get(0),
            )
            .map_err(QueueError::from)?;
        Ok(id)
    }

    fn stage_snapshot(
        &self,
        root: &Path,
        space: Space,
        source: impl Read,
        policy: SnapshotPolicy,
        mut keep_going: impl FnMut() -> bool,
        expected: Option<&Manifest>,
    ) -> Result<(String, UploadPlan), TransferError> {
        check_cancel(&mut keep_going)?;
        let key: String = self
            .db
            .query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))
            .map_err(QueueError::from)?;
        let target = snapshot_path(root, space, &key)?;
        let dir = target.parent().ok_or(QueueError::CorruptState)?;
        let dirs = snapshot_directories(dir, root)?;
        if !fs::metadata(dirs[3])?.is_dir() {
            return Err(QueueError::InvalidInput.into());
        }
        fs::create_dir_all(dir)?;
        let stage = target.with_extension("partial");
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(&stage)?;
        let cleanup = RemovePartial(Some(stage));
        let mut file = file;
        let plan = UploadPlan::scan(
            StagingReader {
                source,
                file: &mut file,
                remaining: policy
                    .max_bytes
                    .min(policy.part_bytes.get().saturating_mul(MAX_PARTS as u64)),
                keep_going: &mut keep_going,
            },
            policy.part_bytes,
        )?;
        if expected.is_some_and(|manifest| manifest != plan.manifest()) {
            return Err(TransferError::PartMismatch);
        }
        file.sync_all()?;
        drop(file);
        check_cancel(&mut keep_going)?;
        let staged = cleanup
            .0
            .as_deref()
            .ok_or(io::Error::other("staging path already unlinked"))?;
        fs::hard_link(staged, &target)?;
        cleanup.unlink()?;
        // Commit the file name and its directory ancestry before publishing the
        // SQLite reference. On failure, retain the linked file, not a reference.
        sync_snapshot_directories(dirs, |dir| File::open(dir)?.sync_all())?;
        Ok((key, plan))
    }

    /// Perform at most one store operation using the snapshot pinned to the lease.
    /// Missing, non-regular, or mismatched input fails before store I/O. The caller
    /// must not modify snapshots; preflight is not protection from concurrent mutation.
    pub fn snapshot_upload_step(
        &mut self,
        root: &Path,
        lease: &Lease,
        store: &mut impl PartStore,
        clock: impl Fn() -> i64,
    ) -> Result<UploadStep, TransferError> {
        self.snapshot_upload_step_cancellable(root, lease, store, clock, || true)
    }

    pub(super) fn snapshot_upload_step_cancellable(
        &mut self,
        root: &Path,
        lease: &Lease,
        store: &mut impl PartStore,
        clock: impl Fn() -> i64,
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<UploadStep, TransferError> {
        self.check_owner(lease)?;
        let job = lease.job();
        let key = lease
            .snapshot_key
            .as_deref()
            .ok_or(QueueError::InvalidInput)?;
        let plan = self
            .load_upload_plan(job.space, job.id)?
            .ok_or(QueueError::CorruptState)?;
        self.check_upload(lease, &plan, clock())?;
        let path = snapshot_path(root, job.space, key)?;
        let mut file = match verify_source(&path, &plan, job.confirmed_parts, &mut keep_going) {
            Err(TransferError::Cancelled) => {
                self.release_snapshot_claim(lease, clock())?;
                return Err(TransferError::Cancelled);
            }
            Ok(file) => file,
            Err(error @ (TransferError::Source(_) | TransferError::PartMismatch)) => {
                self.block_source(lease, clock())?;
                return Err(error);
            }
            Err(error) => return Err(error),
        };
        self.run_upload_step(lease, &plan, &mut file, store, clock, keep_going)
    }

    /// Return an active snapshot lease to Ready only when its durable guard proves
    /// dispatch never started. This preserves the checkpoint and any global hold.
    /// Expired, foreign, previously dispatched, or unguarded leases are not released.
    pub fn release_snapshot_claim(&mut self, lease: &Lease, now: i64) -> Result<(), QueueError> {
        self.check_owner(lease)?;
        let (tx, _) = self.at_time(now)?;
        require_one(tx.execute(
            "UPDATE jobs SET state=?1, lease_until=NULL, guarded_claim=0
             WHERE id=?2 AND generation=?3 AND state=?4 AND lease_until>?5
             AND guarded_claim=1 AND store_started=0",
            params![READY, lease.job.id, lease.generation, RUNNING, now],
        )?)?;
        tx.commit()?;
        Ok(())
    }

    fn block_source(&mut self, lease: &Lease, now: i64) -> Result<(), QueueError> {
        let (tx, _) = self.at_time(now)?;
        require_one(tx.execute(
            "UPDATE jobs SET state=?1, lease_until=NULL, source_blocked=1, guarded_claim=0
             WHERE id=?2 AND generation=?3 AND state=?4 AND lease_until>?5
             AND store_started=0 AND snapshot_key IS NOT NULL",
            params![READY, lease.job.id, lease.generation, RUNNING, now],
        )?)?;
        tx.commit()?;
        Ok(())
    }

    /// Requeue a local-only failure after the trusted snapshot adapter restored the file.
    /// Checks every ordinal against the immutable plan before requeueing, without
    /// touching the store or clock. The trusted adapter must keep the file stable.
    pub fn resume_repaired_snapshot(
        &self,
        root: &Path,
        space: Space,
        id: i64,
    ) -> Result<(), TransferError> {
        let saved = self.blocked_snapshot(space, id)?;
        let plan = self
            .load_upload_plan(space, id)?
            .ok_or(QueueError::CorruptState)?;
        let path = snapshot_path(root, space, &saved.key)?;
        let dir = path.parent().ok_or(QueueError::CorruptState)?;
        let mut file = open_snapshot_source(&path, plan.manifest())?;
        for part in plan.manifest().parts() {
            verify_part(&mut file, *part, &mut || true)?;
        }
        if file.read(&mut [0])? != 0 {
            return Err(TransferError::PartMismatch);
        }
        file.sync_all()?;
        sync_snapshot_directories(snapshot_directories(dir, root)?, |dir| {
            File::open(dir)?.sync_all()
        })?;
        self.requeue_snapshot(space, id, &saved, &saved.key)?;
        Ok(())
    }

    /// Repair a locally blocked upload with a new private copy of the exact same data.
    /// Validates the entire replacement against the pinned manifest. This never changes
    /// the checkpoint, overwrites a snapshot, or replays an operation awaiting store proof.
    /// The superseded file and a fully staged copy from an abandoned commit are retained
    /// for future coordinated collection. The caller supplies only a byte stream.
    pub fn repair_snapshot_upload(
        &self,
        root: &Path,
        space: Space,
        id: i64,
        source: impl Read,
        keep_going: impl FnMut() -> bool,
    ) -> Result<(), TransferError> {
        let saved = self.blocked_snapshot(space, id)?;
        let plan = self
            .load_upload_plan(space, id)?
            .ok_or(QueueError::CorruptState)?;
        let manifest = plan.manifest();
        // The first part length defines the split for multipart manifests. For an
        // empty manifest any nonzero chunk size yields the same empty manifest.
        let part_bytes = manifest
            .parts()
            .first()
            .and_then(|part| NonZeroU64::new(part.bytes))
            .unwrap_or(NonZeroU64::MIN);
        let policy = SnapshotPolicy {
            part_bytes,
            max_bytes: manifest.bytes(),
        };
        let (key, _) =
            self.stage_snapshot(root, space, source, policy, keep_going, Some(manifest))?;
        self.requeue_snapshot(space, id, &saved, &key)?;
        Ok(())
    }

    fn blocked_snapshot(&self, space: Space, id: i64) -> Result<BlockedSnapshot, QueueError> {
        self.db
            .query_row(
                "SELECT snapshot_key, checkpoint, generation FROM jobs
                 WHERE id=?1 AND account=?2 AND space=?3 AND state=?4 AND source_blocked=1",
                params![id, space.account, space.room, READY],
                |row| {
                    Ok(BlockedSnapshot {
                        key: row.get(0)?,
                        checkpoint: row.get(1)?,
                        generation: row.get(2)?,
                    })
                },
            )
            .optional()?
            .ok_or(QueueError::StaleLease)
    }

    fn requeue_snapshot(
        &self,
        space: Space,
        id: i64,
        saved: &BlockedSnapshot,
        replacement_key: &str,
    ) -> Result<(), QueueError> {
        require_one(self.db.execute(
            "UPDATE jobs SET snapshot_key=?1, source_blocked=0, generation=generation+1
             WHERE id=?2 AND account=?3 AND space=?4 AND state=?5 AND source_blocked=1
             AND generation=?6 AND checkpoint=?7 AND snapshot_key=?8",
            params![
                replacement_key,
                id,
                space.account,
                space.room,
                READY,
                saved.generation,
                saved.checkpoint,
                saved.key
            ],
        )?)
    }
}

struct BlockedSnapshot {
    key: String,
    checkpoint: i64,
    generation: i64,
}

fn verify_source(
    path: &Path,
    plan: &UploadPlan,
    checkpoint: i64,
    keep_going: &mut impl FnMut() -> bool,
) -> Result<File, TransferError> {
    if !keep_going() {
        return Err(TransferError::Cancelled);
    }
    let mut file = open_snapshot_source(path, plan.manifest())?;
    let ordinal = usize::try_from(checkpoint).map_err(|_| QueueError::CorruptState)?;
    let parts = plan.manifest().parts();
    if let Some(part) = parts.get(ordinal).copied() {
        file.seek(SeekFrom::Start(plan.offset(ordinal)))?;
        verify_part(&mut file, part, keep_going)?;
    } else if ordinal != parts.len() {
        return Err(QueueError::CorruptState.into());
    }
    Ok(file)
}

fn open_snapshot_source(path: &Path, manifest: &Manifest) -> Result<File, TransferError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() != manifest.bytes() {
        return Err(TransferError::PartMismatch);
    }
    Ok(File::open(path)?)
}

fn verify_part(
    file: &mut File,
    part: crate::Part,
    keep_going: &mut impl FnMut() -> bool,
) -> Result<(), TransferError> {
    let mut checked = CheckedPart::new(file, part);
    let mut buffer = [0; 8192];
    loop {
        if !keep_going() {
            return Err(TransferError::Cancelled);
        }
        match checked.read(&mut buffer) {
            Ok(0) => break,
            Ok(_) => (),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => (),
            Err(error) => return Err(error.into()),
        }
    }
    checked.verify()
}

fn snapshot_path(root: &Path, space: Space, key: &str) -> Result<PathBuf, QueueError> {
    if !valid_snapshot_key(key) {
        return Err(QueueError::CorruptState);
    }
    Ok(root
        .join(space.account.to_string())
        .join(space.room.to_string())
        .join(key))
}

fn valid_snapshot_key(key: &str) -> bool {
    key.len() == 32
        && key
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn snapshot_directories<'a>(room: &'a Path, root: &'a Path) -> Result<[&'a Path; 4], QueueError> {
    let account = room.parent().ok_or(QueueError::CorruptState)?;
    let anchor = root.parent().ok_or(QueueError::InvalidInput)?;
    if root.file_name().is_none() {
        return Err(QueueError::InvalidInput);
    }
    let anchor = if anchor.as_os_str().is_empty() {
        Path::new(".")
    } else {
        anchor
    };
    Ok([room, account, root, anchor])
}

fn sync_snapshot_directories(
    directories: [&Path; 4],
    mut sync: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<()> {
    for dir in directories {
        sync(dir)?;
    }
    Ok(())
}

struct RemovePartial(Option<PathBuf>);

impl RemovePartial {
    fn unlink(mut self) -> io::Result<()> {
        let path = self
            .0
            .take()
            .ok_or_else(|| io::Error::other("staging path already unlinked"))?;
        if let Err(error) = fs::remove_file(&path) {
            self.0 = Some(path);
            return Err(error);
        }
        Ok(())
    }
}

impl Drop for RemovePartial {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            let _cleanup = fs::remove_file(path);
        }
    }
}

fn check_cancel(keep_going: &mut impl FnMut() -> bool) -> io::Result<()> {
    if keep_going() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "snapshot cancelled",
        ))
    }
}

struct StagingReader<'a, R, F> {
    source: R,
    file: &'a mut File,
    remaining: u64,
    keep_going: &'a mut F,
}

impl<R: Read, F: FnMut() -> bool> Read for StagingReader<'_, R, F> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        // At the limit, read just one byte to distinguish exact fit from overflow.
        let allowed = self.remaining.max(1).min(output.len() as u64) as usize;
        let bytes = loop {
            check_cancel(self.keep_going)?;
            match self.source.read(&mut output[..allowed]) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => break result?,
            }
        };
        if bytes == 0 {
            return Ok(0);
        }
        if self.remaining == 0 {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "snapshot exceeds byte limit",
            ));
        }
        check_cancel(self.keep_going)?;
        self.file.write_all(&output[..bytes])?;
        self.remaining -= bytes as u64;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_staging_name_preserves_the_published_snapshot() -> io::Result<()> {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::{SystemTime, UNIX_EPOCH};

        static NEXT: AtomicU64 = AtomicU64::new(0);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "tg-cloud-snapshot-cleanup-{}-{timestamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&directory)?;
        let stage = directory.join("part.partial");
        let published = directory.join("part");
        fs::write(&stage, b"verified snapshot")?;
        fs::hard_link(&stage, &published)?;

        RemovePartial(Some(stage.clone())).unlink()?;

        assert!(!stage.exists());
        assert_eq!(fs::read(&published)?, b"verified snapshot");
        fs::remove_file(published)?;
        fs::remove_dir(directory)
    }

    #[test]
    fn directory_sync_is_bottom_up_and_stops_at_first_failure() -> io::Result<()> {
        let root = Path::new("fixtures/snapshots");
        let room = root.join("1/2");
        let dirs = snapshot_directories(&room, root).map_err(io::Error::other)?;
        let mut synced = Vec::new();
        sync_snapshot_directories(dirs, |dir| {
            synced.push(dir.to_owned());
            Ok(())
        })?;
        assert_eq!(
            synced,
            [
                room,
                root.join("1"),
                root.to_owned(),
                PathBuf::from("fixtures"),
            ]
        );
        let mut calls = 0;
        let dirs = snapshot_directories(&synced[0], root).map_err(io::Error::other)?;
        let result = sync_snapshot_directories(dirs, |_| {
            calls += 1;
            if calls == 2 {
                Err(io::Error::other("directory sync fixture failure"))
            } else {
                Ok(())
            }
        });
        assert!(result.is_err());
        assert_eq!(calls, 2);
        Ok(())
    }
}
