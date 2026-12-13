use super::{Lease, Queue, QueueError, READY, RUNNING, Space, UploadStep, require_one};
use crate::transfer::CheckedPart;
use crate::{PartStore, TransferError, UploadPlan};
use rusqlite::{OptionalExtension, params};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
pub struct SnapshotPolicy {
    pub part_bytes: NonZeroU64,
    /// Hard limit on bytes copied for this snapshot, not an aggregate cache quota.
    pub max_bytes: u64,
}

impl Queue {
    /// Stage a copy under a trusted, app-private root. The same root must be reused by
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
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<i64, TransferError> {
        if space.account <= 0 || space.room <= 0 || object <= 0 {
            return Err(QueueError::InvalidInput.into());
        }
        check_cancel(&mut keep_going)?;
        let key: String = self
            .db
            .query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))
            .map_err(QueueError::from)?;
        let target = snapshot_path(root, space, &key)?;
        let dir = target.parent().ok_or(QueueError::CorruptState)?;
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
        let cleanup = RemovePartial(stage);
        let mut file = file;
        let plan = UploadPlan::scan(
            StagingReader {
                source,
                file: &mut file,
                remaining: policy.max_bytes,
                keep_going: &mut keep_going,
            },
            policy.part_bytes,
        )?;
        file.sync_all()?;
        drop(file);
        check_cancel(&mut keep_going)?;
        fs::hard_link(&cleanup.0, &target)?;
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
        let mut file = match verify_source(&path, &plan, job.confirmed_parts) {
            Ok(file) => file,
            Err(error @ (TransferError::Source(_) | TransferError::PartMismatch)) => {
                self.block_source(lease, clock())?;
                return Err(error);
            }
            Err(error) => return Err(error),
        };
        self.run_upload_step(lease, &plan, &mut file, store, clock)
    }

    fn block_source(&mut self, lease: &Lease, now: i64) -> Result<(), QueueError> {
        let (tx, _) = self.at_time(now)?;
        require_one(tx.execute(
            "UPDATE jobs SET state=?1, lease_until=NULL, source_blocked=1
             WHERE id=?2 AND generation=?3 AND state=?4 AND lease_until>?5
             AND store_started=0 AND snapshot_key IS NOT NULL",
            params![READY, lease.job.id, lease.generation, RUNNING, now],
        )?)?;
        tx.commit()?;
        Ok(())
    }

    /// Requeue a local-only failure after the trusted snapshot adapter restored the file.
    /// Checks scope, immutable plan and the current ordinal without touching store or clock.
    pub fn resume_repaired_snapshot(
        &self,
        root: &Path,
        space: Space,
        id: i64,
    ) -> Result<(), TransferError> {
        let saved = self
            .db
            .query_row(
                "SELECT snapshot_key, checkpoint, generation FROM jobs
                 WHERE id=?1 AND account=?2 AND space=?3 AND state=?4 AND source_blocked=1",
                params![id, space.account, space.room, READY],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(QueueError::from)?;
        let (key, checkpoint, generation) = saved.ok_or(QueueError::StaleLease)?;
        let plan = self
            .load_upload_plan(space, id)?
            .ok_or(QueueError::CorruptState)?;
        verify_source(&snapshot_path(root, space, &key)?, &plan, checkpoint)?;
        require_one(
            self.db
                .execute(
                    "UPDATE jobs SET source_blocked=0, generation=generation+1
             WHERE id=?1 AND account=?2 AND space=?3 AND state=?4 AND source_blocked=1
             AND generation=?5 AND checkpoint=?6 AND snapshot_key=?7",
                    params![
                        id,
                        space.account,
                        space.room,
                        READY,
                        generation,
                        checkpoint,
                        key
                    ],
                )
                .map_err(QueueError::from)?,
        )?;
        Ok(())
    }
}

fn verify_source(path: &Path, plan: &UploadPlan, checkpoint: i64) -> Result<File, TransferError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() != plan.manifest().bytes() {
        return Err(TransferError::PartMismatch);
    }
    let mut file = File::open(path)?;
    let ordinal = usize::try_from(checkpoint).map_err(|_| QueueError::CorruptState)?;
    let parts = plan.manifest().parts();
    if let Some(part) = parts.get(ordinal).copied() {
        file.seek(SeekFrom::Start(plan.offset(ordinal)))?;
        let mut checked = CheckedPart::new(&mut file, part);
        io::copy(&mut checked, &mut io::sink())?;
        checked.verify()?;
    } else if ordinal != parts.len() {
        return Err(QueueError::CorruptState.into());
    }
    Ok(file)
}

fn snapshot_path(root: &Path, space: Space, key: &str) -> Result<PathBuf, QueueError> {
    if key.len() != 32
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(QueueError::CorruptState);
    }
    Ok(root
        .join(space.account.to_string())
        .join(space.room.to_string())
        .join(key))
}

struct RemovePartial(PathBuf);

impl Drop for RemovePartial {
    fn drop(&mut self) {
        let _cleanup = fs::remove_file(&self.0);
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
        check_cancel(self.keep_going)?;
        if self.remaining == 0 {
            // Distinguish exact fit from a too-large source. Do not copy the probe byte.
            return match self.source.read(&mut output[..1])? {
                0 => Ok(0),
                _ => Err(io::Error::new(
                    io::ErrorKind::FileTooLarge,
                    "snapshot exceeds byte limit",
                )),
            };
        }
        let allowed = self.remaining.min(output.len() as u64) as usize;
        let bytes = self.source.read(&mut output[..allowed])?;
        self.file.write_all(&output[..bytes])?;
        self.remaining -= bytes as u64;
        Ok(bytes)
    }
}
