use crate::Queue;
use std::path::Path;

#[derive(uniffi::Enum)]
pub enum LocalStorageStatus {
    Ready,
    Unavailable,
}

/// Called by Android on its I/O dispatcher. No network or user files are opened.
#[uniffi::export]
pub async fn prepare_local_storage(database_path: String) -> LocalStorageStatus {
    match std::panic::catch_unwind(|| Queue::open(Path::new(&database_path))) {
        Ok(Ok(_)) => LocalStorageStatus::Ready,
        _ => LocalStorageStatus::Unavailable,
    }
}
