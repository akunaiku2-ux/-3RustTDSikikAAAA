//! UniFFI surface for the folder tree. Kept in its own module so the FFI entry
//! points do not depend on the storage-status bridge or on any UI code.
//!
//! Every call opens the private SQLite file itself, never touches the network, and
//! maps panics and storage errors onto one small enum: the Android caller never
//! sees a path, a SQLite error, or an unwinding panic.

use crate::{FolderDelete, FolderEntry, Queue, QueueError, SearchHit, Space};
use std::path::Path;

/// Shared outcome for single-row folder mutations.
#[derive(uniffi::Enum, Clone, Copy, Debug, Eq, PartialEq)]
pub enum FolderOpOutcome {
    /// The change committed.
    Done,
    /// Bad identifiers, an empty title, a missing row, a foreign parent, or a cycle.
    Rejected,
    /// The database belongs to a schema this build does not understand.
    UnsupportedSchema,
    /// A damaged parent chain; nothing was changed.
    CorruptState,
    /// The database could not be opened or written.
    Unavailable,
}

/// One folder row as it crosses the boundary. No path, no account.
#[derive(uniffi::Record, Debug, Eq, PartialEq)]
pub struct FolderNode {
    pub object: i64,
    pub title: String,
}

/// One page of direct children (folders and files) under a parent, or the root.
#[derive(uniffi::Record, Debug, Eq, PartialEq)]
pub struct FolderChildren {
    pub outcome: FolderOpOutcome,
    pub entries: Vec<FolderNode>,
    pub is_folder: Vec<bool>,
}

/// One page of literal title matches for a search field. At most 50 hits.
#[derive(uniffi::Record, Debug, Eq, PartialEq)]
pub struct TitleMatches {
    pub outcome: FolderOpOutcome,
    pub hits: Vec<FolderNode>,
}

/// Root-first chain used for a breadcrumb. Empty unless the outcome is `Done`.
#[derive(uniffi::Record, Debug, Eq, PartialEq)]
pub struct FolderPath {
    pub outcome: FolderOpOutcome,
    pub folders: Vec<FolderNode>,
}

#[derive(uniffi::Record, Debug, Eq, PartialEq)]
pub struct FolderDeleteResult {
    pub outcome: FolderOpOutcome,
    /// Direct children re-parented onto the deleted folder's parent.
    pub children_moved: u32,
}

/// Map one core error onto the boundary enum. Pure and total.
pub fn classify_folder_error(error: QueueError) -> FolderOpOutcome {
    match error {
        QueueError::InvalidInput => FolderOpOutcome::Rejected,
        QueueError::UnsupportedSchema => FolderOpOutcome::UnsupportedSchema,
        QueueError::CorruptState => FolderOpOutcome::CorruptState,
        QueueError::ClockRegressed | QueueError::StaleLease => FolderOpOutcome::CorruptState,
        QueueError::Storage(_) => FolderOpOutcome::Unavailable,
    }
}

fn with_queue<T>(
    database_path: &str,
    run: impl FnOnce(&mut Queue) -> Result<T, QueueError>,
) -> Result<T, FolderOpOutcome> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut queue = Queue::open(Path::new(database_path)).map_err(classify_folder_error)?;
        run(&mut queue).map_err(classify_folder_error)
    }))
    .unwrap_or_else(|_| Err(FolderOpOutcome::Unavailable))
}

fn nodes(entries: Vec<FolderEntry>) -> (Vec<FolderNode>, Vec<bool>) {
    let mut folders = Vec::with_capacity(entries.len());
    let mut flags = Vec::with_capacity(entries.len());
    for entry in entries {
        folders.push(FolderNode {
            object: entry.object,
            title: entry.title,
        });
        flags.push(entry.is_folder);
    }
    (folders, flags)
}

fn scope(account: i64, room: i64) -> Space {
    Space { account, room }
}

fn hits(entries: Vec<SearchHit>) -> Vec<FolderNode> {
    entries
        .into_iter()
        .map(|hit| FolderNode {
            object: hit.object,
            title: hit.title,
        })
        .collect()
}

/// One page (at most 50) of direct children. `parent` is `None` for the root; pass
/// the last returned object as `after` for the next page.
#[uniffi::export]
pub async fn folder_children(
    database_path: String,
    account: i64,
    room: i64,
    parent: Option<i64>,
    after: i64,
) -> FolderChildren {
    match with_queue(&database_path, |queue| {
        queue.list_children(scope(account, room), parent, after)
    }) {
        Ok(entries) => {
            let (entries, is_folder) = nodes(entries);
            FolderChildren {
                outcome: FolderOpOutcome::Done,
                entries,
                is_folder,
            }
        }
        Err(outcome) => FolderChildren {
            outcome,
            entries: Vec::new(),
            is_folder: Vec::new(),
        },
    }
}

/// Delete a folder row; its direct children move up to its parent. Files are never
/// deleted. Run `prune_empty_folders` afterwards to drop newly empty nested folders.
#[uniffi::export]
pub async fn delete_folder(
    database_path: String,
    account: i64,
    room: i64,
    folder: i64,
) -> FolderDeleteResult {
    match with_queue(&database_path, |queue| {
        queue.delete_folder(scope(account, room), folder)
    }) {
        Ok(FolderDelete { children_moved }) => FolderDeleteResult {
            outcome: FolderOpOutcome::Done,
            children_moved: u32::try_from(children_moved).unwrap_or(u32::MAX),
        },
        Err(outcome) => FolderDeleteResult {
            outcome,
            children_moved: 0,
        },
    }
}

/// Re-parent a folder under another folder, or to the root with `None`. Cycles and
/// foreign parents are rejected without changing anything.
#[uniffi::export]
pub async fn move_folder(
    database_path: String,
    account: i64,
    room: i64,
    folder: i64,
    new_parent: Option<i64>,
) -> FolderOpOutcome {
    match with_queue(&database_path, |queue| {
        queue.move_folder(scope(account, room), folder, new_parent)
    }) {
        Ok(()) => FolderOpOutcome::Done,
        Err(outcome) => outcome,
    }
}

/// Rename any indexed entry, file or folder. The title index follows automatically.
#[uniffi::export]
pub async fn rename_entry(
    database_path: String,
    account: i64,
    room: i64,
    object: i64,
    title: String,
) -> FolderOpOutcome {
    match with_queue(&database_path, |queue| {
        queue.rename_entry(scope(account, room), object, &title)
    }) {
        Ok(()) => FolderOpOutcome::Done,
        Err(outcome) => outcome,
    }
}

/// Root-first folder chain for a breadcrumb. A partial or looped chain is refused.
#[uniffi::export]
pub async fn folder_path(
    database_path: String,
    account: i64,
    room: i64,
    folder: i64,
) -> FolderPath {
    match with_queue(&database_path, |queue| {
        queue.folder_path(scope(account, room), folder)
    }) {
        Ok(path) => {
            let (folders, _) = nodes(path);
            FolderPath {
                outcome: FolderOpOutcome::Done,
                folders,
            }
        }
        Err(outcome) => FolderPath {
            outcome,
            folders: Vec::new(),
        },
    }
}

/// Create a folder under an existing folder, or at the root with `None`. The object
/// ID is supplied by the caller (a remote object ID once sync exists); an existing
/// row with the same ID is left unchanged and refused.
#[uniffi::export]
pub async fn create_folder(
    database_path: String,
    account: i64,
    room: i64,
    object: i64,
    parent: Option<i64>,
    title: String,
) -> FolderOpOutcome {
    match with_queue(&database_path, |queue| {
        queue.create_folder(scope(account, room), object, parent, &title)
    }) {
        Ok(()) => FolderOpOutcome::Done,
        Err(outcome) => outcome,
    }
}

/// One page (at most 50) of literal title matches within a space. Pass zero for the
/// first page, then the last returned object ID; pages are not a snapshot.
#[uniffi::export]
pub async fn search_titles(
    database_path: String,
    account: i64,
    room: i64,
    query: String,
    after: i64,
) -> TitleMatches {
    match with_queue(&database_path, |queue| {
        queue.search_titles_page(scope(account, room), &query, after)
    }) {
        Ok(found) => TitleMatches {
            outcome: FolderOpOutcome::Done,
            hits: hits(found),
        },
        Err(outcome) => TitleMatches {
            outcome,
            hits: Vec::new(),
        },
    }
}
