use crate::{Queue, QueueError, QueueOverview};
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
