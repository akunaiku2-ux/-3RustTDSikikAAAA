use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tg_core::{
    DownloadError, JobState, Manifest, Part, Queue, QueueError, QueueOverview, Space,
    publish_verified, publish_verified_cancellable,
};

const FIRST: Space = Space {
    account: 1,
    room: 2,
};
const OTHER: Space = Space {
    account: 2,
    room: 2,
};

struct Scratch(PathBuf);

impl Scratch {
    fn create() -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let index = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("tg-core-{}-{index}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _cleanup = fs::remove_dir_all(&self.0);
    }
}

fn required<T>(value: Option<T>) -> io::Result<T> {
    value.ok_or_else(|| io::Error::other("fixture expected a value"))
}

#[test]
fn title_search_pages_are_scoped_literal_and_cursor_bounded()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let queue = Queue::open(&path)?;
    for id in (1..=120).rev() {
        queue.index_title(FIRST, id, "Laporan tahunan")?;
        queue.index_title(OTHER, id, "Laporan rahasia")?;
    }
    let first = queue.search_titles(FIRST, "laporan")?;
    assert_eq!(first.len(), 50);
    assert_eq!(first.first().map(|hit| hit.object), Some(1));
    assert_eq!(first.last().map(|hit| hit.object), Some(50));
    drop(queue);

    let queue = Queue::open(&path)?;
    let second = queue.search_titles_page(FIRST, "laporan", 50)?;
    let third = queue.search_titles_page(FIRST, "laporan", 100)?;
    assert_eq!(second.len(), 50);
    assert_eq!(second.first().map(|hit| hit.object), Some(51));
    assert_eq!(second.last().map(|hit| hit.object), Some(100));
    assert_eq!(third.len(), 20);
    assert_eq!(third.last().map(|hit| hit.object), Some(120));
    assert!(queue.search_titles_page(FIRST, "laporan", 120)?.is_empty());
    assert!(queue.search_titles_page(FIRST, "rahasia", 0)?.is_empty());
    assert_eq!(queue.search_titles_page(OTHER, "rahasia", 100)?.len(), 20);
    assert!(
        queue
            .search_titles_page(FIRST, "laporan OR rahasia", 0)?
            .is_empty()
    );
    assert!(queue.search_titles_page(FIRST, "   ", 0)?.is_empty());
    assert!(matches!(
        queue.search_titles_page(FIRST, "laporan", -1),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.search_titles_page(FIRST, &"x".repeat(257), 0),
        Err(QueueError::InvalidInput)
    ));
    Ok(())
}

#[test]
fn checkpoint_and_global_cooldown_survive_reopen() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let mut queue = Queue::open(&path)?;
    let id = queue.enqueue(FIRST, 9)?;
    let other = queue.enqueue(OTHER, 9)?;
    assert!(queue.get(OTHER, id)?.is_none());
    let lease = required(queue.claim(5, 30)?)?;
    assert_eq!(lease.job().id, id);
    let mut concurrent = Queue::open(&path)?;
    assert!(concurrent.claim(6, 30)?.is_none());
    queue.confirm_part(&lease, 7, 1)?;
    assert!(matches!(
        queue.confirm_part(&lease, 8, 3),
        Err(QueueError::StaleLease)
    ));
    queue.flood_wait(&lease, 8, 901)?;
    drop(queue);
    drop(concurrent);

    let mut queue = Queue::open(&path)?;
    assert!(matches!(
        queue.claim(7, 30),
        Err(QueueError::ClockRegressed)
    ));
    assert!(queue.claim(908, 30)?.is_none());
    let resumed = required(queue.claim(909, 30)?)?;
    assert_eq!(resumed.job().id, id);
    assert_eq!(resumed.job().confirmed_parts, 1);
    assert!(matches!(
        queue.finish(&lease, 910),
        Err(QueueError::StaleLease)
    ));
    queue.finish(&resumed, 910)?;
    assert_eq!(required(queue.get(FIRST, id)?)?.state, JobState::Done);
    assert_eq!(required(queue.claim(911, 30)?)?.job().id, other);
    Ok(())
}

#[test]
fn expired_attempt_requires_review_instead_of_automatic_replay()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let mut queue = Queue::open(&path)?;
    let id = queue.enqueue(FIRST, 1)?;
    let lease = required(queue.claim(0, 5)?)?;
    queue.confirm_part(&lease, 2, 1)?;
    drop(queue);

    let mut queue = Queue::open(&path)?;
    assert!(queue.claim(4, 5)?.is_none());
    assert!(queue.claim(5, 5)?.is_none());
    let job = required(queue.get(FIRST, id)?)?;
    assert_eq!(job.state, JobState::NeedsReview);
    assert_eq!(job.confirmed_parts, 1);
    assert!(matches!(
        queue.finish(&lease, 5),
        Err(QueueError::StaleLease)
    ));
    Ok(())
}

#[test]
fn verified_download_never_replaces_an_existing_destination()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let stage = scratch.path().join("staged");
    let dest = scratch.path().join("dest");
    let parts: [&[u8]; 2] = [b"abcd", b"efgh"];
    let manifest = Manifest::v1(
        parts
            .iter()
            .map(|data| Part {
                bytes: 4,
                sha256: Sha256::digest(data).into(),
            })
            .collect(),
        8,
    )?;
    let corrupt = [&b"Abcd"[..], parts[1]];
    let long = [&b"abcde"[..], parts[1]];
    assert!(matches!(
        publish_verified(
            &manifest,
            |i| corrupt.get(i).map(Cursor::new),
            &stage,
            &dest
        ),
        Err(DownloadError::WrongHash)
    ));
    assert!(matches!(
        publish_verified(&manifest, |i| long.get(i).map(Cursor::new), &stage, &dest),
        Err(DownloadError::WrongLength)
    ));
    assert!(!stage.exists() && !dest.exists());
    publish_verified(&manifest, |i| parts.get(i).map(Cursor::new), &stage, &dest)?;
    assert_eq!(fs::read(&dest)?, b"abcdefgh");
    fs::write(&dest, b"existing content")?;
    assert!(publish_verified(&manifest, |i| parts.get(i).map(Cursor::new), &stage, &dest).is_err());
    assert_eq!(fs::read(&dest)?, b"existing content");
    assert!(!stage.exists());
    Ok(())
}

#[test]
fn empty_download_can_cancel_before_staging_or_before_linking()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let stage = scratch.path().join("stage");
    let destination = scratch.path().join("download");
    let manifest = Manifest::v1(Vec::new(), 0)?;
    let no_parts = |_| -> Option<Cursor<&[u8]>> { unreachable!() };

    fs::write(&stage, b"another attempt")?;
    assert!(matches!(
        publish_verified_cancellable(&manifest, no_parts, &stage, &destination, || false),
        Err(DownloadError::Cancelled)
    ));
    assert_eq!(fs::read(&stage)?, b"another attempt");
    fs::remove_file(&stage)?;
    assert!(!destination.exists());

    let mut checks = 0;
    assert!(matches!(
        publish_verified_cancellable(&manifest, no_parts, &stage, &destination, || {
            checks += 1;
            checks < 3 // Empty manifest: before staging, before file sync, then before link.
        }),
        Err(DownloadError::Cancelled)
    ));
    assert_eq!(checks, 3);
    assert!(!stage.exists());
    assert!(!destination.exists());
    publish_verified(&manifest, no_parts, &stage, &destination)?;
    assert_eq!(fs::metadata(destination)?.len(), 0);
    Ok(())
}

#[test]
fn late_flood_wait_outlives_lease_and_blocks_other_account()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let mut queue = Queue::open(&path)?;
    let job = queue.enqueue(FIRST, 1)?;
    queue.enqueue(OTHER, 1)?;
    let lease = required(queue.claim(1, 5)?)?;
    assert!(queue.claim(6, 5)?.is_none());
    assert_eq!(
        required(queue.get(FIRST, job)?)?.state,
        JobState::NeedsReview
    );
    // The response was sampled at 7, but a competing poll commits time 8 first.
    let mut observer = Queue::open(&path)?;
    assert!(observer.claim(8, 5)?.is_none());
    queue.flood_wait(&lease, 7, 10)?;
    drop(queue);
    assert!(matches!(
        observer.claim(7, 5),
        Err(QueueError::ClockRegressed)
    ));
    assert!(observer.claim(17, 5)?.is_none());
    assert_eq!(required(observer.claim(18, 5)?)?.job().id, job);
    Ok(())
}

#[test]
fn fts_tracks_rename_and_scope_after_reopen() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let queue = Queue::open(&path)?;
    queue.index_title(FIRST, 1, "Laporan stok")?;
    queue.index_title(OTHER, 2, "Laporan rahasia")?;
    assert_eq!(queue.search_titles(FIRST, "laporan")?[0].object, 1);
    assert!(queue.search_titles(FIRST, "laporan OR rahasia")?.is_empty());
    queue.index_title(FIRST, 1, "Inventaris stok")?;
    drop(queue);
    let queue = Queue::open(&path)?;
    assert!(queue.search_titles(FIRST, "laporan")?.is_empty());
    assert_eq!(queue.search_titles(FIRST, "inventaris stok")?[0].object, 1);
    assert_eq!(queue.search_titles(OTHER, "laporan")?[0].object, 2);
    Ok(())
}

#[path = "support/crash.rs"]
mod crash;
#[path = "support/upload.rs"]
mod upload;

#[test]
fn upgrades_v2_without_losing_jobs_and_search() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("v2.db");
    let old = rusqlite::Connection::open(&path)?;
    old.execute_batch(include_str!("../src/queue/schema.sql"))?;
    old.execute_batch(include_str!("../src/queue/index.sql"))?;
    old.execute_batch(
        "INSERT INTO jobs (id, account, space, object, checkpoint) VALUES (7, 1, 2, 3, 2);
         INSERT INTO entries (account, space, object, title) VALUES (1, 2, 3, 'fixture lama');",
    )?;
    drop(old);
    let mut queue = Queue::open(&path)?;
    let job = required(queue.get(FIRST, 7)?)?;
    assert_eq!((job.object, job.confirmed_parts), (3, 2));
    assert_eq!(queue.search_titles(FIRST, "fixture")?[0].object, 3);
    let lease = required(queue.claim(1, 10)?)?;
    queue.finish(&lease, 2)?;
    Ok(())
}

#[test]
fn folder_listing_and_moves_are_scoped_after_reopen() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("folders.db");
    let queue = Queue::open(&path)?;
    queue.create_folder(FIRST, 1, None, "Berkas")?;
    queue.create_folder(FIRST, 2, Some(1), "Laporan")?;
    queue.index_title(FIRST, 3, "Stok lama")?;
    queue.create_folder(OTHER, 4, None, "Folder akun lain")?;
    assert!(queue.move_file(FIRST, 3, Some(4)).is_err());
    assert!(queue.create_folder(OTHER, 5, Some(1), "Gagal").is_err());
    assert!(queue.index_title(FIRST, 1, "Bukan folder").is_err());
    assert!(queue.move_file(FIRST, 1, Some(2)).is_err());
    queue.move_file(FIRST, 3, Some(2))?;
    queue.index_title(FIRST, 3, "Stok baru")?;
    drop(queue);

    let queue = Queue::open(&path)?;
    let root = queue.list_children(FIRST, None, 0)?;
    assert_eq!(root.len(), 1);
    assert!(root[0].is_folder);
    assert_eq!(queue.list_children(FIRST, Some(1), 0)?[0].object, 2);
    assert!(queue.list_children(FIRST, Some(2), 3)?.is_empty());
    assert_eq!(
        queue.list_children(FIRST, Some(2), 0)?[0].title,
        "Stok baru"
    );
    assert!(queue.list_children(OTHER, Some(2), 0)?.is_empty());
    assert_eq!(queue.search_titles(FIRST, "stok baru")?[0].object, 3);
    Ok(())
}

#[test]
fn job_status_pages_preserve_scope_and_read_only_semantics()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let mut queue = Queue::open(&path)?;
    let other_room = Space {
        account: FIRST.account,
        room: FIRST.room + 1,
    };
    let id = queue.enqueue(FIRST, 1)?;
    let other_id = queue.enqueue(OTHER, 1)?;
    let room_id = queue.enqueue(other_room, 1)?;
    for object in 2..=52 {
        queue.enqueue(FIRST, object)?;
    }
    let lease = required(queue.claim(10, 5)?)?;
    queue.confirm_part(&lease, 11, 1)?;
    let first = queue.list_jobs(FIRST, 0)?;
    assert_eq!(first.len(), 50);
    assert_eq!(first[0].id, id);
    assert_eq!(first[0].state, JobState::Running);
    assert_eq!(first[0].confirmed_parts, 1);
    assert!(first.iter().all(|job| job.space == FIRST));
    assert!(first.windows(2).all(|pair| pair[0].id < pair[1].id));
    let second = queue.list_jobs(FIRST, required(first.last())?.id)?;
    assert_eq!(second.len(), 2);
    assert_eq!(second[0].object, 51);
    assert_eq!(second[1].object, 52);
    assert!(queue.list_jobs(FIRST, second[1].id)?.is_empty());
    assert_eq!(queue.list_jobs(OTHER, 0)?[0].id, other_id);
    assert_eq!(queue.list_jobs(other_room, 0)?[0].id, room_id);
    assert!(matches!(
        queue.list_jobs(FIRST, -1),
        Err(QueueError::InvalidInput)
    ));
    // Reads neither mark the expired lease nor advance the scheduler clock.
    assert_eq!(queue.list_jobs(FIRST, 0)?[0].state, JobState::Running);
    assert!(queue.claim(14, 5)?.is_none());
    assert!(queue.claim(15, 5)?.is_none());
    drop(queue);
    let queue = Queue::open(&path)?;
    let reviewed = queue.list_jobs(FIRST, 0)?[0];
    assert_eq!(reviewed.state, JobState::NeedsReview);
    assert_eq!(reviewed.confirmed_parts, 1);
    Ok(())
}

#[test]
fn version_four_queue_accepts_status_index_without_losing_jobs()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let old = rusqlite::Connection::open(&path)?;
    for migration in [
        include_str!("../src/queue/schema.sql"),
        include_str!("../src/queue/index.sql"),
        include_str!("../src/queue/upload.sql"),
        include_str!("../src/queue/folders.sql"),
    ] {
        old.execute_batch(migration)?;
    }
    old.execute(
        "INSERT INTO jobs (id, account, space, object, checkpoint, state) VALUES (14, 1, 2, 8, 3, 3)",
        [],
    )?;
    drop(old);
    let queue = Queue::open(&path)?;
    let jobs = queue.list_jobs(FIRST, 0)?;
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].id, 14);
    assert_eq!(jobs[0].object, 8);
    assert_eq!(jobs[0].confirmed_parts, 3);
    assert_eq!(jobs[0].state, JobState::NeedsReview);
    Ok(())
}

#[test]
fn queue_overview_is_read_only_and_reports_stored_state_not_live_execution()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let mut queue = Queue::open(&path)?;
    assert_eq!(queue.overview()?, QueueOverview::Empty);
    let id = queue.enqueue(FIRST, 1)?;
    assert_eq!(queue.overview()?, QueueOverview::Queued);
    let lease = required(queue.claim(10, 5)?)?;
    let db = rusqlite::Connection::open(&path)?;
    let before: (i64, i64, i64) = db.query_row(
        "SELECT last_clock, cooldown_until, lease_until FROM gate CROSS JOIN jobs",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    assert_eq!(queue.overview()?, QueueOverview::PreviouslyRunning);
    let after: (i64, i64, i64) = db.query_row(
        "SELECT last_clock, cooldown_until, lease_until FROM gate CROSS JOIN jobs",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    assert_eq!(before, after);
    queue.finish(&lease, 11)?;
    assert_eq!(queue.overview()?, QueueOverview::Completed);
    let awaiting = queue.enqueue(OTHER, 2)?;
    assert_eq!(queue.overview()?, QueueOverview::Queued);
    let lease = required(queue.claim(12, 1)?)?;
    assert_eq!(lease.job().id, awaiting);
    assert!(queue.claim(13, 1)?.is_none());
    assert_eq!(queue.overview()?, QueueOverview::NeedsReview);
    assert_eq!(required(queue.get(FIRST, id)?)?.state, JobState::Done);
    Ok(())
}

#[test]
fn queue_overview_prioritizes_repair_attention_without_exposing_scope()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let queue = Queue::open(&path)?;
    let db = rusqlite::Connection::open(&path)?;
    db.execute(
        "INSERT INTO jobs (account, space, object, upload_plan, plan_bytes, snapshot_key, source_blocked)
         VALUES (20, 30, 40, zeroblob(32), x'01', lower(hex(randomblob(16))), 1)",
        [],
    )?;
    queue.enqueue(FIRST, 1)?;
    assert_eq!(queue.overview()?, QueueOverview::SourceBlocked);
    db.execute(
        "INSERT INTO jobs (account, space, object, state) VALUES (55, 66, 77, 3)",
        [],
    )?;
    assert_eq!(queue.overview()?, QueueOverview::NeedsReview);
    assert_eq!(queue.list_jobs(FIRST, 0)?.len(), 1);
    Ok(())
}

#[test]
fn migrating_v8_keeps_active_snapshot_claim_conservative() -> Result<(), Box<dyn std::error::Error>>
{
    let scratch = Scratch::create()?;
    let path = scratch.path().join("queue.db");
    let old = rusqlite::Connection::open(&path)?;
    for migration in [
        include_str!("../src/queue/schema.sql"),
        include_str!("../src/queue/index.sql"),
        include_str!("../src/queue/upload.sql"),
        include_str!("../src/queue/folders.sql"),
        include_str!("../src/queue/status.sql"),
        include_str!("../src/queue/plan.sql"),
        include_str!("../src/queue/snapshot.sql"),
        include_str!("../src/queue/source-state.sql"),
    ] {
        old.execute_batch(migration)?;
    }
    old.execute(
        "INSERT INTO jobs (id, account, space, object, state, lease_until, generation,
           upload_plan, plan_bytes, snapshot_key)
         VALUES (1, 1, 2, 3, 1, 5, 1, zeroblob(32), x'01', '00000000000000000000000000000000')",
        [],
    )?;
    drop(old);
    let mut queue = Queue::open(&path)?;
    queue.enqueue(OTHER, 2)?;
    assert!(queue.claim(5, 4)?.is_none());
    assert_eq!(required(queue.get(FIRST, 1)?)?.state, JobState::NeedsReview);
    Ok(())
}

#[test]
fn empty_nested_folders_are_pruned_without_touching_files_or_roots()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("prune.db");
    let mut queue = Queue::open(&path)?;
    queue.create_folder(FIRST, 1, None, "Berkas")?;
    queue.create_folder(FIRST, 2, Some(1), "Laporan")?;
    queue.create_folder(FIRST, 3, Some(2), "Tahun dua ribu")?;
    queue.create_folder(FIRST, 4, None, "Kosong di akar")?;
    queue.index_title(FIRST, 5, "Stok")?;
    queue.move_file(FIRST, 5, Some(2))?;
    queue.create_folder(OTHER, 6, None, "Akun lain")?;

    // The file keeps folder 2 alive, so only the empty innermost folder 3 goes.
    let pruned = queue.prune_empty_folders(FIRST)?;
    assert_eq!(pruned.folders_removed, 1);
    assert_eq!(pruned.inconsistent_folders, 0);
    assert_eq!(queue.list_children(FIRST, Some(1), 0)?.len(), 1);
    assert_eq!(queue.search_titles(FIRST, "laporan")?.len(), 1);
    assert!(queue.search_titles(FIRST, "tahun")?.is_empty());
    assert_eq!(queue.search_titles(FIRST, "stok")?.len(), 1);

    // Empty root folders stay; a second prune has nothing left to remove.
    assert_eq!(queue.prune_empty_folders(FIRST)?.folders_removed, 0);
    assert_eq!(queue.list_children(FIRST, None, 0)?.len(), 2);
    assert_eq!(queue.list_children(OTHER, None, 0)?.len(), 1);

    // Once the last file leaves folder 2, that nested folder is pruned too.
    queue.move_file(FIRST, 5, None)?;
    assert_eq!(queue.prune_empty_folders(FIRST)?.folders_removed, 1);
    drop(queue);

    let mut queue = Queue::open(&path)?;
    assert_eq!(queue.list_children(FIRST, None, 0)?.len(), 3);
    assert!(queue.list_children(FIRST, Some(1), 0)?.is_empty());
    assert!(queue.search_titles(FIRST, "laporan")?.is_empty());
    assert_eq!(queue.prune_empty_folders(FIRST)?.folders_removed, 0);
    Ok(())
}

#[test]
fn prune_keeps_orphaned_folders_and_reports_them() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("orphan.db");
    let queue = Queue::open(&path)?;
    queue.create_folder(FIRST, 1, None, "Induk")?;
    queue.create_folder(FIRST, 2, Some(1), "Anak")?;
    drop(queue);

    // A damaged parent reference can only exist if a row was written outside the
    // folder API; this prunes it from candidates instead of guessing a repair.
    let db = rusqlite::Connection::open(&path)?;
    db.execute(
        "INSERT INTO entries (account, space, object, title, parent, is_folder)
         VALUES (1, 2, 3, 'Yatim', 99, 1)",
        [],
    )?;
    db.close()
        .map_err(|(_, error)| Box::<dyn std::error::Error>::from(error))?;

    let mut queue = Queue::open(&path)?;
    let pruned = queue.prune_empty_folders(FIRST)?;
    assert_eq!(pruned.folders_removed, 1);
    assert_eq!(pruned.inconsistent_folders, 1);
    let root = queue.list_children(FIRST, None, 0)?;
    assert_eq!(root.len(), 1);
    assert!(queue.list_children(FIRST, Some(1), 0)?.is_empty());
    Ok(())
}

#[test]
fn prune_outcome_maps_to_a_bridge_result_without_counting_a_failed_call() {
    use tg_core::{
        FolderPruneOutcome, FolderPruneResult, QueueError, TreePrune, classify_prune,
    };
    let zeroed = |outcome| FolderPruneResult {
        outcome,
        folders_removed: 0,
        inconsistent_folders: 0,
    };
    assert_eq!(
        classify_prune(Ok(TreePrune {
            folders_removed: 3,
            inconsistent_folders: 1,
        })),
        FolderPruneResult {
            outcome: FolderPruneOutcome::Pruned,
            folders_removed: 3,
            inconsistent_folders: 1,
        }
    );
    assert_eq!(
        classify_prune(Ok(TreePrune::default())),
        zeroed(FolderPruneOutcome::Pruned)
    );
    assert_eq!(
        classify_prune(Err(QueueError::InvalidInput)),
        zeroed(FolderPruneOutcome::InvalidScope)
    );
    assert_eq!(
        classify_prune(Err(QueueError::UnsupportedSchema)),
        zeroed(FolderPruneOutcome::UnsupportedSchema)
    );
    // A busy or corrupt database must never look like a successful prune.
    assert_eq!(
        classify_prune(Err(QueueError::CorruptState)),
        zeroed(FolderPruneOutcome::Unavailable)
    );
}

#[test]
fn empty_nested_folder_created_by_the_ui_caller_is_pruned_through_the_bridge()
-> Result<(), Box<dyn std::error::Error>> {
    use tg_core::{FolderPruneOutcome, Space, classify_prune};
    let scratch = Scratch::create()?;
    let path = scratch.path().join("bridge-prune.db");
    let scope = Space {
        account: 1,
        room: 2,
    };
    let queue = Queue::open(&path)?;
    queue.create_folder(scope, 10, None, "Arsip")?;
    queue.create_folder(scope, 11, Some(10), "Kosong")?;
    drop(queue);

    // Same sequence the Android caller performs: open, prune, classify.
    let mut queue = Queue::open(&path)?;
    let result = classify_prune(queue.prune_empty_folders(scope));
    assert_eq!(result.outcome, FolderPruneOutcome::Pruned);
    assert_eq!(result.folders_removed, 1);
    assert_eq!(result.inconsistent_folders, 0);
    // Repeating the call is idempotent, so startup can call it unconditionally.
    let again = classify_prune(queue.prune_empty_folders(scope));
    assert_eq!(again.folders_removed, 0);
    assert_eq!(queue.list_children(scope, None, 0)?.len(), 1);
    Ok(())
}
