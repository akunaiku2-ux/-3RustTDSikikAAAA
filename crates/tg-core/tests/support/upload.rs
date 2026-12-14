use super::{FIRST, OTHER, Scratch, required};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Cursor, Read};
use std::num::NonZeroU64;
use tg_core::{
    DownloadError, JobState, Manifest, Part, PartStore, Queue, QueueError, RecoveryStep,
    SavedDownloadError, SnapshotIdle, SnapshotPolicy, SnapshotTick, StoreError, StoreProof,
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
    assert!(queue.load_upload_plan(OTHER, id)?.is_none());
    let reopened_plan = required(queue.load_upload_plan(FIRST, id)?)?;
    assert_eq!(plan.manifest(), reopened_plan.manifest());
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
    let plan = required(queue.load_upload_plan(FIRST, id)?)?;
    assert_eq!(plan.manifest().bytes(), 0);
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
    let inspect_started = Cell::new(false);
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || {
            if inspect_started.replace(true) {
                assert!(matches!(
                    Queue::open(&path).and_then(|mut observer| observer.claim(6, 10)),
                    Ok(None)
                ));
            }
            5
        })?,
        RecoveryStep::Waiting
    );
    drop(queue);
    let mut queue = Queue::open(&path)?;
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 15)?,
        RecoveryStep::Waiting
    );
    assert_eq!(store.inspected, 2);
    store.parts.insert((target, 0), b"ab".to_vec());
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 16)?,
        RecoveryStep::PartRecovered
    );
    let lease = required(queue.claim(17, 10)?)?;
    assert_eq!(lease.job().confirmed_parts, 1);
    assert_eq!(
        queue.upload_step(&lease, &plan, &mut Cursor::new(b"abcd"), &mut store, || 18)?,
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

#[test]
fn corrupted_plan_is_rejected_without_changing_the_job() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let mut queue = Queue::open(&path)?;
    let plan = UploadPlan::scan(&b"abcdefghij"[..], required(NonZeroU64::new(4))?)?;
    let id = queue.enqueue_upload(FIRST, 1, &plan)?;
    assert!(queue.claim(1, 1)?.is_some());
    assert!(queue.claim(2, 1)?.is_none());
    let mut store = FakeStore::default();
    let other = rusqlite::Connection::open(&path)?;
    let encoded: Vec<u8> =
        other.query_row("SELECT plan_bytes FROM jobs WHERE id=?1", [id], |row| {
            row.get(0)
        })?;
    for (offset, replacement) in [(0, 2), (8, 3), (9, encoded[9] ^ 1)] {
        let mut damaged = encoded.clone();
        damaged[offset] = replacement;
        other.execute(
            "UPDATE jobs SET plan_bytes=?1 WHERE id=?2",
            rusqlite::params![damaged, id],
        )?;
        assert!(matches!(
            queue.reconcile_saved_upload(FIRST, id, &mut store, || unreachable!()),
            Err(TransferError::Queue(QueueError::CorruptState))
        ));
    }
    let job = required(queue.get(FIRST, id)?)?;
    assert_eq!((job.state, job.confirmed_parts), (JobState::NeedsReview, 0));
    assert_eq!(store.inspected, 0);
    Ok(())
}

#[test]
fn version_five_fingerprint_only_job_is_not_given_an_invented_plan()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let db = rusqlite::Connection::open(&path)?;
    for migration in [
        include_str!("../../src/queue/schema.sql"),
        include_str!("../../src/queue/index.sql"),
        include_str!("../../src/queue/upload.sql"),
        include_str!("../../src/queue/folders.sql"),
        include_str!("../../src/queue/status.sql"),
    ] {
        db.execute_batch(migration)?;
    }
    // A fixed v1 digest proves the change preserves compatibility, not just round-tripping.
    let mut digest = Sha256::new();
    digest.update(b"tg-cloud-upload-plan-v1\0");
    digest.update(3_u64.to_be_bytes());
    digest.update(Sha256::digest(b"abc"));
    let digest: [u8; 32] = digest.finalize().into();
    db.execute(
        "INSERT INTO jobs (id, account, space, object, upload_plan) VALUES (1, 1, 2, 1, ?1)",
        [&digest[..]],
    )?;
    drop(db);
    let mut queue = Queue::open(&path)?;
    assert!(queue.load_upload_plan(FIRST, 1)?.is_none());
    let lease = required(queue.claim(1, 10)?)?;
    let mut store = FakeStore::default();
    let plan = UploadPlan::scan(&b"abc"[..], required(NonZeroU64::new(4))?)?;
    assert_eq!(
        queue.upload_step(&lease, &plan, &mut Cursor::new(b"abc"), &mut store, || 1)?,
        UploadStep::PartConfirmed
    );
    assert!(queue.claim(2, 1)?.is_some());
    assert!(queue.claim(3, 1)?.is_none());
    for space in [FIRST, OTHER] {
        assert!(matches!(
            queue.reconcile_saved_upload(space, 1, &mut store, || unreachable!()),
            Err(TransferError::MissingSavedPlan)
        ));
    }
    assert_eq!(store.inspected, 0);
    assert_eq!(
        queue.reconcile_upload(FIRST, 1, &plan, &mut store, || 4)?,
        RecoveryStep::RetrySafe
    );
    Ok(())
}

#[test]
fn private_snapshots_resume_without_the_original_and_keep_scopes_separate()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let db = scratch.path().join("upload.db");
    let root = scratch.path().join("snapshots");
    let source = scratch.path().join("original");
    fs::write(&source, b"0123456789")?;
    let mut queue = Queue::open(&db)?;
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 10,
    };
    let first =
        queue
            .enqueue_snapshot_upload(&root, FIRST, 1, fs::File::open(&source)?, policy, || true)?;
    let second =
        queue
            .enqueue_snapshot_upload(&root, OTHER, 1, fs::File::open(&source)?, policy, || true)?;
    fs::remove_file(source)?;
    assert_eq!(fs::read_dir(root.join("1/2"))?.count(), 1);
    assert_eq!(fs::read_dir(root.join("2/2"))?.count(), 1);
    let mut store = FakeStore::default();
    let lease = required(queue.claim(1, 10)?)?;
    assert_eq!(lease.job().id, first);
    let plan = required(queue.load_upload_plan(FIRST, first)?)?;
    assert!(matches!(
        queue.upload_step(
            &lease,
            &plan,
            &mut Cursor::new(b"0123456789"),
            &mut store,
            || 1
        ),
        Err(TransferError::Queue(QueueError::InvalidInput))
    ));
    assert_eq!(
        queue.snapshot_upload_step(&root, &lease, &mut store, || 1)?,
        UploadStep::PartConfirmed
    );
    drop(queue);
    let mut queue = Queue::open(&db)?;
    for time in 2..=4 {
        let lease = required(queue.claim(time, 10)?)?;
        assert_eq!(lease.job().id, first);
        assert_eq!(
            queue.snapshot_upload_step(&root, &lease, &mut store, || time)?,
            if time == 4 {
                UploadStep::Published
            } else {
                UploadStep::PartConfirmed
            }
        );
    }
    let target = required(store.published)?;
    assert_eq!((target.space, target.job_id), (FIRST, first));
    assert_eq!(store.calls, [0, 1, 2]);
    assert_eq!(store.parts[&(target, 0)], b"0123");
    assert_eq!(store.parts[&(target, 1)], b"4567");
    assert_eq!(store.parts[&(target, 2)], b"89");
    assert_eq!(required(queue.claim(5, 10)?)?.job().space, OTHER);
    drop(queue);
    let queue = Queue::open(&db)?;
    let stage = scratch.path().join("stage");
    let destination = scratch.path().join("download");
    for (space, id) in [(OTHER, first), (OTHER, second)] {
        assert!(matches!(
            queue.prepare_saved_download(space, id),
            Err(SavedDownloadError::Unavailable)
        ));
        assert!(matches!(
            queue.publish_saved_download::<Cursor<&[u8]>>(
                space,
                id,
                |_, _| unreachable!(),
                &stage,
                &destination,
            ),
            Err(SavedDownloadError::Unavailable)
        ));
    }
    assert!(!stage.exists());
    assert!(!destination.exists());
    let open_part = |requested, ordinal| {
        assert_eq!(requested, target);
        store.parts.get(&(requested, ordinal)).map(Cursor::new)
    };
    // After one read, cancel before the length probe or another part is opened.
    struct CancelAfterRead<'a>(&'a Cell<usize>);
    impl Read for CancelAfterRead<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            assert_eq!(self.0.replace(1), 0);
            buffer[0] = b'0';
            Ok(1)
        }
    }
    let reads = Cell::new(0);
    assert!(matches!(
        queue.publish_saved_download_cancellable(
            FIRST,
            first,
            |requested, ordinal| {
                assert_eq!((requested, ordinal), (target, 0));
                Some(CancelAfterRead(&reads))
            },
            &stage,
            &destination,
            || reads.get() == 0,
        ),
        Err(SavedDownloadError::Download(DownloadError::Cancelled))
    ));
    assert_eq!(reads.get(), 1);
    assert!(!stage.exists());
    assert!(!destination.exists());
    let saved = queue.prepare_saved_download(FIRST, first)?;
    // Resolve and stream after closing the database; the scoped target and
    // manifest stay pinned, and the caller can prepare response metadata first.
    drop(queue);
    assert_eq!(saved.total_bytes(), 10);
    assert!(matches!(
        saved.select_bytes(Some("bytes=10-")),
        Err(tg_core::ByteRangeError::Unsatisfiable)
    ));
    let selected = saved.select_bytes(Some("bytes=3-6"))?;
    assert_eq!(selected.range(), 3..7);
    assert!(selected.is_partial());
    let mut opened = Vec::new();
    let mut output = Vec::new();
    selected.copy_verified(
        |requested, ordinal| {
            opened.push(ordinal);
            open_part(requested, ordinal)
        },
        &mut output,
        || true,
    )?;
    assert_eq!(opened, [0, 1]);
    assert_eq!(output, b"3456");
    let queue = Queue::open(&db)?;
    queue.publish_saved_download(FIRST, first, open_part, &stage, &destination)?;
    assert_eq!(fs::read(&destination)?, b"0123456789");
    assert!(matches!(
        queue.publish_saved_download(FIRST, first, open_part, &stage, &destination),
        Err(SavedDownloadError::Download(DownloadError::Io(error)))
            if error.kind() == io::ErrorKind::AlreadyExists
    ));
    assert_eq!(fs::read(&destination)?, b"0123456789");
    assert!(!stage.exists());
    let broken_destination = scratch.path().join("broken-download");
    assert!(matches!(
        queue.publish_saved_download(
            FIRST,
            first,
            |_, _| Some(Cursor::new(b"XXXX")),
            &stage,
            &broken_destination,
        ),
        Err(SavedDownloadError::Download(DownloadError::WrongHash))
    ));
    assert!(!broken_destination.exists());
    assert!(!stage.exists());
    assert_eq!(required(queue.get(FIRST, first)?)?.state, JobState::Done);
    let fixture = rusqlite::Connection::open(&db)?;
    fixture.execute("UPDATE jobs SET checkpoint=2 WHERE id=?1", [first])?;
    assert!(matches!(
        queue.prepare_saved_download(FIRST, first),
        Err(SavedDownloadError::Queue(QueueError::CorruptState))
    ));
    let forbidden_read = |_, _| -> Option<Cursor<&[u8]>> { unreachable!() };
    assert!(matches!(
        queue.publish_saved_download(FIRST, first, forbidden_read, &stage, &broken_destination),
        Err(SavedDownloadError::Queue(QueueError::CorruptState))
    ));
    fixture.execute(
        "UPDATE jobs SET checkpoint=3, upload_plan=zeroblob(32) WHERE id=?1",
        [first],
    )?;
    assert!(matches!(
        queue.publish_saved_download(FIRST, first, forbidden_read, &stage, &broken_destination),
        Err(SavedDownloadError::Queue(QueueError::CorruptState))
    ));
    assert!(!broken_destination.exists());
    assert!(!stage.exists());
    Ok(())
}

#[test]
fn incomplete_cancelled_and_oversize_snapshots_do_not_leave_jobs()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let queue = Queue::open(&scratch.path().join("upload.db"))?;
    let root = scratch.path().join("snapshots");
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(2))?,
        max_bytes: 3,
    };
    assert!(matches!(
        queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"abcd"[..], policy, || true),
        Err(TransferError::Source(error)) if error.kind() == io::ErrorKind::FileTooLarge
    ));
    let mut checks = 0;
    assert!(matches!(
        queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"abc"[..], policy, || {
            checks += 1;
            checks <= 2
        }),
        Err(TransferError::Source(error)) if error.kind() == io::ErrorKind::Interrupted
    ));
    struct ReadFailure;
    impl Read for ReadFailure {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("fixture read failed"))
        }
    }
    let source = (&b"ab"[..]).chain(ReadFailure);
    assert!(matches!(
        queue.enqueue_snapshot_upload(&root, FIRST, 1, source, policy, || true),
        Err(TransferError::Source(error)) if error.kind() == io::ErrorKind::Other
    ));
    assert!(queue.list_jobs(FIRST, 0)?.is_empty());
    assert_eq!(fs::read_dir(root.join("1/2"))?.count(), 0);
    Ok(())
}

#[test]
fn missing_or_corrupt_snapshot_is_not_sent_to_the_store() -> Result<(), Box<dyn std::error::Error>>
{
    let scratch = Scratch::create()?;
    let db = scratch.path().join("upload.db");
    let mut queue = Queue::open(&db)?;
    let root = scratch.path().join("snapshots");
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 8,
    };
    let id = queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"12345678"[..], policy, || true)?;
    let other_id = queue.enqueue(OTHER, 1)?;
    let path = required(fs::read_dir(root.join("1/2"))?.next())??.path();
    fs::remove_file(&path)?;
    let lease = required(queue.claim(1, 10)?)?;
    let mut store = FakeStore::default();
    assert!(matches!(
        queue.snapshot_upload_step(&root, &lease, &mut store, || 1),
        Err(TransferError::Source(error)) if error.kind() == io::ErrorKind::NotFound
    ));
    drop(queue);
    let mut queue = Queue::open(&db)?;
    let job = queue.list_jobs(FIRST, 0)?[0];
    assert_eq!(
        (job.state, job.confirmed_parts),
        (JobState::SourceBlocked, 0)
    );
    let other = required(queue.claim(2, 10)?)?;
    assert_eq!(other.job().id, other_id);
    queue.finish(&other, 2)?;
    // Restoring the wrong bytes or using another account cannot requeue this job.
    fs::write(&path, b"99995678")?;
    assert!(matches!(
        queue.resume_repaired_snapshot(&root, FIRST, id),
        Err(TransferError::PartMismatch)
    ));
    // The immediately runnable ordinal can match while an unsent suffix is corrupt.
    fs::write(&path, b"12349999")?;
    assert!(matches!(
        queue.resume_repaired_snapshot(&root, FIRST, id),
        Err(TransferError::PartMismatch)
    ));
    assert!(queue.resume_repaired_snapshot(&root, OTHER, id).is_err());
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 3)?,
        SnapshotTick::Idle(SnapshotIdle::NoRunnableJob)
    ));
    let plan = required(queue.load_upload_plan(FIRST, id)?)?;
    assert!(
        queue
            .reconcile_upload(FIRST, id, &plan, &mut store, || 3)
            .is_err()
    );
    assert!(store.calls.is_empty());
    assert_eq!(store.inspected, 0);
    fs::write(&path, b"12345678")?;
    queue.resume_repaired_snapshot(&root, FIRST, id)?;
    let repaired = required(queue.claim(4, 10)?)?;
    assert_eq!(repaired.job().id, id);
    assert_eq!(
        queue.snapshot_upload_step(&root, &repaired, &mut store, || 4)?,
        UploadStep::PartConfirmed
    );
    Ok(())
}

#[test]
fn dispatched_snapshot_cannot_be_replayed_or_downgraded_after_checkpoint_error()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let db = scratch.path().join("upload.db");
    let mut queue = Queue::open(&db)?;
    let root = scratch.path().join("snapshots");
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 4,
    };
    let id = queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"1234"[..], policy, || true)?;
    let lease = required(queue.claim(10, 5)?)?;
    let mut store = FakeStore::default();
    let samples = Cell::new(0);
    assert!(matches!(
        queue.snapshot_upload_step(&root, &lease, &mut store, || {
            samples.set(samples.get() + 1);
            // Preflight, dispatch validation, durable arm, then remote checkpoint.
            if samples.get() == 4 { 9 } else { 10 }
        }),
        Err(TransferError::Queue(QueueError::ClockRegressed))
    ));
    assert_eq!(store.calls, [0]);
    assert_eq!(required(queue.get(FIRST, id)?)?.confirmed_parts, 0);
    assert!(matches!(
        queue.release_snapshot_claim(&lease, 10),
        Err(QueueError::StaleLease)
    ));
    let path = required(fs::read_dir(root.join("1/2"))?.next())??.path();
    fs::remove_file(path)?;
    assert!(matches!(
        queue.snapshot_upload_step(&root, &lease, &mut store, || 11),
        Err(TransferError::Queue(QueueError::StaleLease))
    ));
    assert!(queue.resume_repaired_snapshot(&root, FIRST, id).is_err());
    assert_eq!(store.calls, [0]);
    drop(queue);
    let mut queue = Queue::open(&db)?;
    assert!(queue.claim(15, 5)?.is_none());
    assert_eq!(
        required(queue.get(FIRST, id)?)?.state,
        JobState::NeedsReview
    );
    assert!(matches!(
        queue.repair_snapshot_upload(&root, FIRST, id, &b"1234"[..], || unreachable!()),
        Err(TransferError::Queue(QueueError::StaleLease))
    ));
    let plan = required(queue.load_upload_plan(FIRST, id)?)?;
    assert_eq!(
        queue.reconcile_upload(FIRST, id, &plan, &mut store, || 16)?,
        RecoveryStep::PartRecovered
    );
    assert_eq!(required(queue.get(FIRST, id)?)?.confirmed_parts, 1);
    Ok(())
}

#[test]
fn snapshot_tick_cancellation_preserves_checkpoint_and_avoids_store_io()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let db = scratch.path().join("upload.db");
    let root = scratch.path().join("snapshots");
    let mut queue = Queue::open(&db)?;
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 8,
    };
    let id = queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"abcdefgh"[..], policy, || true)?;
    let mut store = FakeStore::default();
    assert!(matches!(
        queue.tick_snapshot_cancellable(&root, &mut store, 10, || unreachable!(), || false)?,
        SnapshotTick::Cancelled
    ));
    let first = required(queue.claim(1, 10)?)?;
    assert_eq!(
        queue.snapshot_upload_step(&root, &first, &mut store, || 1)?,
        UploadStep::PartConfirmed
    );
    // Stop before opening the snapshot, between verification reads, and just
    // before the dispatch marker; each stop can be reclaimed immediately.
    for (now, stop_at) in [(2, 2), (3, 4), (4, 5)] {
        let mut checks = 0;
        assert!(matches!(
            queue.tick_snapshot_cancellable(
                &root,
                &mut store,
                10,
                || now,
                || {
                    checks += 1;
                    checks < stop_at
                }
            )?,
            SnapshotTick::Attempt {
                outcome: Err(TransferError::Cancelled),
                ..
            }
        ));
        let saved = required(queue.get(FIRST, id)?)?;
        assert_eq!((saved.state, saved.confirmed_parts), (JobState::Ready, 1));
        assert_eq!(store.calls, [0]);
    }
    drop(queue);
    let mut queue = Queue::open(&db)?;
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 5)?,
        SnapshotTick::Attempt {
            outcome: Ok(UploadStep::PartConfirmed),
            ..
        }
    ));
    let mut checks = 0;
    assert!(matches!(
        queue.tick_snapshot_cancellable(
            &root,
            &mut store,
            10,
            || 6,
            || {
                checks += 1;
                checks < 3
            }
        )?,
        SnapshotTick::Attempt {
            outcome: Err(TransferError::Cancelled),
            ..
        }
    ));
    assert!(store.published.is_none());
    assert_eq!(required(queue.get(FIRST, id)?)?.confirmed_parts, 2);
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 7)?,
        SnapshotTick::Attempt {
            outcome: Ok(UploadStep::Published),
            ..
        }
    ));
    assert_eq!(store.calls, [0, 1]);
    assert_eq!(store.inspected, 0);
    Ok(())
}

#[test]
fn snapshot_tick_respects_fifo_and_never_claims_an_unsupported_head()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let root = scratch.path().join("snapshots");
    let mut queue = Queue::open(&path)?;
    let mut store = FakeStore::default();
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 1)?,
        SnapshotTick::Idle(SnapshotIdle::NoRunnableJob)
    ));
    let head = queue.enqueue(OTHER, 1)?;
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(2))?,
        max_bytes: 4,
    };
    let upload = queue.enqueue_snapshot_upload(&root, FIRST, 2, &b"abcd"[..], policy, || true)?;
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 2)?,
        SnapshotTick::Idle(SnapshotIdle::OtherJobAtHead)
    ));
    assert_eq!(required(queue.get(OTHER, head)?)?.state, JobState::Ready);
    assert_eq!(required(queue.get(FIRST, upload)?)?.state, JobState::Ready);
    assert!(store.calls.is_empty());
    let mut other = Queue::open(&path)?;
    let lease = required(other.claim(3, 10)?)?;
    assert_eq!(lease.job().id, head);
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 3)?,
        SnapshotTick::Idle(SnapshotIdle::ActiveLease)
    ));
    other.finish(&lease, 3)?;
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 4)?,
        SnapshotTick::Attempt { job, outcome: Ok(UploadStep::PartConfirmed) }
            if job.id == upload && job.confirmed_parts == 0
    ));
    assert_eq!(store.calls, [0]);
    assert!(store.published.is_none());
    assert_eq!(required(queue.get(FIRST, upload)?)?.confirmed_parts, 1);
    Ok(())
}

#[test]
fn snapshot_tick_does_not_bypass_durable_cooldown_or_review()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let root = scratch.path().join("snapshots");
    let mut queue = Queue::open(&path)?;
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 4,
    };
    let first = queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"abcd"[..], policy, || true)?;
    let second = queue.enqueue_snapshot_upload(&root, OTHER, 1, &b"wxyz"[..], policy, || true)?;
    let mut store = FakeStore {
        refusal: Some(StoreError::FloodWait(required(NonZeroU64::new(5))?)),
        publication_uncertain: true,
        ..FakeStore::default()
    };
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 1)?,
        SnapshotTick::Attempt { job, outcome: Ok(UploadStep::Waiting) } if job.id == first
    ));
    drop(queue);
    let mut queue = Queue::open(&path)?;
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 5)?,
        SnapshotTick::Idle(SnapshotIdle::CoolingDown { until: 6 })
    ));
    assert_eq!(store.calls, [0]);
    assert_eq!(required(queue.get(OTHER, second)?)?.state, JobState::Ready);
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 6)?,
        SnapshotTick::Attempt { job, outcome: Ok(UploadStep::PartConfirmed) } if job.id == first
    ));
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 7)?,
        SnapshotTick::Attempt { job, outcome: Err(TransferError::StoreUncertain) } if job.id == first
    ));
    drop(queue);
    let mut queue = Queue::open(&path)?;
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 8)?,
        SnapshotTick::Idle(SnapshotIdle::AwaitingReview)
    ));
    assert_eq!(store.calls, [0, 0]);
    assert_eq!(store.inspected, 0);
    let plan = required(queue.load_upload_plan(FIRST, first)?)?;
    assert_eq!(
        queue.reconcile_upload(FIRST, first, &plan, &mut store, || 9)?,
        RecoveryStep::Published
    );
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 10)?,
        SnapshotTick::Attempt { job, outcome: Ok(UploadStep::PartConfirmed) } if job.id == second
    ));
    assert_eq!(store.calls, [0, 0, 0]);
    Ok(())
}

#[test]
fn snapshot_tick_releases_untouched_lease_when_cooldown_arrives_during_preflight()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let root = scratch.path().join("snapshots");
    let mut queue = Queue::open(&path)?;
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 4,
    };
    let id = queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"abcd"[..], policy, || true)?;
    let observer = rusqlite::Connection::open(&path)?;
    let samples = Cell::new(0);
    let mut store = FakeStore::default();
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || {
            samples.set(samples.get() + 1);
            if samples.get() == 4 {
                // Claim and both preflight validations have finished. Simulate a wait
                // learned by another connection before the no-I/O barrier commits.
                assert!(observer.execute("UPDATE gate SET cooldown_until=9 WHERE singleton=1", []).is_ok());
            }
            2
        })?,
        SnapshotTick::Attempt { job, outcome: Ok(UploadStep::Waiting) } if job.id == id
    ));
    assert!(store.calls.is_empty());
    assert_eq!(required(queue.get(FIRST, id)?)?.state, JobState::Ready);
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 8)?,
        SnapshotTick::Idle(SnapshotIdle::CoolingDown { until: 9 })
    ));
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 9)?,
        SnapshotTick::Attempt {
            outcome: Ok(UploadStep::PartConfirmed),
            ..
        }
    ));
    assert_eq!(store.calls, [0]);
    Ok(())
}

#[test]
fn snapshot_repair_requires_the_full_manifest_and_resumes_at_original_checkpoint()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let root = scratch.path().join("snapshots");
    let mut queue = Queue::open(&path)?;
    let mut store = FakeStore::default();
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 8,
    };
    let id = queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"abcdefgh"[..], policy, || true)?;
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 1)?,
        SnapshotTick::Attempt {
            outcome: Ok(UploadStep::PartConfirmed),
            ..
        }
    ));
    let original = required(fs::read_dir(root.join("1/2"))?.next())??.path();
    fs::write(&original, b"deadbeef")?;
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 2)?,
        SnapshotTick::Attempt {
            outcome: Err(TransferError::PartMismatch),
            ..
        }
    ));
    // In-place restoration must verify even the prefix already present at the store.
    fs::write(&original, b"BAD!efgh")?;
    assert!(matches!(
        queue.resume_repaired_snapshot(&root, FIRST, id),
        Err(TransferError::PartMismatch)
    ));
    assert_eq!(store.calls, [0]);
    fs::write(&original, b"deadbeef")?;
    // A matching next ordinal is not enough: the already sent prefix must match too.
    assert!(matches!(
        queue.repair_snapshot_upload(&root, FIRST, id, &b"BAD!efgh"[..], || true),
        Err(TransferError::PartMismatch)
    ));
    assert!(matches!(
        queue.repair_snapshot_upload(&root, FIRST, id, &b"abcdefgh!"[..], || true),
        Err(TransferError::Source(error)) if error.kind() == io::ErrorKind::FileTooLarge
    ));
    assert!(matches!(
        queue.repair_snapshot_upload(&root, FIRST, id, &b"abcdefgh"[..], || false),
        Err(TransferError::Source(error)) if error.kind() == io::ErrorKind::Interrupted
    ));
    assert!(matches!(
        queue.repair_snapshot_upload(&root, OTHER, id, &b"abcdefgh"[..], || unreachable!()),
        Err(TransferError::Queue(QueueError::StaleLease))
    ));
    assert_eq!(fs::read_dir(root.join("1/2"))?.count(), 1);
    let job = required(queue.get(FIRST, id)?)?;
    assert_eq!(
        (job.state, job.confirmed_parts),
        (JobState::SourceBlocked, 1)
    );
    queue.repair_snapshot_upload(&root, FIRST, id, &b"abcdefgh"[..], || true)?;
    assert_eq!(fs::read(&original)?, b"deadbeef");
    assert_eq!(fs::read_dir(root.join("1/2"))?.count(), 2);
    drop(queue);
    let mut queue = Queue::open(&path)?;
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 3)?,
        SnapshotTick::Attempt { job, outcome: Ok(UploadStep::PartConfirmed) }
            if job.id == id && job.confirmed_parts == 1
    ));
    assert!(matches!(
        queue.tick_snapshot(&root, &mut store, 10, || 4)?,
        SnapshotTick::Attempt {
            outcome: Ok(UploadStep::Published),
            ..
        }
    ));
    assert_eq!(store.calls, [0, 1]);
    Ok(())
}

#[test]
fn stale_snapshot_repair_cannot_replace_a_different_committed_repair()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("upload.db");
    let root = scratch.path().join("snapshots");
    let mut queue = Queue::open(&path)?;
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 4,
    };
    let id = queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"abcd"[..], policy, || true)?;
    let original = required(fs::read_dir(root.join("1/2"))?.next())??.path();
    fs::remove_file(original)?;
    let lease = required(queue.claim(1, 10)?)?;
    let mut store = FakeStore::default();
    assert!(
        queue
            .snapshot_upload_step(&root, &lease, &mut store, || 1)
            .is_err()
    );
    let second = Queue::open(&path)?;
    let mut other_ran = false;
    let mut winner = None;
    let check = rusqlite::Connection::open(&path)?;
    assert!(matches!(
        queue.repair_snapshot_upload(&root, FIRST, id, &b"abcd"[..], || {
            if !other_ran {
                other_ran = true;
                assert!(
                    second
                        .repair_snapshot_upload(&root, FIRST, id, &b"abcd"[..], || true)
                        .is_ok()
                );
                winner = check
                    .query_row("SELECT snapshot_key FROM jobs WHERE id=?1", [id], |row| {
                        row.get::<_, String>(0)
                    })
                    .ok();
            }
            true
        }),
        Err(TransferError::Queue(QueueError::StaleLease))
    ));
    let saved: String =
        check.query_row("SELECT snapshot_key FROM jobs WHERE id=?1", [id], |row| {
            row.get(0)
        })?;
    assert_eq!(saved, required(winner)?);
    assert_eq!(required(queue.get(FIRST, id)?)?.state, JobState::Ready);
    assert_eq!(fs::read(root.join("1/2").join(saved))?, b"abcd");
    assert!(store.calls.is_empty());
    Ok(())
}

#[test]
fn snapshot_audit_is_scoped_bounded_and_read_only() -> Result<(), Box<dyn std::error::Error>> {
    use std::num::NonZeroUsize;
    use tg_core::SnapshotAudit;

    let scratch = Scratch::create()?;
    let db = scratch.path().join("audit.db");
    let queue = Queue::open(&db)?;
    let root = scratch.path().join("snapshots");
    let budget = required(NonZeroUsize::new(8))?;
    assert_eq!(
        queue.audit_snapshots(&root, FIRST, budget)?,
        SnapshotAudit::default()
    );
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 4,
    };
    let id = queue.enqueue_snapshot_upload(&root, FIRST, 1, &b"abcd"[..], policy, || true)?;
    let before = required(queue.get(FIRST, id)?)?;
    let first = root.join(format!("{}/{}", FIRST.account, FIRST.room));
    let other = root.join(format!("{}/{}", OTHER.account, OTHER.room));
    let file = required(fs::read_dir(&first)?.next())??.path();
    let key = required(file.file_name())?;
    let partial = file.with_extension("partial");
    fs::write(&partial, b"in progress")?;
    fs::create_dir(first.join("unknown"))?;
    fs::create_dir_all(&other)?;
    let foreign_copy = other.join(key);
    fs::copy(&file, &foreign_copy)?;
    assert_eq!(
        queue.audit_snapshots(&root, FIRST, budget)?,
        SnapshotAudit {
            referenced: 1,
            staging: 1,
            unexpected: 1,
            ..SnapshotAudit::default()
        }
    );
    assert_eq!(
        queue.audit_snapshots(&root, OTHER, NonZeroUsize::MIN)?,
        SnapshotAudit {
            unreferenced_at_read: 1,
            ..SnapshotAudit::default()
        }
    );
    let capped = queue.audit_snapshots(&root, FIRST, NonZeroUsize::MIN)?;
    assert!(capped.truncated);
    assert_eq!(capped.referenced + capped.staging + capped.unexpected, 1);
    assert!(matches!(
        queue.audit_snapshots(&root, FIRST, required(NonZeroUsize::new(129))?),
        Err(TransferError::Queue(QueueError::InvalidInput))
    ));
    assert_eq!(required(queue.get(FIRST, id)?)?, before);
    assert_eq!(fs::read(&file)?, b"abcd");
    assert_eq!(fs::read(&foreign_copy)?, b"abcd");
    assert_eq!(fs::read(&partial)?, b"in progress");
    Ok(())
}

#[cfg(unix)]
#[test]
fn snapshot_audit_does_not_follow_scope_symlinks() -> Result<(), Box<dyn std::error::Error>> {
    use std::num::NonZeroUsize;
    use std::os::unix::fs::symlink;

    let scratch = Scratch::create()?;
    let queue = Queue::open(&scratch.path().join("audit.db"))?;
    let root = scratch.path().join("snapshots");
    let account = root.join(FIRST.account.to_string());
    fs::create_dir_all(&account)?;
    symlink(scratch.path(), account.join(FIRST.room.to_string()))?;
    assert!(matches!(
        queue.audit_snapshots(&root, FIRST, NonZeroUsize::MIN),
        Err(TransferError::Queue(QueueError::InvalidInput))
    ));
    Ok(())
}

#[test]
fn expired_undispatched_snapshot_is_reclaimed_without_inspection()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let root = scratch.path().join("snapshots");
    let mut original = Queue::open(&path)?;
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 4,
    };
    let id = original.enqueue_snapshot_upload(&root, FIRST, 1, &b"abcd"[..], policy, || true)?;
    let old = required(original.claim(1, 4)?)?;
    let mut reopened = Queue::open(&path)?;
    let mut store = FakeStore::default();
    assert!(matches!(
        reopened.tick_snapshot(&root, &mut store, 4, || 4)?,
        SnapshotTick::Idle(SnapshotIdle::ActiveLease)
    ));
    let new = required(reopened.claim(5, 4)?)?;
    assert_eq!(new.job().id, id);
    assert_eq!(new.job().confirmed_parts, 0);
    assert!(matches!(
        original.snapshot_upload_step(&root, &old, &mut store, || 5),
        Err(TransferError::Queue(QueueError::StaleLease))
    ));
    assert!(store.calls.is_empty());
    assert_eq!(
        reopened.snapshot_upload_step(&root, &new, &mut store, || 5)?,
        UploadStep::PartConfirmed
    );
    assert_eq!(store.calls, [0]);
    assert_eq!(store.inspected, 0);
    Ok(())
}

#[test]
fn reference_pages_count_missing_and_nonregular_without_reading_file_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    use tg_core::SnapshotReferencePage;

    let scratch = Scratch::create()?;
    let db = scratch.path().join("reference-audit.db");
    let queue = Queue::open(&db)?;
    let root = scratch.path().join("snapshots");
    for object in 1..=50 {
        queue.enqueue(FIRST, object)?;
    }
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: 4,
    };
    let missing = queue.enqueue_snapshot_upload(&root, FIRST, 51, &b"abcd"[..], policy, || true)?;
    let first_dir = root.join("1/2");
    let missing_path = required(fs::read_dir(&first_dir)?.next())??.path();
    let foreign_dir = root.join("2/2");
    fs::create_dir_all(&foreign_dir)?;
    fs::rename(
        &missing_path,
        foreign_dir.join(required(missing_path.file_name())?),
    )?;
    queue.enqueue_snapshot_upload(&root, FIRST, 52, &b"efgh"[..], policy, || true)?;
    let not_regular = required(fs::read_dir(&first_dir)?.next())??.path();
    fs::remove_file(&not_regular)?;
    fs::create_dir(&not_regular)?;
    queue.enqueue_snapshot_upload(&root, FIRST, 53, &b"ijkl"[..], policy, || true)?;
    queue.enqueue_snapshot_upload(&root, OTHER, 1, &b"mnop"[..], policy, || true)?;
    let first = queue.snapshot_reference_page(&root, FIRST, 0)?;
    assert_eq!(
        first,
        SnapshotReferencePage {
            jobs_examined: 50,
            next_after: Some(50),
            ..SnapshotReferencePage::default()
        }
    );
    assert_eq!(
        queue.snapshot_reference_page(&root, FIRST, required(first.next_after)?)?,
        SnapshotReferencePage {
            jobs_examined: 3,
            regular_file: 1,
            missing: 1,
            not_regular: 1,
            next_after: None,
        }
    );
    assert_eq!(
        queue.snapshot_reference_page(&root, OTHER, 0)?.regular_file,
        1
    );
    assert_eq!(
        queue
            .snapshot_reference_page(&root.join("not-present"), FIRST, 50)?
            .missing,
        3
    );
    assert_eq!(required(queue.get(FIRST, missing)?)?.state, JobState::Ready);
    assert!(not_regular.is_dir());
    Ok(())
}

#[test]
fn part_count_limit_probes_one_byte_and_leaves_no_partial_snapshot()
-> Result<(), Box<dyn std::error::Error>> {
    const CAP: usize = 32_768 * 4;
    let data = vec![42; CAP + 4];
    let part_bytes = required(NonZeroU64::new(4))?;
    let exact = UploadPlan::scan(&data[..CAP], part_bytes)?;
    assert_eq!(exact.manifest().parts().len(), 32_768);
    let mut source = Cursor::new(&data);
    assert!(matches!(
        UploadPlan::scan(&mut source, part_bytes),
        Err(TransferError::InvalidPlan)
    ));
    assert_eq!(source.position(), CAP as u64 + 1);
    let template = exact.manifest().parts()[0];
    assert!(matches!(
        Manifest::v1(vec![template; 32_769], CAP as u64 + 4),
        Err(tg_core::DownloadError::InvalidManifest)
    ));
    let scratch = Scratch::create()?;
    let queue = Queue::open(&scratch.path().join("queue.db"))?;
    let root = scratch.path().join("snapshots");
    source.set_position(0);
    assert!(matches!(
        queue.enqueue_snapshot_upload(
            &root,
            FIRST,
            1,
            &mut source,
            SnapshotPolicy {
                part_bytes,
                max_bytes: u64::MAX,
            },
            || true,
        ),
        Err(TransferError::Source(error)) if error.kind() == io::ErrorKind::FileTooLarge
    ));
    assert_eq!(source.position(), CAP as u64 + 1);
    assert!(queue.list_jobs(FIRST, 0)?.is_empty());
    assert_eq!(fs::read_dir(root.join("1/2"))?.count(), 0);
    Ok(())
}

#[test]
fn snapshot_retries_interrupted_source_at_exact_limit_and_honors_cancellation()
-> Result<(), Box<dyn std::error::Error>> {
    struct InterruptReads<'a> {
        data: Cursor<&'static [u8]>,
        calls: &'a Cell<u32>,
    }
    impl Read for InterruptReads<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let call = self.calls.get();
            self.calls.set(call + 1);
            if call.is_multiple_of(2) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.data.read(buffer)
        }
    }

    let scratch = Scratch::create()?;
    let queue = Queue::open(&scratch.path().join("upload.db"))?;
    let root = scratch.path().join("snapshots");
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(3))?,
        max_bytes: 3,
    };
    let calls = Cell::new(0);
    let source = || InterruptReads {
        data: Cursor::new(b"abc"),
        calls: &calls,
    };
    assert!(matches!(
        queue.enqueue_snapshot_upload(&root, FIRST, 1, source(), policy, || calls.get() < 3),
        Err(TransferError::Source(error)) if error.kind() == io::ErrorKind::Interrupted
    ));
    assert_eq!(calls.get(), 3);
    assert!(queue.list_jobs(FIRST, 0)?.is_empty());
    assert_eq!(fs::read_dir(root.join("1/2"))?.count(), 0);

    calls.set(0);
    let id = queue.enqueue_snapshot_upload(&root, FIRST, 1, source(), policy, || true)?;
    assert_eq!(calls.get(), 4);
    assert_eq!(queue.list_jobs(FIRST, 0)?[0].id, id);
    let file = required(fs::read_dir(root.join("1/2"))?.next())??;
    assert_eq!(fs::read(file.path())?, b"abc");
    Ok(())
}
