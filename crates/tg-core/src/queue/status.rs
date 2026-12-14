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

/// Redacted state counts for one screen. Two indexed aggregate reads; no identifiers,
/// titles, sizes or times leave SQLite. A stored `running` row may predate a process
/// death, so it is reported as "last recorded active", not as live work.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueueCounts {
    pub ready: u32,
    pub running: u32,
    pub done: u32,
    pub needs_review: u32,
    pub source_blocked: u32,
    pub done_bytes: u64,
}

impl Queue {
    pub fn counts(&self) -> Result<QueueCounts, QueueError> {
        let totals: (i64, i64, i64, i64, i64) = self.db.query_row(
            "SELECT
                 COALESCE(SUM(state=?1), 0),
                 COALESCE(SUM(state=?2), 0),
                 COALESCE(SUM(state=?3), 0),
                 COALESCE(SUM(state=?4), 0),
                 COALESCE(SUM(state=?1 AND source_blocked=1), 0)
             FROM jobs",
            params![READY, RUNNING, DONE, REVIEW],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )?;
        let non_negative = |value: i64| u64::try_from(value).unwrap_or(0);
        Ok(QueueCounts {
            ready: count(non_negative(totals.0).saturating_sub(non_negative(totals.4))),
            source_blocked: count(non_negative(totals.4)),
            running: count(non_negative(totals.1)),
            done: count(non_negative(totals.2)),
            needs_review: count(non_negative(totals.3)),
            done_bytes: self.done_bytes()?,
        })
    }

    /// Sum verified total lengths of completed plans. The plan encoding is the private
    /// v1 record list (one version byte, then 40-byte length/hash records), so it is
    /// decoded here in Rust rather than guessed in SQL. Malformed bytes are ignored.
    fn done_bytes(&self) -> Result<u64, QueueError> {
        let mut query = self
            .db
            .prepare("SELECT plan_bytes FROM jobs WHERE state=?1 AND plan_bytes IS NOT NULL")?;
        let rows = query.query_map(params![DONE], |row| row.get::<_, Vec<u8>>(0))?;
        let mut total = 0_u64;
        for plan in rows {
            total = total.saturating_add(plan_bytes_total(&plan?));
        }
        Ok(total)
    }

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

fn count(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn plan_bytes_total(plan: &[u8]) -> u64 {
    let Some((&1, records)) = plan.split_first() else {
        return 0;
    };
    records
        .as_chunks::<40>()
        .0
        .iter()
        .filter_map(|record| <[u8; 8]>::try_from(&record[..8]).ok())
        .fold(0_u64, |sum, bytes| {
            sum.saturating_add(u64::from_be_bytes(bytes))
        })
}
