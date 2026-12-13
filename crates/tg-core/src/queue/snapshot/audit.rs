use super::{Queue, QueueError, Space, TransferError, valid_snapshot_key};
use rusqlite::params;
use std::fs;
use std::io;
use std::num::NonZeroUsize;
use std::path::Path;

const MAX_SAMPLE: usize = 128;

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
        let account = root.join(space.account.to_string());
        let room = account.join(space.room.to_string());
        for dir in [root, &account, &room] {
            match fs::symlink_metadata(dir) {
                Ok(metadata) if metadata.is_dir() => (),
                Ok(_) => return Err(QueueError::InvalidInput.into()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Ok(SnapshotAudit::default());
                }
                Err(error) => return Err(error.into()),
            }
        }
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
}
