use super::{DONE, Queue, QueueError, READY, REVIEW, record_refusal_hold, require_one};
use crate::{PartStore, Space, StoreError, TransferError, UploadPlan, UploadTarget};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

#[derive(Debug, Eq, PartialEq)]
pub enum RecoveryStep {
    RetrySafe,
    PartRecovered,
    Published,
    StillUncertain,
    Waiting,
}

impl Queue {
    /// Explicitly reconcile a scoped job using the verified plan persisted in SQLite.
    /// No snapshot path or source bytes are needed. A missing plan (including a
    /// legacy fingerprint-only job) never triggers store inspection or replay.
    pub fn reconcile_saved_upload(
        &mut self,
        space: Space,
        id: i64,
        store: &mut impl PartStore,
        clock: impl Fn() -> i64,
    ) -> Result<RecoveryStep, TransferError> {
        let plan = self
            .load_upload_plan(space, id)?
            .ok_or(TransferError::MissingSavedPlan)?;
        self.reconcile_upload(space, id, &plan, store, clock)
    }

    /// Reconcile the one operation that could have reached the store after the last
    /// checkpoint. Never retry based on a timeout, a partial lookup, or a mismatch.
    pub fn reconcile_upload(
        &mut self,
        space: Space,
        id: i64,
        plan: &UploadPlan,
        store: &mut impl PartStore,
        clock: impl Fn() -> i64,
    ) -> Result<RecoveryStep, TransferError> {
        let Some((target, checkpoint, generation)) =
            self.review_target(space, id, plan, clock())?
        else {
            return Ok(RecoveryStep::Waiting);
        };
        let ordinal = usize::try_from(checkpoint).map_err(|_| QueueError::CorruptState)?;
        let parts = plan.manifest().parts();
        let result = if let Some(part) = parts.get(ordinal) {
            store.inspect_part(target, ordinal, *part)
        } else if ordinal == parts.len() {
            store.inspect_publication(target, plan.manifest())
        } else {
            return Err(QueueError::CorruptState.into());
        };
        let (state, next, step) = match result {
            Ok(crate::StoreProof::Absent) => (READY, checkpoint, RecoveryStep::RetrySafe),
            Ok(crate::StoreProof::Exact) if ordinal < parts.len() => {
                (READY, checkpoint + 1, RecoveryStep::PartRecovered)
            }
            Ok(crate::StoreProof::Exact) => (DONE, checkpoint, RecoveryStep::Published),
            Ok(crate::StoreProof::Unknown) | Err(StoreError::Uncertain) => {
                return Ok(RecoveryStep::StillUncertain);
            }
            Err(StoreError::FloodWait(seconds)) => {
                self.hold_recovery(clock(), seconds.get())?;
                return Ok(RecoveryStep::Waiting);
            }
        };
        let (tx, _) = self.at_time(clock())?;
        require_one(
            tx.execute(
                "UPDATE jobs SET state=?1, checkpoint=?2, generation=generation+1
             WHERE id=?3 AND account=?4 AND space=?5 AND state=?6 AND generation=?7",
                params![
                    state,
                    next,
                    id,
                    space.account,
                    space.room,
                    REVIEW,
                    generation
                ],
            )
            .map_err(QueueError::from)?,
        )?;
        tx.commit().map_err(QueueError::from)?;
        Ok(step)
    }

    fn review_target(
        &mut self,
        space: Space,
        id: i64,
        plan: &UploadPlan,
        now: i64,
    ) -> Result<Option<(UploadTarget, i64, i64)>, TransferError> {
        let (tx, cooldown) = self.at_time(now)?;
        if now < cooldown || cooldown == i64::MAX {
            tx.commit().map_err(QueueError::from)?;
            return Ok(None);
        }
        let found = tx
            .query_row(
                "SELECT object, checkpoint, generation, upload_plan FROM jobs
             WHERE id=?1 AND account=?2 AND space=?3 AND state=?4",
                params![id, space.account, space.room, REVIEW],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get::<_, Option<Vec<u8>>>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(QueueError::from)?;
        let (object, checkpoint, generation, stored) = found.ok_or(QueueError::StaleLease)?;
        if stored.as_deref() != Some(plan.fingerprint()) {
            return Err(TransferError::PlanChanged);
        }
        tx.commit().map_err(QueueError::from)?;
        let target = UploadTarget {
            space,
            object,
            job_id: id,
        };
        Ok(Some((target, checkpoint, generation)))
    }

    fn hold_recovery(&mut self, now: i64, seconds: u64) -> Result<(), QueueError> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        record_refusal_hold(&tx, now, i64::try_from(seconds).unwrap_or(i64::MAX))?;
        tx.commit()?;
        Ok(())
    }
}
