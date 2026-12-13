use super::{Job, Queue, QueueError, Space, job_state};
use rusqlite::params;

impl Queue {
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
