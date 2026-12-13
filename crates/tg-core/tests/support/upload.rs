use super::{FIRST, OTHER, Scratch, required};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::num::NonZeroU64;
use tg_core::{
    JobState, Manifest, Part, PartStore, Queue, RecoveryStep, StoreError, StoreProof,
    TransferError, UploadPlan, UploadStep, UploadTarget, publish_verified,
};

#[derive(Default)]
struct FakeStore {
    parts: HashMap<(UploadTarget, usize), Vec<u8>>,
    published: Option<UploadTarget>,
    refusal: Option<StoreError>,
    calls: Vec<usize>,
    publication_uncertain: bool,
    inspection_refusal: Option<StoreError>,
    inspected: usize,
    saved_manifest: Option<Vec<Part>>,
}

impl PartStore for FakeStore {
    fn put_part(
        &mut self,
        target: UploadTarget,
        ordinal: usize,
        _part: Part,
        source: &mut dyn Read,
    ) -> Result<(), StoreError> {
        self.calls.push(ordinal);
        if let Some(error) = self.refusal.take() {
            return Err(error);
        }
        let mut bytes = Vec::new();
        source
            .read_to_end(&mut bytes)
            .map_err(|_| StoreError::Uncertain)?;
        if self.parts.insert((target, ordinal), bytes).is_some() {
            return Err(StoreError::Uncertain);
        }
        Ok(())
    }

    fn publish(&mut self, target: UploadTarget, manifest: &Manifest) -> Result<(), StoreError> {
        if manifest
            .parts()
            .iter()
            .enumerate()
            .any(|(index, _)| !self.parts.contains_key(&(target, index)))
        {
            return Err(StoreError::Uncertain);
        }
        self.published = Some(target);
        self.saved_manifest = Some(manifest.parts().to_vec());
        if self.publication_uncertain {
            Err(StoreError::Uncertain)
        } else {
            Ok(())
        }
    }

    fn inspect_part(
        &mut self,
        target: UploadTarget,
        ordinal: usize,
        part: Part,
    ) -> Result<StoreProof, StoreError> {
        self.inspected += 1;
        if let Some(error) = self.inspection_refusal.take() {
            return Err(error);
        }
        let proof = match self.parts.get(&(target, ordinal)) {
            None => StoreProof::Absent,
            Some(bytes) => {
                let digest: [u8; 32] = Sha256::digest(bytes).into();
                if bytes.len() as u64 == part.bytes && digest == part.sha256 {
                    StoreProof::Exact
                } else {
                    StoreProof::Unknown
                }
            }
        };
        Ok(proof)
    }

    fn inspect_publication(
        &mut self,
        target: UploadTarget,
        manifest: &Manifest,
    ) -> Result<StoreProof, StoreError> {
        self.inspected += 1;
        match self.published {
            None => Ok(StoreProof::Absent),
            Some(exact)
                if target == exact && self.saved_manifest.as_deref() == Some(manifest.parts()) =>
            {
                Ok(StoreProof::Exact)
            }
            Some(_) => Ok(StoreProof::Unknown),
        }
    }
}

#[test]
fn multipart_round_trip_resumes_after_reopen_and_refusal() -> Result<(), Box<dyn std::error::Error>>
{
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let mut queue = Queue::open(&path)?;
    let payload: &[u8] = b"abcdefghij";
    let plan = UploadPlan::scan(payload, required(NonZeroU64::new(4))?)?;
    let mut source = Cursor::new(payload);
    let id = queue.enqueue_upload(FIRST, 17, &plan)?;
    queue.enqueue(OTHER, 17)?;
    let mut store = FakeStore::default();
    let lease = required(queue.claim(1, 10)?)?;
    assert_eq!(
        queue.upload_step(&lease, &plan, &mut source, &mut store, || 1)?,
        UploadStep::PartConfirmed
    );
    let lease = required(queue.claim(2, 10)?)?;
    store.refusal = Some(StoreError::FloodWait(required(NonZeroU64::new(5))?));
    assert_eq!(
        queue.upload_step(&lease, &plan, &mut source, &mut store, || 2)?,
        UploadStep::Waiting
    );
    drop(queue);
    let mut queue = Queue::open(&path)?;
    assert!(queue.claim(6, 10)?.is_none());
    assert!(store.published.is_none());
    let reopened_plan = UploadPlan::scan(payload, required(NonZeroU64::new(4))?)?;
    for time in 7..=8 {
        let lease = required(queue.claim(time, 10)?)?;
        assert_eq!(
            queue.upload_step(&lease, &reopened_plan, &mut source, &mut store, || time)?,
            UploadStep::PartConfirmed
        );
    }
    let lease = required(queue.claim(9, 10)?)?;
    assert_eq!(
        queue.upload_step(&lease, &reopened_plan, &mut source, &mut store, || 9)?,
        UploadStep::Published
    );
    let target = required(store.published)?;
    assert_eq!(
        (target.space, target.object, target.job_id),
        (FIRST, 17, id)
    );
    assert_eq!(store.calls, [0, 1, 1, 2]);
    assert_eq!(required(queue.get(FIRST, id)?)?.state, JobState::Done);
    let destination = scratch.path().join("download");
    publish_verified(
        reopened_plan.manifest(),
        |index| store.parts.get(&(target, index)).map(Cursor::new),
        &scratch.path().join("stage"),
        &destination,
    )?;
    assert_eq!(std::fs::read(destination)?, payload);
    Ok(())
}

#[test]
fn modified_payload_never_advances_a_checkpoint() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("upload.db"))?;
    let plan = UploadPlan::scan(&b"abcd"[..], required(NonZeroU64::new(2))?)?;
    let other = UploadPlan::scan(&b"ABcd"[..], required(NonZeroU64::new(2))?)?;
    let id = queue.enqueue_upload(FIRST, 1, &plan)?;
    let lease = required(queue.claim(1, 10)?)?;
    let mut source = Cursor::new(b"ABcd");
    let mut store = FakeStore::default();
    assert!(matches!(
        queue.upload_step(&lease, &other, &mut source, &mut store, || 1),
        Err(TransferError::PlanChanged)
    ));
    assert!(store.calls.is_empty());
    assert!(matches!(
        queue.upload_step(&lease, &plan, &mut source, &mut store, || 2),
        Err(TransferError::PartMismatch)
    ));
    let job = required(queue.get(FIRST, id)?)?;
    assert_eq!((job.state, job.confirmed_parts), (JobState::NeedsReview, 0));
    assert!(queue.claim(3, 10)?.is_none());
    assert!(store.published.is_none());
    Ok(())
}

#[test]
fn ambiguous_publication_is_not_retried_after_reopen() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let mut queue = Queue::open(&path)?;
    let plan = UploadPlan::scan(&b""[..], required(NonZeroU64::new(4))?)?;
    let id = queue.enqueue_upload(FIRST, 1, &plan)?;
    let lease = required(queue.claim(1, 10)?)?;
    let mut store = FakeStore {
        publication_uncertain: true,
        ..FakeStore::default()
    };
    assert!(matches!(
        queue.upload_step(&lease, &plan, &mut Cursor::new([]), &mut store, || 1),
        Err(TransferError::StoreUncertain)
    ));
    assert_eq!(required(store.published)?.job_id, id);
    assert!(store.calls.is_empty());
    drop(queue);
    let mut queue = Queue::open(&path)?;
    assert_eq!(
        required(queue.get(FIRST, id)?)?.state,
        JobState::NeedsReview
    );
    assert!(queue.claim(20, 10)?.is_none());
    assert!(
        queue
            .reconcile_upload(OTHER, id, &plan, &mut store, || 20)
            .is_err()
    );
    assert_eq!(store.inspected, 0);
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 21)?,
        RecoveryStep::Published
    );
    assert_eq!(required(queue.get(FIRST, id)?)?.state, JobState::Done);
    assert!(queue.claim(22, 10)?.is_none());
    Ok(())
}

#[test]
fn reconcile_part_requires_exact_proof_and_keeps_wait_durable()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let mut queue = Queue::open(&path)?;
    let plan = UploadPlan::scan(&b"abcd"[..], required(NonZeroU64::new(2))?)?;
    let id = queue.enqueue_upload(FIRST, 1, &plan)?;
    let lease = required(queue.claim(1, 1)?)?;
    let mut store = FakeStore::default();
    let target = UploadTarget {
        space: FIRST,
        object: 1,
        job_id: id,
    };
    store.parts.insert((target, 0), b"XX".to_vec());
    drop(lease);
    assert!(queue.claim(2, 10)?.is_none());
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 3)?,
        RecoveryStep::StillUncertain
    );
    assert!(queue.claim(4, 10)?.is_none());
    store.inspection_refusal = Some(StoreError::FloodWait(required(NonZeroU64::new(10))?));
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 5)?,
        RecoveryStep::Waiting
    );
    drop(queue);
    let mut queue = Queue::open(&path)?;
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 14)?,
        RecoveryStep::Waiting
    );
    assert_eq!(store.inspected, 2);
    store.parts.insert((target, 0), b"ab".to_vec());
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 15)?,
        RecoveryStep::PartRecovered
    );
    let lease = required(queue.claim(16, 10)?)?;
    assert_eq!(lease.job().confirmed_parts, 1);
    assert_eq!(
        queue.upload_step(&lease, &plan, &mut Cursor::new(b"abcd"), &mut store, || 17)?,
        UploadStep::PartConfirmed
    );
    assert_eq!(store.calls, [1]);
    Ok(())
}

#[test]
fn authoritative_absence_unblocks_only_the_abandoned_ordinal()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("upload.db"))?;
    let plan = UploadPlan::scan(&b"a"[..], required(NonZeroU64::new(1))?)?;
    let id = queue.enqueue_upload(FIRST, 1, &plan)?;
    let old = required(queue.claim(1, 1)?)?;
    assert!(queue.claim(2, 1)?.is_none());
    let mut store = FakeStore::default();
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 3)?,
        RecoveryStep::RetrySafe
    );
    let lease = required(queue.claim(4, 10)?)?;
    assert!(
        queue
            .upload_step(&old, &plan, &mut Cursor::new(b"a"), &mut store, || 4)
            .is_err()
    );
    assert_eq!(lease.job().confirmed_parts, 0);
    assert!(store.calls.is_empty());
    Ok(())
}
