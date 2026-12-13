use super::{Queue, QueueError, Space, TransferError, valid_snapshot_key};
use rusqlite::params;
use std::fs;
use std::io;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

const MAX_SAMPLE: usize = 128;
const REFERENCE_PAGE: usize = 50;

/// Read-only sample of a single private snapshot directory. Counts are not exact
/// totals when truncated, and never authorize deletion or certify file integrity.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SnapshotAudit {
    pub referenced: usize,
    /// A final filename with no reference at the instant it was checked. It may
    /// still belong to a concurrent enqueue/repair whose commit is not yet visible.
    pub unreferenced_at_read: usize,
    pub staging: usize,
    pub unexpected: usize,
    pub truncated: bool,
}

/// Metadata-only observations of references on one page of jobs in a scope.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SnapshotReferencePage {
    pub jobs_examined: usize,
    pub regular_file: usize,
    pub missing: usize,
    pub not_regular: usize,
    /// Opaque pagination cursor, not a file key or permission to modify a job.
    pub next_after: Option<i64>,
}

impl Queue {
    /// Observe up to 128 entries in an explicitly selected scope, with at most
    /// one indexed SQLite lookup per entry. No identifiers or paths are returned.
    /// Missing directories yield an empty sample. A sample is in filesystem order,
    /// not a cursor or consistent view across concurrent filesystem/SQLite changes.
    /// The private root and its ancestors must be trusted and stable.
    pub fn audit_snapshots(
        &self,
        root: &Path,
        space: Space,
        budget: NonZeroUsize,
    ) -> Result<SnapshotAudit, TransferError> {
        if space.account <= 0 || space.room <= 0 || budget.get() > MAX_SAMPLE {
            return Err(QueueError::InvalidInput.into());
        }
        let Some(room) = find_snapshot_room(root, space)? else {
            return Ok(SnapshotAudit::default());
        };
        let mut refs = self
            .db
            .prepare(
                "SELECT EXISTS (SELECT 1 FROM jobs WHERE account=?1 AND space=?2 AND snapshot_key=?3)",
            )
            .map_err(QueueError::from)?;
        let mut sample = SnapshotAudit::default();
        for (index, entry) in fs::read_dir(room)?.enumerate() {
            let entry = entry?;
            if index == budget.get() {
                sample.truncated = true;
                break;
            }
            let filename = entry.file_name();
            let Some(filename) = filename.to_str() else {
                sample.unexpected += 1;
                continue;
            };
            if !entry.file_type()?.is_file() {
                sample.unexpected += 1;
            } else if valid_snapshot_key(filename) {
                let referenced = refs
                    .query_row(params![space.account, space.room, filename], |row| {
                        row.get::<_, bool>(0)
                    })
                    .map_err(QueueError::from)?;
                if referenced {
                    sample.referenced += 1;
                } else {
                    sample.unreferenced_at_read += 1;
                }
            } else if filename
                .strip_suffix(".partial")
                .is_some_and(valid_snapshot_key)
            {
                sample.staging += 1;
            } else {
                sample.unexpected += 1;
            }
        }
        Ok(sample)
    }

    /// Scan the next 50 job slots in one account/room (pass zero for the first page).
    /// Scope keys are loaded in one indexed query and released before filesystem I/O.
    /// Report only file presence/type and a cursor; no hashing, repairs or clock changes.
    /// Rows and filesystem are not a consistent snapshot. Re-read from zero to notice
    /// changes on earlier pages. A regular file is not evidence of valid contents.
    pub fn snapshot_reference_page(
        &self,
        root: &Path,
        space: Space,
        after: i64,
    ) -> Result<SnapshotReferencePage, TransferError> {
        if space.account <= 0 || space.room <= 0 || after < 0 {
            return Err(QueueError::InvalidInput.into());
        }
        let mut jobs = self.reference_keys(space, after)?;
        let more = jobs.len() > REFERENCE_PAGE;
        jobs.truncate(REFERENCE_PAGE);
        let mut page = SnapshotReferencePage {
            jobs_examined: jobs.len(),
            next_after: jobs.last().filter(|_| more).map(|(id, _)| *id),
            ..SnapshotReferencePage::default()
        };
        let mut keys = jobs.into_iter().filter_map(|(_, key)| key).peekable();
        if keys.peek().is_none() {
            return Ok(page);
        }
        let room = find_snapshot_room(root, space)?;
        for key in keys {
            if !valid_snapshot_key(&key) {
                return Err(QueueError::CorruptState.into());
            }
            let Some(room) = &room else {
                page.missing += 1;
                continue;
            };
            match fs::symlink_metadata(room.join(key)) {
                Ok(metadata) if metadata.is_file() => page.regular_file += 1,
                Ok(_) => page.not_regular += 1,
                Err(error) if error.kind() == io::ErrorKind::NotFound => page.missing += 1,
                Err(error) => return Err(error.into()),
            }
        }
        Ok(page)
    }

    fn reference_keys(
        &self,
        space: Space,
        after: i64,
    ) -> Result<Vec<(i64, Option<String>)>, QueueError> {
        let mut query = self.db.prepare(
            "SELECT id, snapshot_key FROM jobs WHERE account=?1 AND space=?2 AND id>?3
             ORDER BY id LIMIT ?4",
        )?;
        let rows = query.query_map(
            params![space.account, space.room, after, REFERENCE_PAGE as i64 + 1],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        rows.collect::<Result<_, _>>().map_err(QueueError::from)
    }
}

fn find_snapshot_room(root: &Path, space: Space) -> Result<Option<PathBuf>, TransferError> {
    let account = root.join(space.account.to_string());
    let room = account.join(space.room.to_string());
    for dir in [root, &account, &room] {
        match fs::symlink_metadata(dir) {
            Ok(metadata) if metadata.is_dir() => (),
            Ok(_) => return Err(QueueError::InvalidInput.into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(Some(room))
}
