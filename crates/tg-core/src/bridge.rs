use crate::{Queue, QueueError, QueueOverview, Space, TreePrune};
use std::path::Path;

#[derive(uniffi::Enum)]
pub enum LocalStorageStatus {
    ReadyEmpty,
    ReadyQueued,
    ReadyPreviouslyRunning,
    ReadySourceBlocked,
    ReadyNeedsReview,
    ReadyCompleted,
    Unavailable,
    UnsupportedSchema,
}

/// Outcome of one folder-tree prune. A failed prune changes nothing.
#[derive(uniffi::Enum, Debug, Eq, PartialEq)]
pub enum FolderPruneOutcome {
    /// The transaction committed; the counters describe that commit.
    Pruned,
    /// The account or room identifier is not usable as a scope.
    InvalidScope,
    /// The database belongs to a schema this build does not understand.
    UnsupportedSchema,
    /// The database could not be opened or written.
    Unavailable,
}

#[derive(uniffi::Record, Debug, Eq, PartialEq)]
pub struct FolderPruneResult {
    pub outcome: FolderPruneOutcome,
    /// Nested folders removed because they held no entries.
    pub folders_removed: u32,
    /// Folders kept because their parent chain was not reachable from the root.
    pub inconsistent_folders: u32,
}

/// Called on Android's I/O dispatcher. No network, source files, or account details.
#[uniffi::export]
pub async fn prepare_local_storage(database_path: String) -> LocalStorageStatus {
    match std::panic::catch_unwind(|| Queue::open(Path::new(&database_path))?.overview()) {
        Ok(Ok(QueueOverview::Empty)) => LocalStorageStatus::ReadyEmpty,
        Ok(Ok(QueueOverview::Queued)) => LocalStorageStatus::ReadyQueued,
        Ok(Ok(QueueOverview::PreviouslyRunning)) => LocalStorageStatus::ReadyPreviouslyRunning,
        Ok(Ok(QueueOverview::SourceBlocked)) => LocalStorageStatus::ReadySourceBlocked,
        Ok(Ok(QueueOverview::NeedsReview)) => LocalStorageStatus::ReadyNeedsReview,
        Ok(Ok(QueueOverview::Completed)) => LocalStorageStatus::ReadyCompleted,
        Ok(Err(QueueError::UnsupportedSchema)) => LocalStorageStatus::UnsupportedSchema,
        _ => LocalStorageStatus::Unavailable,
    }
}

/// Map one prune attempt onto the bridge result. Pure: no I/O, no panic, and the
/// counters are zero unless the transaction committed.
pub fn classify_prune(outcome: Result<TreePrune, QueueError>) -> FolderPruneResult {
    fn zeroed(outcome: FolderPruneOutcome) -> FolderPruneResult {
        FolderPruneResult {
            outcome,
            folders_removed: 0,
            inconsistent_folders: 0,
        }
    }
    fn clamp(count: usize) -> u32 {
        u32::try_from(count).unwrap_or(u32::MAX)
    }
    match outcome {
        Ok(pruned) => FolderPruneResult {
            outcome: FolderPruneOutcome::Pruned,
            folders_removed: clamp(pruned.folders_removed),
            inconsistent_folders: clamp(pruned.inconsistent_folders),
        },
        Err(QueueError::InvalidInput) => zeroed(FolderPruneOutcome::InvalidScope),
        Err(QueueError::UnsupportedSchema) => zeroed(FolderPruneOutcome::UnsupportedSchema),
        Err(_) => zeroed(FolderPruneOutcome::Unavailable),
    }
}

/// Remove empty nested folders in one account/room. Files are never deleted, moved
/// or re-parented, so this is safe to call on every folder deletion and at startup.
#[uniffi::export]
pub async fn prune_empty_folders(
    database_path: String,
    account: i64,
    room: i64,
) -> FolderPruneResult {
    let scope = Space { account, room };
    let pruned = std::panic::catch_unwind(|| -> Result<_, QueueError> {
        let mut queue = Queue::open(Path::new(&database_path))?;
        queue.prune_empty_folders(scope)
    });
    match pruned {
        Ok(outcome) => classify_prune(outcome),
        Err(_) => classify_prune(Err(QueueError::CorruptState)),
    }
}
