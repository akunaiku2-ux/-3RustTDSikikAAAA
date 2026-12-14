use crate::{Queue, QueueCounts, QueueError, QueueOverview};
use std::path::Path;

#[derive(uniffi::Record)]
pub struct LocalQueueCounts {
    pub queued: i64,
    pub previously_running: i64,
    pub completed: i64,
    pub needs_review: i64,
    pub source_blocked: i64,
}

impl From<QueueCounts> for LocalQueueCounts {
    fn from(counts: QueueCounts) -> Self {
        Self {
            queued: counts.queued,
            previously_running: counts.previously_running,
            completed: counts.completed,
            needs_review: counts.needs_review,
            source_blocked: counts.source_blocked,
        }
    }
}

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

/// Aggregate the local queue for display. Returns no IDs or content and never dispatches work.
/// Opening storage may apply the existing compatible schema migration, as in prepare_local_storage.
#[uniffi::export]
pub async fn local_queue_counts(database_path: String) -> Option<LocalQueueCounts> {
    std::panic::catch_unwind(|| {
        Queue::open(Path::new(&database_path))
            .and_then(|queue| queue.counts())
            .map(LocalQueueCounts::from)
    })
    .ok()?
    .ok()
}
