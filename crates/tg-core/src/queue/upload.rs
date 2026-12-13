use super::{DONE, Queue, QueueError, READY, REVIEW, change_lease};
use crate::transfer::CheckedPart;
use crate::{Lease, PartStore, Space, StoreError, TransferError, UploadPlan, UploadTarget};
use rusqlite::params;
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
            "INSERT INTO jobs (account, space, object, upload_plan) VALUES (?1, ?2, ?3, ?4)
             RETURNING id",
            params![space.account, space.room, object, plan.fingerprint()],
            |row| row.get(0),
        )?;
        Ok(id)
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
        let Some(part) = parts.get(ordinal).copied() else {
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
        source.seek(SeekFrom::Start(plan.offset(ordinal)))?;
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

    fn check_upload(
        &mut self,
        lease: &Lease,
        plan: &UploadPlan,
        now: i64,
    ) -> Result<(), TransferError> {
        self.check_owner(lease)?;
        let (tx, _) = self.at_time(now)?;
        let saved = tx.query_row(
            "SELECT upload_plan FROM jobs WHERE id=?1 AND generation=?2 AND state=1
             AND lease_until>?3 AND checkpoint=?4",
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
