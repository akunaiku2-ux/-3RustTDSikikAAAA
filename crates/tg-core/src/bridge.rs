use crate::{Queue, QueueCounts};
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

/// Redacted queue counts for the transfer screen. `stats_available` is false when the
/// database could not be read; no identifier, title, path or clock is exposed.
#[derive(uniffi::Record)]
pub struct OfflineCounts {
    pub ready: u32,
    pub running: u32,
    pub done: u32,
    pub needs_review: u32,
    pub source_blocked: u32,
    pub done_bytes: u64,
    pub stats_available: bool,
}

/// Called on Android's I/O dispatcher. No network, source files, or account details.
#[uniffi::export]
pub async fn prepare_local_storage(database_path: String) -> LocalStorageStatus {
    match std::panic::catch_unwind(|| {
        Queue::open(Path::new(&database_path)).and_then(|q| q.overview())
    }) {
        Ok(Ok(overview)) => storage_status(overview),
        Ok(Err(crate::QueueError::UnsupportedSchema)) => LocalStorageStatus::UnsupportedSchema,
        _ => LocalStorageStatus::Unavailable,
    }
}

/// Opens the private database and returns counts only. Panics are contained here so a
/// malformed file cannot unwind across the FFI boundary.
#[uniffi::export]
pub async fn read_offline_counts(database_path: String) -> OfflineCounts {
    match std::panic::catch_unwind(|| {
        Queue::open(Path::new(&database_path)).and_then(|queue| queue.counts())
    }) {
        Ok(Ok(counts)) => offline_counts(counts),
        _ => unavailable_counts(),
    }
}

fn storage_status(overview: crate::QueueOverview) -> LocalStorageStatus {
    use crate::QueueOverview::*;
    match overview {
        Empty => LocalStorageStatus::ReadyEmpty,
        Queued => LocalStorageStatus::ReadyQueued,
        PreviouslyRunning => LocalStorageStatus::ReadyPreviouslyRunning,
        SourceBlocked => LocalStorageStatus::ReadySourceBlocked,
        NeedsReview => LocalStorageStatus::ReadyNeedsReview,
        Completed => LocalStorageStatus::ReadyCompleted,
    }
}

fn offline_counts(counts: QueueCounts) -> OfflineCounts {
    OfflineCounts {
        ready: counts.ready,
        running: counts.running,
        done: counts.done,
        needs_review: counts.needs_review,
        source_blocked: counts.source_blocked,
        done_bytes: counts.done_bytes,
        stats_available: true,
    }
}

fn unavailable_counts() -> OfflineCounts {
    OfflineCounts {
        ready: 0,
        running: 0,
        done: 0,
        needs_review: 0,
        source_blocked: 0,
        done_bytes: 0,
        stats_available: false,
    }
}
