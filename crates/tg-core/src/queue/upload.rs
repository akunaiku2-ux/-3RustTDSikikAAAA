use super::{DONE, Queue, QueueError, READY, REVIEW, RUNNING, change_lease, require_one};
use crate::transfer::CheckedPart;
use crate::{Lease, PartStore, Space, StoreError, TransferError, UploadPlan, UploadTarget};
use rusqlite::types::ValueRef;
use rusqlite::{OptionalExtension, params};
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Eq, PartialEq)]
pub enum UploadStep {
    PartConfirmed,
    Waiting,
    Published,
}

impl Queue {
    pub fn enqueue_upload(
        &self,
        space: Space,
        object: i64,
        plan: &UploadPlan,
    ) -> Result<i64, QueueError> {
        if space.account <= 0 || space.room <= 0 || object <= 0 {
            return Err(QueueError::InvalidInput);
        }
        let id = self.db.query_row(
            "INSERT INTO jobs (account, space, object, upload_plan, plan_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5) RETURNING id",
            params![
                space.account,
                space.room,
                object,
                plan.fingerprint(),
                plan.encode()
            ],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    /// Restore a bounded upload plan without rescanning source data or contacting the store.
    /// `None` means no plan in this scope (including fingerprint-only jobs from v3–v5).
    /// This does not identify or guarantee the availability of the immutable source.
    pub fn load_upload_plan(
        &self,
        space: Space,
        id: i64,
    ) -> Result<Option<UploadPlan>, QueueError> {
        if space.account <= 0 || space.room <= 0 || id <= 0 {
            return Err(QueueError::InvalidInput);
        }
        self.db
            .query_row(
                "SELECT upload_plan, plan_bytes FROM jobs
                 WHERE id=?1 AND account=?2 AND space=?3 AND plan_bytes IS NOT NULL",
                params![id, space.account, space.room],
                |row| Ok(decode_saved_plan(row.get_ref(0)?, row.get_ref(1)?)),
            )
            .optional()?
            .transpose()
    }

    /// Perform one offline store operation. The caller uses the same monotonic timebase
    /// as claim, supplies an immutable seekable source, and never holds a DB transaction
    /// over store I/O. Each successful part releases the lane with a durable checkpoint.
    pub fn upload_step<R: Read + Seek>(
        &mut self,
        lease: &Lease,
        plan: &UploadPlan,
        source: &mut R,
        store: &mut impl PartStore,
        clock: impl Fn() -> i64,
    ) -> Result<UploadStep, TransferError> {
        if lease.snapshot_key.is_some() {
            return Err(QueueError::InvalidInput.into());
        }
        self.run_upload_step(lease, plan, source, store, clock, || true)
    }

    pub(super) fn run_upload_step<R: Read + Seek>(
        &mut self,
        lease: &Lease,
        plan: &UploadPlan,
        source: &mut R,
        store: &mut impl PartStore,
        clock: impl Fn() -> i64,
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<UploadStep, TransferError> {
        let job = lease.job();
        self.check_upload(lease, plan, clock())?;
        let ordinal = usize::try_from(job.confirmed_parts).map_err(|_| QueueError::CorruptState)?;
        let parts = plan.manifest().parts();
        if ordinal > parts.len() {
            return Err(QueueError::CorruptState.into());
        }
        let target = UploadTarget {
            space: job.space,
            object: job.object,
            job_id: job.id,
        };
        if source.seek(SeekFrom::End(0))? != plan.manifest().bytes() {
            return Err(TransferError::PartMismatch);
        }
        let next_part = parts.get(ordinal).copied();
        if next_part.is_some() {
            source.seek(SeekFrom::Start(plan.offset(ordinal)))?;
        }
        if !keep_going() {
            self.release_snapshot_claim(lease, clock())?;
            return Err(TransferError::Cancelled);
        }
        if !self.begin_upload_attempt(lease, clock())? {
            return Ok(UploadStep::Waiting);
        }
        let Some(part) = next_part else {
            let result = store.publish(target, plan.manifest());
            return match result {
                Ok(()) => {
                    let now = clock();
                    let (tx, _) = self.at_time(now)?;
                    change_lease(&tx, lease, now, DONE)?;
                    tx.commit().map_err(QueueError::from)?;
                    Ok(UploadStep::Published)
                }
                Err(error) => self.store_error(lease, clock(), error),
            };
        };
        let mut checked = CheckedPart::new(source, part);
        match store.put_part(target, ordinal, part, &mut checked) {
            Ok(()) => {
                let now = clock();
                if let Err(error) = checked.verify() {
                    self.mark_uncertain(lease, now)?;
                    return Err(error);
                }
                self.record_upload_part(lease, now)?;
                Ok(UploadStep::PartConfirmed)
            }
            Err(error) => self.store_error(lease, clock(), error),
        }
    }

    pub(super) fn check_upload(
        &mut self,
        lease: &Lease,
        plan: &UploadPlan,
        now: i64,
    ) -> Result<(), TransferError> {
        self.check_owner(lease)?;
        let (tx, _) = self.at_time(now)?;
        let saved = tx.query_row(
            "SELECT upload_plan FROM jobs WHERE id=?1 AND generation=?2 AND state=1
             AND lease_until>?3 AND checkpoint=?4 AND store_started=0",
            params![
                lease.job.id,
                lease.generation,
                now,
                lease.job.confirmed_parts
            ],
            |row| row.get::<_, Option<Vec<u8>>>(0),
        );
        let fingerprint = match saved {
            Ok(value) => value,
            Err(rusqlite::Error::QueryReturnedNoRows) => return Err(QueueError::StaleLease.into()),
            Err(error) => return Err(QueueError::from(error).into()),
        };
        if fingerprint.as_deref() != Some(plan.fingerprint()) {
            return Err(TransferError::PlanChanged);
        }
        tx.commit().map_err(QueueError::from)?;
        Ok(())
    }

    // Arm immediately before provider I/O. Honor a wait that appeared while the
    // source was being verified: release the untouched lease without marking ambiguity.
    fn begin_upload_attempt(&mut self, lease: &Lease, now: i64) -> Result<bool, QueueError> {
        let (tx, cooldown) = self.at_time(now)?;
        let armed = now >= cooldown && cooldown != i64::MAX;
        require_one(tx.execute(
            "UPDATE jobs SET store_started=?1, state=?2,
                 lease_until=CASE WHEN ?1 THEN lease_until ELSE NULL END,
                 guarded_claim=CASE WHEN ?1 THEN guarded_claim ELSE 0 END
             WHERE id=?3 AND generation=?4 AND state=?5 AND lease_until>?6
             AND checkpoint=?7 AND store_started=0",
            params![
                armed,
                if armed { RUNNING } else { READY },
                lease.job.id,
                lease.generation,
                RUNNING,
                now,
                lease.job.confirmed_parts
            ],
        )?)?;
        tx.commit()?;
        Ok(armed)
    }

    fn record_upload_part(&mut self, lease: &Lease, now: i64) -> Result<(), QueueError> {
        let (tx, _) = self.at_time(now)?;
        change_lease(&tx, lease, now, READY)?;
        tx.execute(
            "UPDATE jobs SET checkpoint=checkpoint+1 WHERE id=?1",
            [lease.job.id],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn mark_uncertain(&mut self, lease: &Lease, now: i64) -> Result<(), QueueError> {
        let (tx, _) = self.at_time(now)?;
        change_lease(&tx, lease, now, REVIEW)?;
        tx.commit()?;
        Ok(())
    }

    fn store_error(
        &mut self,
        lease: &Lease,
        now: i64,
        error: StoreError,
    ) -> Result<UploadStep, TransferError> {
        match error {
            StoreError::Uncertain => {
                self.mark_uncertain(lease, now)?;
                Err(TransferError::StoreUncertain)
            }
            StoreError::FloodWait(seconds) => {
                let seconds = i64::try_from(seconds.get()).unwrap_or(i64::MAX);
                self.flood_wait(lease, now, seconds)?;
                Ok(UploadStep::Waiting)
            }
        }
    }
}

/// Borrow the SQLite blobs rather than copying an unchecked payload before decode.
pub(super) fn decode_saved_plan(
    digest: ValueRef<'_>,
    bytes: ValueRef<'_>,
) -> Result<UploadPlan, QueueError> {
    let (ValueRef::Blob(digest), ValueRef::Blob(bytes)) = (digest, bytes) else {
        return Err(QueueError::CorruptState);
    };
    if digest.len() != 32 {
        return Err(QueueError::CorruptState);
    }
    let plan = UploadPlan::decode(bytes)?;
    if plan.fingerprint() != digest {
        return Err(QueueError::CorruptState);
    }
    Ok(plan)
}
