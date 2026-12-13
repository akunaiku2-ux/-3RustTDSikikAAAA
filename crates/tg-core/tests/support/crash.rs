//! Cross-process fixture only. Not a network or production store adapter.
use super::{FIRST, OTHER, Scratch, required};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Cursor, Read};
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use tg_core::{
    JobState, Manifest, Part, PartStore, Queue, RecoveryStep, SnapshotIdle, SnapshotPolicy,
    SnapshotTick, StoreError, StoreProof, UploadPlan, UploadStep, UploadTarget, publish_verified,
};

const CHILD_ROOT: &str = "TGCORE_TEST_CRASH_ROOT";
const CHILD_CUT: &str = "TGCORE_TEST_CRASH_CUT";
const ABRUPT_EXIT: i32 = 86;
const LEASE_SECONDS: i64 = 5;
const PAYLOAD: &[u8] = b"abcdefgh";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    None,
    BeforePart,
    AfterPart,
    AfterPublish,
}

impl Cut {
    fn child_arg(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::BeforePart => "before-part",
            Self::AfterPart => "after-part",
            Self::AfterPublish => "after-publish",
        }
    }

    fn now(self) -> i64 {
        match self {
            Self::None => 0,
            Self::BeforePart => 10,
            Self::AfterPart => 20,
            Self::AfterPublish => 30,
        }
    }
}

struct DiskStore {
    root: PathBuf,
    cut: Cut,
    writes: usize,
}

impl DiskStore {
    fn new(root: &Path, cut: Cut) -> Self {
        Self {
            root: root.join("store"),
            cut,
            writes: 0,
        }
    }

    fn target(&self, target: UploadTarget) -> PathBuf {
        self.root
            .join(target.space.account.to_string())
            .join(target.space.room.to_string())
            .join(target.object.to_string())
            .join(target.job_id.to_string())
    }

    fn part(&self, target: UploadTarget, ordinal: usize) -> PathBuf {
        self.target(target).join(format!("part-{ordinal}"))
    }

    fn publication(&self, target: UploadTarget) -> PathBuf {
        self.target(target).join("published")
    }

    fn write_piece(path: &Path, part: Part, source: &mut dyn Read) -> Result<(), StoreError> {
        let dir = path.parent().ok_or(StoreError::Uncertain)?;
        fs::create_dir_all(dir).map_err(|_| StoreError::Uncertain)?;
        let manifest = Manifest::v1(vec![part], part.bytes).map_err(|_| StoreError::Uncertain)?;
        let mut source = Some(source);
        publish_verified(
            &manifest,
            |_| source.take(),
            &path.with_extension("partial"),
            path,
        )
        .map_err(|_| StoreError::Uncertain)
    }
}

fn describe(bytes: &[u8]) -> Part {
    Part {
        bytes: bytes.len() as u64,
        sha256: Sha256::digest(bytes).into(),
    }
}

// The only publication in this fixture is a manifest receipt, scoped by path.
// Byte equality on the assembled file alone would not prove the same part boundaries.
fn receipt(manifest: &Manifest) -> Vec<u8> {
    let mut bytes = b"tg-test-publication-1\0".to_vec();
    bytes.extend_from_slice(&manifest.bytes().to_be_bytes());
    for part in manifest.parts() {
        bytes.extend_from_slice(&part.bytes.to_be_bytes());
        bytes.extend_from_slice(&part.sha256);
    }
    bytes
}

fn piece_proof(path: &Path, expected: Part) -> Result<StoreProof, StoreError> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // The caller has joined its writer; an incomplete artifact is still
            // not evidence of a clean retry in this fixture.
            return match fs::symlink_metadata(path.with_extension("partial")) {
                Ok(_) => Ok(StoreProof::Unknown),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(StoreProof::Absent),
                Err(_) => Err(StoreError::Uncertain),
            };
        }
        Err(_) => return Err(StoreError::Uncertain),
    };
    let mut digest = Sha256::new();
    let mut limited = (&mut file).take(expected.bytes);
    let mut chunk = [0; 4096];
    loop {
        let got = limited
            .read(&mut chunk)
            .map_err(|_| StoreError::Uncertain)?;
        if got == 0 {
            break;
        }
        digest.update(&chunk[..got]);
    }
    let consumed = expected.bytes - limited.limit();
    let mut extra = [0; 1];
    let hash: [u8; 32] = digest.finalize().into();
    if consumed == expected.bytes
        && file.read(&mut extra).map_err(|_| StoreError::Uncertain)? == 0
        && hash == expected.sha256
    {
        Ok(StoreProof::Exact)
    } else {
        Ok(StoreProof::Unknown)
    }
}

impl PartStore for DiskStore {
    fn put_part(
        &mut self,
        target: UploadTarget,
        ordinal: usize,
        part: Part,
        source: &mut dyn Read,
    ) -> Result<(), StoreError> {
        if self.cut == Cut::BeforePart {
            process::exit(ABRUPT_EXIT);
        }
        Self::write_piece(&self.part(target, ordinal), part, source)?;
        self.writes += 1;
        if self.cut == Cut::AfterPart {
            process::exit(ABRUPT_EXIT);
        }
        Ok(())
    }

    fn publish(&mut self, target: UploadTarget, manifest: &Manifest) -> Result<(), StoreError> {
        for (ordinal, part) in manifest.parts().iter().copied().enumerate() {
            if self.inspect_part(target, ordinal, part)? != StoreProof::Exact {
                return Err(StoreError::Uncertain);
            }
        }
        let marker = receipt(manifest);
        Self::write_piece(
            &self.publication(target),
            describe(&marker),
            &mut Cursor::new(marker),
        )?;
        self.writes += 1;
        if self.cut == Cut::AfterPublish {
            process::exit(ABRUPT_EXIT);
        }
        Ok(())
    }

    fn inspect_part(
        &mut self,
        target: UploadTarget,
        ordinal: usize,
        part: Part,
    ) -> Result<StoreProof, StoreError> {
        piece_proof(&self.part(target, ordinal), part)
    }

    fn inspect_publication(
        &mut self,
        target: UploadTarget,
        manifest: &Manifest,
    ) -> Result<StoreProof, StoreError> {
        let proof = piece_proof(&self.publication(target), describe(&receipt(manifest)))?;
        if proof == StoreProof::Exact {
            for (ordinal, part) in manifest.parts().iter().copied().enumerate() {
                if self.inspect_part(target, ordinal, part)? != StoreProof::Exact {
                    return Ok(StoreProof::Unknown);
                }
            }
        }
        Ok(proof)
    }
}

#[test]
fn subprocess_fixture() -> Result<(), Box<dyn std::error::Error>> {
    let Some(root) = std::env::var_os(CHILD_ROOT).map(PathBuf::from) else {
        return Ok(());
    };
    let cut = match std::env::var(CHILD_CUT)?.as_str() {
        "before-part" => Cut::BeforePart,
        "after-part" => Cut::AfterPart,
        "after-publish" => Cut::AfterPublish,
        _ => return Err(io::Error::other("unknown crash cut").into()),
    };
    let mut queue = Queue::open(&root.join("queue.db"))?;
    let mut store = DiskStore::new(&root, cut);
    let tick = queue.tick_snapshot(&root.join("snapshots"), &mut store, LEASE_SECONDS, || {
        cut.now()
    })?;
    Err(io::Error::other(format!(
        "fixture unexpectedly returned from store: {tick:?}"
    ))
    .into())
}

fn crashed(root: &Path, cut: Cut) -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(std::env::current_exe()?)
        .args(["--exact", "crash::subprocess_fixture", "--nocapture"])
        .env(CHILD_ROOT, root)
        .env(CHILD_CUT, cut.child_arg())
        .output()?;
    assert_eq!(
        output.status.code(),
        Some(ABRUPT_EXIT),
        "child did not stop in the store: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

fn wait_for_review(
    queue: &mut Queue,
    root: &Path,
    store: &mut DiskStore,
    target: UploadTarget,
    cut: Cut,
    checkpoint: i64,
) -> Result<(), Box<dyn std::error::Error>> {
    let now = cut.now();
    let job = required(queue.get(target.space, target.job_id)?)?;
    assert_eq!(
        (job.state, job.confirmed_parts),
        (JobState::Running, checkpoint)
    );
    assert!(matches!(
        queue.tick_snapshot(root, store, LEASE_SECONDS, || now + LEASE_SECONDS - 1)?,
        SnapshotTick::Idle(SnapshotIdle::ActiveLease)
    ));
    assert!(matches!(
        queue.tick_snapshot(root, store, LEASE_SECONDS, || now + LEASE_SECONDS)?,
        SnapshotTick::Idle(SnapshotIdle::AwaitingReview)
    ));
    Ok(())
}

#[test]
fn crash_cuts_require_store_proof_without_duplicate_parts_or_publications()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let root = scratch.path();
    let path = root.join("queue.db");
    let snapshots = root.join("snapshots");
    let mut store = DiskStore::new(root, Cut::None);
    let queue = Queue::open(&path)?;
    let policy = SnapshotPolicy {
        part_bytes: required(NonZeroU64::new(4))?,
        max_bytes: PAYLOAD.len() as u64,
    };
    let id = queue.enqueue_snapshot_upload(&snapshots, FIRST, 7, PAYLOAD, policy, || true)?;
    let other = queue.enqueue(OTHER, 7)?;
    let target = UploadTarget {
        space: FIRST,
        object: 7,
        job_id: id,
    };
    drop(queue);

    crashed(root, Cut::BeforePart)?;
    assert!(!store.part(target, 0).exists());
    let mut queue = Queue::open(&path)?;
    wait_for_review(
        &mut queue,
        &snapshots,
        &mut store,
        target,
        Cut::BeforePart,
        0,
    )?;
    let partial = store.part(target, 0).with_extension("partial");
    fs::create_dir_all(store.target(target))?;
    fs::write(&partial, b"ab")?;
    assert_eq!(
        queue.reconcile_saved_upload(FIRST, id, &mut store, || 16)?,
        RecoveryStep::StillUncertain
    );
    assert!(matches!(
        queue.tick_snapshot(&snapshots, &mut store, LEASE_SECONDS, || 17)?,
        SnapshotTick::Idle(SnapshotIdle::AwaitingReview)
    ));
    fs::remove_file(partial)?;
    assert_eq!(
        queue.reconcile_saved_upload(FIRST, id, &mut store, || 18)?,
        RecoveryStep::RetrySafe
    );
    drop(queue);

    crashed(root, Cut::AfterPart)?;
    assert_eq!(fs::read(store.part(target, 0))?, b"abcd");
    assert!(!store.publication(target).exists());
    let mut queue = Queue::open(&path)?;
    wait_for_review(
        &mut queue,
        &snapshots,
        &mut store,
        target,
        Cut::AfterPart,
        0,
    )?;
    assert!(
        queue
            .reconcile_saved_upload(OTHER, id, &mut store, || 26)
            .is_err()
    );
    fs::write(store.part(target, 0), b"aXcd")?;
    assert_eq!(
        queue.reconcile_saved_upload(FIRST, id, &mut store, || 26)?,
        RecoveryStep::StillUncertain
    );
    assert_eq!(required(queue.get(FIRST, id)?)?.confirmed_parts, 0);
    fs::write(store.part(target, 0), b"abcd")?;
    assert_eq!(
        queue.reconcile_saved_upload(FIRST, id, &mut store, || 27)?,
        RecoveryStep::PartRecovered
    );
    assert!(matches!(
        queue.tick_snapshot(&snapshots, &mut store, LEASE_SECONDS, || 28)?,
        SnapshotTick::Attempt { job, outcome: Ok(UploadStep::PartConfirmed) }
            if job.id == id && job.confirmed_parts == 1
    ));
    assert!(!store.publication(target).exists());
    drop(queue);

    crashed(root, Cut::AfterPublish)?;
    assert!(store.publication(target).is_file());
    let other_split = UploadPlan::scan(PAYLOAD, required(NonZeroU64::new(8))?)?;
    assert_eq!(
        store
            .inspect_publication(target, other_split.manifest())
            .ok(),
        Some(StoreProof::Unknown)
    );
    let mut queue = Queue::open(&path)?;
    wait_for_review(
        &mut queue,
        &snapshots,
        &mut store,
        target,
        Cut::AfterPublish,
        2,
    )?;
    assert_eq!(required(queue.get(OTHER, other)?)?.state, JobState::Ready);
    // The durable receipt can resolve publication even if the snapshot is gone.
    fs::remove_dir_all(&snapshots)?;
    assert_eq!(
        queue.reconcile_saved_upload(FIRST, id, &mut store, || 36)?,
        RecoveryStep::Published
    );
    assert_eq!(required(queue.get(FIRST, id)?)?.state, JobState::Done);
    assert_eq!(required(queue.claim(37, LEASE_SECONDS)?)?.job().id, other);
    assert_eq!(store.writes, 1); // Only ordinal one ran in the surviving process.
    let plan = required(queue.load_upload_plan(FIRST, id)?)?;
    let destination = root.join("downloaded");
    publish_verified(
        plan.manifest(),
        |ordinal| File::open(store.part(target, ordinal)).ok(),
        &root.join("download.partial"),
        &destination,
    )?;
    assert_eq!(fs::read(destination)?, PAYLOAD);
    Ok(())
}
