//! UniFFI surface for the offline sync log. Separate from `bridge.rs` so the
//! storage-status surface and any UI code are untouched by sync changes.
//!
//! The caller supplies opaque identifiers as bytes; they are validated here before
//! anything reaches SQLite. Panics and storage errors map onto one small enum and
//! never cross the boundary as text.

use crate::folders_bridge::classify_folder_error;
use crate::{
    FolderOpOutcome, Queue, QueueError, Space, SyncKind, SyncOp, SyncSummary, validate_sync_op,
};
use std::path::Path;

/// One operation as the Kotlin side builds it. `op_id` must be 16 bytes and
/// `writer` 32 bytes; anything else is rejected without touching the log.
#[derive(uniffi::Record, Clone, Debug, Eq, PartialEq)]
pub struct SyncOperation {
    pub object: i64,
    pub op_id: Vec<u8>,
    pub writer: Vec<u8>,
    pub hlc: i64,
    pub kind: SyncOperationKind,
}

#[derive(uniffi::Enum, Clone, Debug, Eq, PartialEq)]
pub enum SyncOperationKind {
    /// Create or overwrite as a file or folder with this title at the root.
    Put { title: String, is_folder: bool },
    /// Change the title only.
    Rename { title: String },
    /// Change the parent only; `None` means the root.
    Move { parent: Option<i64> },
    /// Tombstone the object.
    Delete,
}

#[derive(uniffi::Record, Debug, Eq, PartialEq)]
pub struct SyncApplyResult {
    pub outcome: FolderOpOutcome,
    pub applied: u32,
    pub superseded: u32,
    pub duplicates: u32,
    pub projected: u32,
}

/// Validate and convert one boundary operation. Pure: no I/O, no panic.
pub fn parse_operation(operation: SyncOperation) -> Result<SyncOp, QueueError> {
    let op_id: [u8; 16] = operation
        .op_id
        .try_into()
        .map_err(|_| QueueError::InvalidInput)?;
    let writer: [u8; 32] = operation
        .writer
        .try_into()
        .map_err(|_| QueueError::InvalidInput)?;
    let kind = match operation.kind {
        SyncOperationKind::Put { title, is_folder } => SyncKind::Put { title, is_folder },
        SyncOperationKind::Rename { title } => SyncKind::Rename { title },
        SyncOperationKind::Move { parent } => SyncKind::Move { parent },
        SyncOperationKind::Delete => SyncKind::Delete,
    };
    let parsed = SyncOp {
        object: operation.object,
        op_id,
        writer,
        hlc: operation.hlc,
        kind,
    };
    // Same rules the queue applies, so a bad boundary operation is refused before
    // it can reach a transaction and is never half-validated in two places.
    validate_sync_op(&parsed)?;
    Ok(parsed)
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn failed(outcome: FolderOpOutcome) -> SyncApplyResult {
    SyncApplyResult {
        outcome,
        applied: 0,
        superseded: 0,
        duplicates: 0,
        projected: 0,
    }
}

/// Apply a batch for one account/room in one transaction. Order does not matter and
/// a repeated `op_id` is skipped; one invalid operation rejects the whole batch.
#[uniffi::export]
pub async fn apply_sync_ops(
    database_path: String,
    account: i64,
    room: i64,
    operations: Vec<SyncOperation>,
) -> SyncApplyResult {
    let parsed: Result<Vec<SyncOp>, QueueError> =
        operations.into_iter().map(parse_operation).collect();
    let ops = match parsed {
        Ok(ops) => ops,
        Err(error) => return failed(classify_folder_error(error)),
    };
    let space = Space { account, room };
    let applied = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut queue = Queue::open(Path::new(&database_path))?;
        queue.apply_sync_ops(space, &ops)
    }));
    match applied {
        Ok(Ok(SyncSummary {
            applied,
            superseded,
            duplicates,
            projected,
        })) => SyncApplyResult {
            outcome: FolderOpOutcome::Done,
            applied: count(applied),
            superseded: count(superseded),
            duplicates: count(duplicates),
            projected: count(projected),
        },
        Ok(Err(error)) => failed(classify_folder_error(error)),
        Err(_) => failed(FolderOpOutcome::Unavailable),
    }
}

/// Highest accepted hybrid clock for one writer in this space, or zero. Lets the
/// caller pick a clock that cannot lose to what is already stored.
#[uniffi::export]
pub async fn sync_frontier(database_path: String, account: i64, room: i64, writer: Vec<u8>) -> i64 {
    let bytes: [u8; 32] = match writer.try_into() {
        Ok(bytes) => bytes,
        Err(_) => return 0,
    };
    let space = Space { account, room };
    std::panic::catch_unwind(|| {
        Queue::open(Path::new(&database_path))
            .and_then(|queue| queue.sync_frontier(space, &bytes))
            .unwrap_or(0)
    })
    .unwrap_or(0)
}
