use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tg_core::{Queue, QueueError, Space, SyncKind, SyncOp, SyncSummary};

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
            let path = std::env::temp_dir().join(format!("tg-sync-{}-{index}", std::process::id()));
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

fn writer(n: u8) -> [u8; 32] {
    [n; 32]
}

fn op(id: u8, hlc: i64, object: i64, w: u8, kind: SyncKind) -> SyncOp {
    SyncOp {
        object,
        op_id: [id; 16],
        writer: writer(w),
        hlc,
        kind,
    }
}

fn put(title: &str, is_folder: bool) -> SyncKind {
    SyncKind::Put {
        title: title.to_string(),
        is_folder,
    }
}

fn rename(title: &str) -> SyncKind {
    SyncKind::Rename {
        title: title.to_string(),
    }
}

fn move_to(parent: Option<i64>) -> SyncKind {
    SyncKind::Move { parent }
}

fn titles(queue: &Queue, space: Space) -> Result<Vec<(i64, String, bool)>, QueueError> {
    Ok(queue
        .list_children(space, None, 0)?
        .into_iter()
        .map(|entry| (entry.object, entry.title, entry.is_folder))
        .collect())
}

#[test]
fn applying_the_same_batch_in_any_order_yields_the_same_projection()
-> Result<(), Box<dyn std::error::Error>> {
    // (hlc, object, writer, kind)
    type Batch = (i64, i64, u8, SyncKind);
    let batch: Vec<Batch> = vec![
        (10, 10, 1, put("Folder", true)),
        (11, 11, 1, put("Report", false)),
        (12, 20, 1, put("Tmp", false)),
        (14, 11, 2, rename("Report final")),
        (13, 11, 1, move_to(Some(10))),
        (15, 11, 1, move_to(None)),
        (16, 20, 2, SyncKind::Delete),
    ];
    let orders: [&[usize]; 4] = [
        &[0, 1, 2, 3, 4, 5, 6],
        &[6, 5, 4, 3, 2, 1, 0],
        &[2, 0, 6, 1, 5, 3, 4],
        &[3, 4, 5, 0, 2, 6, 1],
    ];
    let mut snapshots = Vec::new();
    for order in orders {
        let scratch = Scratch::create()?;
        let mut queue = Queue::open(&scratch.path().join("sync.db"))?;
        let ops: Vec<SyncOp> = order
            .iter()
            .map(|&i| {
                op(
                    i as u8,
                    batch[i].0,
                    batch[i].1,
                    batch[i].2,
                    batch[i].3.clone(),
                )
            })
            .collect();
        queue.apply_sync_ops(FIRST, &ops)?;
        snapshots.push(titles(&queue, FIRST)?);
        // A duplicate delivery changes nothing but the duplicate count.
        let again = queue.apply_sync_ops(FIRST, &ops)?;
        assert_eq!(again.applied, 0);
        assert_eq!(again.duplicates, ops.len());
        assert_eq!(again.projected, 0);
        assert_eq!(titles(&queue, FIRST)?, snapshots.last().cloned().unwrap());
    }
    assert_eq!(snapshots[0], snapshots[1]);
    assert_eq!(snapshots[0], snapshots[2]);
    assert_eq!(snapshots[0], snapshots[3]);
    // The folder and the renamed file sit at the root; the deleted object is gone.
    assert_eq!(
        snapshots[0],
        vec![
            (10, "Folder".to_string(), true),
            (11, "Report final".to_string(), false)
        ]
    );
    Ok(())
}

#[test]
fn equal_clocks_are_broken_deterministically_by_writer_not_by_arrival()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("sync.db"))?;
    let a = op(1, 7, 11, 1, put("From A", false));
    let b = op(2, 7, 11, 2, put("From B", false));
    queue.apply_sync_ops(FIRST, &[a.clone(), b.clone()])?;
    let forward = titles(&queue, FIRST)?;
    assert_eq!(forward, vec![(11, "From B".to_string(), false)]);

    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("sync.db"))?;
    queue.apply_sync_ops(FIRST, &[b.clone(), a.clone()])?;
    let reverse = titles(&queue, FIRST)?;
    assert_eq!(forward, reverse);
    // The loser is still recorded in the log, just not applied.
    let scratch_db = Scratch::create()?;
    let mut queue = Queue::open(&scratch_db.path().join("sync.db"))?;
    // Winner first, loser second: the loser is logged but superseded.
    let summary = queue.apply_sync_ops(FIRST, &[b, a])?;
    assert_eq!(summary.applied, 1);
    assert_eq!(summary.superseded, 1);
    assert_eq!(titles(&queue, FIRST)?, forward);
    Ok(())
}

#[test]
fn rename_and_move_are_independent_fields_and_do_not_resurrect_a_delete()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("sync.db"))?;
    queue.apply_sync_ops(
        FIRST,
        &[
            op(1, 30, 7, 1, rename("Renamed")),
            op(2, 40, 7, 1, move_to(None)),
            op(3, 50, 7, 1, SyncKind::Delete),
            // A stale rename arriving after the delete cannot bring the row back.
            op(4, 45, 7, 2, rename("Zombie")),
        ],
    )?;
    assert!(titles(&queue, FIRST)?.is_empty());
    assert!(queue.search_titles(FIRST, "zombie")?.is_empty());
    // A Put with a higher clock than the tombstone is the only resurrection.
    queue.apply_sync_ops(FIRST, &[op(5, 51, 7, 1, put("Restored", false))])?;
    assert_eq!(
        titles(&queue, FIRST)?,
        vec![(7, "Restored".to_string(), false)]
    );
    // The ignored rename did not overwrite the newer title from the resurrection.
    queue.apply_sync_ops(FIRST, &[op(6, 46, 7, 3, rename("Older"))])?;
    assert_eq!(
        titles(&queue, FIRST)?,
        vec![(7, "Restored".to_string(), false)]
    );
    Ok(())
}

#[test]
fn folders_and_children_project_into_the_existing_tree_and_search()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("sync.db"))?;
    let summary = queue.apply_sync_ops(
        FIRST,
        &[
            op(1, 10, 100, 1, put("Arsip", true)),
            op(2, 11, 101, 1, put("2025", true)),
            op(3, 12, 101, 1, move_to(Some(100))),
            op(4, 13, 200, 1, put("Faktur", false)),
            op(5, 14, 200, 1, move_to(Some(101))),
        ],
    )?;
    assert_eq!(summary.applied, 5);
    let root = titles(&queue, FIRST)?;
    assert_eq!(root, vec![(100, "Arsip".to_string(), true)]);
    let children = queue.list_children(FIRST, Some(100), 0)?;
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].object, 101);
    assert_eq!(queue.list_children(FIRST, Some(101), 0)?[0].title, "Faktur");
    assert_eq!(queue.search_titles(FIRST, "faktur")?.len(), 1);
    assert_eq!(queue.search_titles(FIRST, "arsip")?.len(), 1);
    // Synced folder rows work with the prune: removing the file prunes the nested folder.
    queue.apply_sync_ops(FIRST, &[op(6, 15, 200, 1, SyncKind::Delete)])?;
    assert!(queue.search_titles(FIRST, "faktur")?.is_empty());
    let pruned = queue.prune_empty_folders(FIRST)?;
    assert_eq!(pruned.folders_removed, 1);
    assert_eq!(titles(&queue, FIRST)?.len(), 1);
    Ok(())
}

#[test]
fn an_invalid_operation_rolls_back_the_whole_batch_and_scope_stays_isolated()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("sync.db"))?;
    let bad = op(2, 5, 9, 1, rename("   "));
    let result = queue.apply_sync_ops(FIRST, &[op(1, 5, 8, 1, put("Valid", false)), bad]);
    assert!(matches!(result, Err(QueueError::InvalidInput)));
    assert!(titles(&queue, FIRST)?.is_empty());
    assert_eq!(queue.sync_frontier(FIRST, &writer(1))?, 0);
    // The rejected op_id was not consumed: a valid retry with the same ID applies.
    let valid = queue.apply_sync_ops(FIRST, &[op(2, 5, 9, 1, rename("Valid too"))])?;
    assert_eq!(valid.applied, 1);

    // Self-parent and zero clocks are refused before any write.
    assert!(matches!(
        queue.apply_sync_ops(FIRST, &[op(3, 1, 9, 1, move_to(Some(9)))]),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.apply_sync_ops(FIRST, &[op(3, 0, 9, 1, SyncKind::Delete)]),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.apply_sync_ops(
            Space {
                account: 0,
                room: 2
            },
            &[]
        ),
        Err(QueueError::InvalidInput)
    ));
    // The same op_id and object in another account is a separate object.
    assert!(titles(&queue, OTHER)?.is_empty());
    queue.apply_sync_ops(OTHER, &[op(1, 5, 8, 1, put("Other space", false))])?;
    assert_eq!(titles(&queue, OTHER)?.len(), 1);
    // First space holds only a rename with no Put, so nothing is visible there.
    assert!(titles(&queue, FIRST)?.is_empty());
    Ok(())
}

#[test]
fn frontier_survives_reopen_and_a_stale_replay_changes_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("sync.db");
    let mut queue = Queue::open(&path)?;
    queue.apply_sync_ops(FIRST, &[op(1, 90, 5, 1, put("Awal", false))])?;
    assert_eq!(queue.sync_frontier(FIRST, &writer(1))?, 90);
    assert_eq!(queue.sync_frontier(FIRST, &writer(2))?, 0);
    drop(queue);

    // Reopen: the log, projection and per-writer frontier are all durable.
    let mut queue = Queue::open(&path)?;
    assert_eq!(queue.sync_frontier(FIRST, &writer(1))?, 90);
    assert_eq!(titles(&queue, FIRST)?, vec![(5, "Awal".to_string(), false)]);
    // An older op from the same writer is stored but cannot overwrite newer state.
    let stale = queue.apply_sync_ops(FIRST, &[op(2, 80, 5, 1, rename("Basi"))])?;
    assert_eq!(stale.applied, 0);
    assert_eq!(stale.superseded, 1);
    assert_eq!(stale.projected, 0);
    assert_eq!(titles(&queue, FIRST)?, vec![(5, "Awal".to_string(), false)]);
    // The frontier never moves backwards.
    assert_eq!(queue.sync_frontier(FIRST, &writer(1))?, 90);
    // A newer op from a second writer wins and advances only its own frontier.
    queue.apply_sync_ops(FIRST, &[op(3, 95, 5, 2, rename("Baru"))])?;
    assert_eq!(queue.sync_frontier(FIRST, &writer(1))?, 90);
    assert_eq!(queue.sync_frontier(FIRST, &writer(2))?, 95);
    assert_eq!(titles(&queue, FIRST)?, vec![(5, "Baru".to_string(), false)]);
    Ok(())
}

#[test]
fn the_log_is_append_only_and_schema_moves_to_v10() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("sync.db");
    let mut queue = Queue::open(&path)?;
    queue.apply_sync_ops(FIRST, &[op(1, 5, 5, 1, put("A", false))])?;
    drop(queue);
    let db = rusqlite::Connection::open(&path)?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    assert_eq!(version, 10);
    let updated = db.execute("UPDATE sync_ops SET kind = 2", []);
    assert!(updated.is_err(), "op rows must not be mutable");
    let deleted = db.execute("DELETE FROM sync_ops", []);
    assert!(deleted.is_err(), "op rows must not be deleted");
    // Marking applied back to 0 is also refused; only 0 -> 1 is possible.
    let reverted = db.execute("UPDATE sync_ops SET applied = 0", []);
    assert!(reverted.is_err());
    db.close()
        .map_err(|(_, error)| Box::<dyn std::error::Error>::from(error))?;
    Ok(())
}

#[test]
fn an_empty_batch_is_a_no_op() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("sync.db"))?;
    assert_eq!(queue.apply_sync_ops(FIRST, &[])?, SyncSummary::default());
    Ok(())
}

#[test]
fn bridge_operations_are_validated_by_length_and_kind_before_storage()
-> Result<(), Box<dyn std::error::Error>> {
    use tg_core::{SyncOperation, SyncOperationKind, parse_operation};
    let good = SyncOperation {
        object: 3,
        op_id: vec![1; 16],
        writer: vec![2; 32],
        hlc: 9,
        kind: SyncOperationKind::Put {
            title: "A".to_string(),
            is_folder: true,
        },
    };
    let parsed = parse_operation(good.clone())?;
    assert_eq!(parsed.object, 3);
    assert_eq!(parsed.op_id, [1; 16]);
    assert_eq!(parsed.writer, [2; 32]);
    assert_eq!(parsed.hlc, 9);
    assert_eq!(
        parsed.kind,
        SyncKind::Put {
            title: "A".to_string(),
            is_folder: true
        }
    );
    // Wrong lengths are refused, never truncated or padded.
    let mut short_id = good.clone();
    short_id.op_id = vec![1; 15];
    assert!(matches!(
        parse_operation(short_id),
        Err(QueueError::InvalidInput)
    ));
    let mut long_writer = good.clone();
    long_writer.writer = vec![2; 33];
    assert!(matches!(
        parse_operation(long_writer),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        parse_operation(SyncOperation {
            kind: SyncOperationKind::Rename {
                title: String::new()
            },
            ..good.clone()
        }),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        parse_operation(SyncOperation {
            kind: SyncOperationKind::Move {
                parent: Some(3)
            },
            ..good
        }),
        Err(QueueError::InvalidInput)
    ));
    Ok(())
}
