use super::{DONE, Job, Queue, QueueError, READY, REVIEW, RUNNING, Space, job_state};
use rusqlite::params;

/// Redacted, app-wide summary of stored states. Not an account listing or a live worker status.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueOverview {
    Empty,
    Queued,
    PreviouslyRunning,
    SourceBlocked,
    NeedsReview,
    Completed,
}

impl Queue {
    /// A bounded summary using indexed existence probes; never reads identifiers or file metadata.
    /// Does not change the scheduler clock, expire leases, or dispatch. A stored running state
    /// may refer to an interrupted process; a queued state says nothing about cooldown.
    pub fn overview(&self) -> Result<QueueOverview, QueueError> {
        let state = self.db.query_row(
            "SELECT CASE
                 WHEN EXISTS (SELECT 1 FROM jobs WHERE state=?1) THEN 1
                 WHEN EXISTS (SELECT 1 FROM jobs WHERE state=?2 AND source_blocked=1) THEN 2
                 WHEN EXISTS (SELECT 1 FROM jobs WHERE state=?3) THEN 3
                 WHEN EXISTS (SELECT 1 FROM jobs WHERE state=?2 AND source_blocked=0) THEN 4
                 WHEN EXISTS (SELECT 1 FROM jobs WHERE state=?4) THEN 5
                 ELSE 0 END",
            params![REVIEW, READY, RUNNING, DONE],
            |row| row.get::<_, i64>(0),
        )?;
        match state {
            0 => Ok(QueueOverview::Empty),
            1 => Ok(QueueOverview::NeedsReview),
            2 => Ok(QueueOverview::SourceBlocked),
            3 => Ok(QueueOverview::PreviouslyRunning),
            4 => Ok(QueueOverview::Queued),
            5 => Ok(QueueOverview::Completed),
            _ => Err(QueueError::CorruptState),
        }
    }


    /// Read up to 50 durable job states in a single account and room.
    /// Pass zero for the first page or the final job ID from the preceding page.
    /// Pages are not a snapshot; reload from zero to observe earlier state changes.
    /// This does not expire leases, advance the clock or grant permission to dispatch.
    pub fn list_jobs(&self, space: Space, after: i64) -> Result<Vec<Job>, QueueError> {
        if space.account <= 0 || space.room <= 0 || after < 0 {
            return Err(QueueError::InvalidInput);
        }
        let mut query = self.db.prepare(
            "SELECT id, object, checkpoint, state, source_blocked FROM jobs
             WHERE account=?1 AND space=?2 AND id>?3 ORDER BY id LIMIT 50",
        )?;
        let rows = query.query_map(params![space.account, space.room, after], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, bool>(4)?,
            ))
        })?;
        rows.map(|row| {
            let (id, object, confirmed_parts, state, blocked) = row?;
            Ok(Job {
                id,
                space,
                object,
                confirmed_parts,
                state: job_state(state, blocked)?,
            })
        })
        .collect()
    }
}
