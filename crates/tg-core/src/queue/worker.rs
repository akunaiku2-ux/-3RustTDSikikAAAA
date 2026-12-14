use super::{Job, Lease, Queue, QueueError, READY, REVIEW, RUNNING, UploadStep};
use crate::{PartStore, TransferError};
use rusqlite::{Transaction, params};
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotIdle {
    /// There are no runnable jobs. Finished and locally blocked sources do not count.
    NoRunnableJob,
    ActiveLease,
    AwaitingReview,
    /// No dispatch before this clock value. `i64::MAX` is an indefinite hold.
    CoolingDown {
        until: i64,
    },
    /// The next ready job needs its own source adapter; the worker must not skip it.
    OtherJobAtHead,
}

#[derive(Debug)]
pub enum SnapshotTick {
    /// The caller requested cancellation before claiming. No clock or queue update.
    Cancelled,
    Idle(SnapshotIdle),
    /// `job` describes the claimed job before this step; query the queue for its new state.
    Attempt {
        job: Job,
        outcome: Result<UploadStep, TransferError>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ClaimMode {
    Any,
    SnapshotOnly,
}

pub(super) enum Dispatch {
    Claimed(Lease),
    Idle(SnapshotIdle),
}

impl Queue {
    /// Run one synchronous worker tick. Use a blocking worker, the same private root
    /// as enqueue, and the queue's established monotonic clock/time units.
    /// This claims at most one job and makes at most one store call. It does not sleep,
    /// retry, reconcile, or bypass an older job requiring a different source adapter.
    pub fn tick_snapshot(
        &mut self,
        root: &Path,
        store: &mut impl PartStore,
        lease_seconds: i64,
        clock: impl Fn() -> i64,
    ) -> Result<SnapshotTick, QueueError> {
        self.tick_snapshot_cancellable(root, store, lease_seconds, clock, || true)
    }

    /// Stop before claim or before the durable store-dispatch marker. After the
    /// marker, the normal store result and recovery rules apply without polling
    /// cancellation. The callback cannot interrupt blocking I/O already underway.
    pub fn tick_snapshot_cancellable(
        &mut self,
        root: &Path,
        store: &mut impl PartStore,
        lease_seconds: i64,
        clock: impl Fn() -> i64,
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<SnapshotTick, QueueError> {
        if !keep_going() {
            return Ok(SnapshotTick::Cancelled);
        }
        match self.claim_at(clock(), lease_seconds, ClaimMode::SnapshotOnly)? {
            Dispatch::Idle(reason) => Ok(SnapshotTick::Idle(reason)),
            Dispatch::Claimed(lease) => Ok(SnapshotTick::Attempt {
                job: lease.job(),
                outcome: self
                    .snapshot_upload_step_cancellable(root, &lease, store, clock, keep_going),
            }),
        }
    }
}

/// Observe the scheduler in the same write transaction as the failed claim.
/// Cooldown is checked separately and has priority over these reasons.
pub(super) fn idle_reason(tx: &Transaction<'_>) -> Result<SnapshotIdle, QueueError> {
    let reason = tx.query_row(
        "SELECT CASE
             WHEN EXISTS (SELECT 1 FROM jobs WHERE state=?1) THEN 1
             WHEN EXISTS (SELECT 1 FROM jobs WHERE state=?2) THEN 2
             WHEN EXISTS (SELECT 1 FROM jobs WHERE state=?3 AND source_blocked=0) THEN 3
             ELSE 0 END",
        params![REVIEW, RUNNING, READY],
        |row| row.get::<_, i64>(0),
    )?;
    match reason {
        0 => Ok(SnapshotIdle::NoRunnableJob),
        1 => Ok(SnapshotIdle::AwaitingReview),
        2 => Ok(SnapshotIdle::ActiveLease),
        3 => Ok(SnapshotIdle::OtherJobAtHead),
        _ => Err(QueueError::CorruptState),
    }
}
