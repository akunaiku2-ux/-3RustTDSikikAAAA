use super::{FIRST, OTHER, Scratch, required};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::num::NonZeroU64;
use tg_core::{
    JobState, Manifest, Part, PartStore, Queue, StoreError, TransferError, UploadPlan, UploadStep,
    UploadTarget, publish_verified,
};

#[derive(Default)]
struct FakeStore {
    parts: HashMap<(UploadTarget, usize), Vec<u8>>,
    published: Option<UploadTarget>,
    refusal: Option<StoreError>,
    calls: Vec<usize>,
    publication_uncertain: bool,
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
        if self.publication_uncertain {
            Err(StoreError::Uncertain)
        } else {
            Ok(())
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
    Ok(())
}
