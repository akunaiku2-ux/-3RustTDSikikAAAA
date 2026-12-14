use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tg_core::{FolderDelete, FolderEntry, Queue, QueueError, Space};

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
            let path =
                std::env::temp_dir().join(format!("tg-folders-{}-{index}", std::process::id()));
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

fn titles(entries: &[FolderEntry]) -> Vec<(i64, &str)> {
    entries
        .iter()
        .map(|entry| (entry.object, entry.title.as_str()))
        .collect()
}

#[test]
fn deleting_a_folder_moves_children_up_and_never_removes_files()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("folders.db"))?;
    queue.create_folder(FIRST, 1, None, "Arsip")?;
    queue.create_folder(FIRST, 2, Some(1), "2025")?;
    queue.create_folder(FIRST, 3, Some(2), "Kuartal")?;
    queue.index_title(FIRST, 10, "Faktur")?;
    queue.move_file(FIRST, 10, Some(2))?;
    queue.index_title(FIRST, 11, "Catatan")?;
    queue.move_file(FIRST, 11, Some(3))?;
    queue.index_title(FIRST, 12, "Di akar")?;
    queue.create_folder(OTHER, 1, None, "Arsip")?;

    // Deleting 2 moves its direct children (file 10 and folder 3) to folder 1.
    let deleted = queue.delete_folder(FIRST, 2)?;
    assert_eq!(deleted.children_moved, 2);
    assert_eq!(
        titles(&queue.list_children(FIRST, Some(1), 0)?),
        [(3, "Kuartal"), (10, "Faktur")]
    );
    // The file inside the surviving sub-folder is untouched and not re-parented.
    assert_eq!(
        titles(&queue.list_children(FIRST, Some(3), 0)?),
        [(11, "Catatan")]
    );
    assert_eq!(
        titles(&queue.list_children(FIRST, None, 0)?),
        [(1, "Arsip"), (12, "Di akar")]
    );
    // Other accounts keep their own folder with the same object ID.
    assert!(queue.list_children(OTHER, Some(1), 0)?.is_empty());
    // The deleted folder title left the search index; files stay searchable.
    assert!(queue.search_titles(FIRST, "2025")?.is_empty());
    assert_eq!(queue.search_titles(FIRST, "faktur")?.len(), 1);
    assert_eq!(queue.search_titles(FIRST, "catatan")?.len(), 1);
    assert_eq!(queue.search_titles(FIRST, "arsip")?.len(), 1);
    Ok(())
}

#[test]
fn deleting_a_root_folder_moves_its_children_to_the_root_and_refuses_bad_scopes()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("folders.db"))?;
    queue.create_folder(FIRST, 1, None, "Induk")?;
    queue.create_folder(FIRST, 2, Some(1), "Anak")?;
    queue.index_title(FIRST, 9, "Berkas")?;
    queue.move_file(FIRST, 9, Some(1))?;

    // A file object is not a folder and must be refused without changing anything.
    assert!(matches!(
        queue.delete_folder(FIRST, 9),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.delete_folder(OTHER, 1),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.delete_folder(FIRST, 0),
        Err(QueueError::InvalidInput)
    ));

    let deleted = queue.delete_folder(FIRST, 1)?;
    assert_eq!(deleted.children_moved, 2);
    assert_eq!(
        titles(&queue.list_children(FIRST, None, 0)?),
        [(2, "Anak"), (9, "Berkas")]
    );
    assert_eq!(queue.list_children(FIRST, Some(1), 0)?.len(), 0);
    assert_eq!(deleted, FolderDelete { children_moved: 2 });
    // Repeating the delete is refused: the row is gone.
    assert!(matches!(
        queue.delete_folder(FIRST, 1),
        Err(QueueError::InvalidInput)
    ));
    Ok(())
}

#[test]
fn moving_a_folder_rejects_cycles_and_foreign_parents() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let mut queue = Queue::open(&scratch.path().join("folders.db"))?;
    queue.create_folder(FIRST, 1, None, "Akar")?;
    queue.create_folder(FIRST, 2, Some(1), "Anak")?;
    queue.create_folder(FIRST, 3, Some(2), "Cucu")?;
    queue.create_folder(FIRST, 4, None, "Lain")?;
    queue.create_folder(OTHER, 5, None, "Asing")?;
    queue.index_title(FIRST, 9, "Berkas")?;
    queue.move_file(FIRST, 9, Some(3))?;

    // Self-move, descendant moves, and moves under a file are all refused.
    assert!(matches!(
        queue.move_folder(FIRST, 1, Some(1)),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.move_folder(FIRST, 1, Some(2)),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.move_folder(FIRST, 1, Some(3)),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.move_folder(FIRST, 2, Some(9)),
        Err(QueueError::InvalidInput)
    ));
    // A parent in another account/room, or a folder that is not in this scope, is refused.
    assert!(matches!(
        queue.move_folder(FIRST, 2, Some(5)),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.move_folder(FIRST, 5, None),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.move_folder(FIRST, 9, None),
        Err(QueueError::InvalidInput)
    ));
    // Nothing above changed the tree.
    assert_eq!(
        titles(&queue.list_children(FIRST, Some(1), 0)?),
        [(2, "Anak")]
    );
    assert_eq!(
        titles(&queue.list_children(FIRST, Some(2), 0)?),
        [(3, "Cucu")]
    );

    // Moving 3 to the root keeps its child file and lands under no parent.
    queue.move_folder(FIRST, 3, None)?;
    assert_eq!(
        titles(&queue.list_children(FIRST, None, 0)?),
        [(1, "Akar"), (3, "Cucu"), (4, "Lain")]
    );
    assert_eq!(
        titles(&queue.list_children(FIRST, Some(3), 0)?),
        [(9, "Berkas")]
    );

    // Moving 4 under 1 and then back works; moving to the same parent is a no-op.
    queue.move_folder(FIRST, 4, Some(1))?;
    queue.move_folder(FIRST, 4, Some(1))?;
    assert_eq!(
        titles(&queue.list_children(FIRST, Some(1), 0)?),
        [(2, "Anak"), (4, "Lain")]
    );
    queue.move_folder(FIRST, 4, None)?;
    assert_eq!(titles(&queue.list_children(FIRST, None, 0)?).len(), 3);

    // Reopening keeps the moved structure.
    drop(queue);
    let mut queue = Queue::open(&scratch.path().join("folders.db"))?;
    assert_eq!(
        titles(&queue.list_children(FIRST, Some(3), 0)?),
        [(9, "Berkas")]
    );
    assert!(matches!(
        queue.move_folder(FIRST, 3, Some(3)),
        Err(QueueError::InvalidInput)
    ));
    Ok(())
}

#[test]
fn renaming_an_entry_keeps_search_and_scope_isolated() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let queue = Queue::open(&scratch.path().join("folders.db"))?;
    queue.create_folder(FIRST, 1, None, "Lama")?;
    queue.index_title(FIRST, 9, "Draf")?;
    queue.index_title(OTHER, 9, "Draf")?;

    queue.rename_entry(FIRST, 9, "Final")?;
    queue.rename_entry(FIRST, 1, "Baru")?;
    assert!(queue.search_titles(FIRST, "draf")?.is_empty());
    assert_eq!(queue.search_titles(FIRST, "final")?.len(), 1);
    assert_eq!(queue.search_titles(FIRST, "baru")?.len(), 1);
    assert!(queue.search_titles(FIRST, "lama")?.is_empty());
    // The same object ID in another account keeps its own title and search hit.
    assert_eq!(queue.search_titles(OTHER, "draf")?.len(), 1);

    assert!(matches!(
        queue.rename_entry(FIRST, 9, "  "),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.rename_entry(FIRST, 9, "a\nb"),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.rename_entry(FIRST, 77, "Tidak ada"),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.rename_entry(FIRST, 9, &"x".repeat(256)),
        Err(QueueError::InvalidInput)
    ));
    Ok(())
}

#[test]
fn folder_path_is_root_first_and_refuses_dangling_parents() -> Result<(), Box<dyn std::error::Error>>
{
    let scratch = Scratch::create()?;
    let path = scratch.path().join("folders.db");
    let mut queue = Queue::open(&path)?;
    queue.create_folder(FIRST, 1, None, "Akar")?;
    queue.create_folder(FIRST, 2, Some(1), "Tahun")?;
    queue.create_folder(FIRST, 3, Some(2), "Bulan")?;
    queue.index_title(FIRST, 9, "Berkas")?;

    assert_eq!(
        titles(&queue.folder_path(FIRST, 3)?),
        [(1, "Akar"), (2, "Tahun"), (3, "Bulan")]
    );
    assert_eq!(titles(&queue.folder_path(FIRST, 1)?), [(1, "Akar")]);
    assert!(matches!(
        queue.folder_path(FIRST, 9),
        Err(QueueError::InvalidInput)
    ));
    assert!(matches!(
        queue.folder_path(OTHER, 1),
        Err(QueueError::InvalidInput)
    ));

    // After moving 3 to the root its path is just itself.
    queue.move_folder(FIRST, 3, None)?;
    assert_eq!(titles(&queue.folder_path(FIRST, 3)?), [(3, "Bulan")]);
    drop(queue);

    // A parent pointing at a folder in another scope cannot produce a partial path.
    let db = rusqlite::Connection::open(&path)?;
    db.execute(
        "INSERT INTO entries (account, space, object, title, parent, is_folder)
         VALUES (1, 2, 4, 'Lintas', 99, 1)",
        [],
    )?;
    db.close()
        .map_err(|(_, error)| Box::<dyn std::error::Error>::from(error))?;
    let queue = Queue::open(&path)?;
    assert!(matches!(
        queue.folder_path(FIRST, 4),
        Err(QueueError::InvalidInput)
    ));
    Ok(())
}

#[test]
fn deleting_a_folder_with_a_dangling_parent_changes_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::create()?;
    let path = scratch.path().join("folders.db");
    let queue = Queue::open(&path)?;
    queue.create_folder(FIRST, 1, None, "Akar")?;
    queue.index_title(FIRST, 9, "Berkas")?;
    queue.move_file(FIRST, 9, Some(1))?;
    drop(queue);

    let db = rusqlite::Connection::open(&path)?;
    db.execute(
        "INSERT INTO entries (account, space, object, title, parent, is_folder)
         VALUES (1, 2, 4, 'Yatim', 99, 1)",
        [],
    )?;
    db.close()
        .map_err(|(_, error)| Box::<dyn std::error::Error>::from(error))?;

    let mut queue = Queue::open(&path)?;
    assert!(matches!(
        queue.delete_folder(FIRST, 4),
        Err(QueueError::CorruptState)
    ));
    // The refusal is a no-op: the row and the indexed file are both still there.
    assert_eq!(titles(&queue.list_children(FIRST, None, 0)?), [(1, "Akar")]);
    assert_eq!(queue.search_titles(FIRST, "berkas")?.len(), 1);
    Ok(())
}

#[test]
fn folder_bridge_errors_map_without_ever_reporting_done() {
    use tg_core::{FolderOpOutcome, classify_folder_error};
    assert_eq!(
        classify_folder_error(QueueError::InvalidInput),
        FolderOpOutcome::Rejected
    );
    assert_eq!(
        classify_folder_error(QueueError::UnsupportedSchema),
        FolderOpOutcome::UnsupportedSchema
    );
    assert_eq!(
        classify_folder_error(QueueError::CorruptState),
        FolderOpOutcome::CorruptState
    );
    // Queue-level clock and lease errors cannot mark a folder change as applied.
    assert_eq!(
        classify_folder_error(QueueError::ClockRegressed),
        FolderOpOutcome::CorruptState
    );
    assert_eq!(
        classify_folder_error(QueueError::StaleLease),
        FolderOpOutcome::CorruptState
    );
}

#[test]
fn bridge_side_create_and_search_keep_pages_scoped_and_literal()
-> Result<(), Box<dyn std::error::Error>> {
    use tg_core::SearchHit;
    let scratch = Scratch::create()?;
    let path = scratch.path().join("folders.db");
    let queue = Queue::open(&path)?;
    queue.create_folder(FIRST, 1, None, "Laporan")?;
    for id in 10..=20 {
        queue.index_title(FIRST, id, "Laporan bulanan")?;
    }
    queue.index_title(OTHER, 10, "Laporan rahasia")?;
    // Same name in the same scope: the existing row is kept, not duplicated.
    assert!(matches!(
        queue.create_folder(FIRST, 1, None, "Laporan baru"),
        Err(QueueError::InvalidInput)
    ));
    let first = queue.search_titles_page(FIRST, "laporan", 0)?;
    assert_eq!(first.len(), 12);
    assert_eq!(first[0].object, 1);
    assert_eq!(first[1].object, 10);
    let second = queue.search_titles_page(FIRST, "laporan", 17)?;
    assert_eq!(
        second
            .iter()
            .map(|hit| hit.object)
            .collect::<Vec<i64>>(),
        [18, 19, 20]
    );
    // The query is literal, not FTS syntax: an OR cannot widen the result set.
    assert!(
        queue
            .search_titles_page(FIRST, "laporan OR rahasia", 0)?
            .is_empty()
    );
    assert_eq!(queue.search_titles_page(OTHER, "rahasia", 0)?.len(), 1);
    let hit: SearchHit = queue.search_titles(FIRST, "bulanan")?.remove(0);
    assert_eq!(hit.object, 10);
    Ok(())
}
