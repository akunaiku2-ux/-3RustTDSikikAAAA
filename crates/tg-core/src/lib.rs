//! Offline transfer primitives. No Telegram connections or credentials.
#![forbid(unsafe_code)]

pub mod bridge;
mod byte_range;
pub mod folders_bridge;
mod manifest;
mod queue;
pub mod sync_bridge;
mod transfer;

pub use bridge::{FolderPruneOutcome, FolderPruneResult, LocalStorageStatus, classify_prune};
pub use byte_range::{ByteRangeError, ByteSelection, PartSlice};
pub use folders_bridge::{
    FolderChildren, FolderDeleteResult, FolderNode, FolderOpOutcome, FolderPath, TitleMatches,
    classify_folder_error,
};
pub use manifest::{
    DEFAULT_PART_BYTES, DownloadError, Manifest, Part, publish_verified,
    publish_verified_cancellable,
};
pub use queue::{
    FolderDelete, FolderEntry, Job, JobState, Lease, Queue, QueueError, QueueOverview,
    RecoveryStep, SavedByteRange, SavedDownload, SavedDownloadError, SearchHit, SnapshotAudit,
    SnapshotIdle, SnapshotPolicy, SnapshotReferencePage, SnapshotTick, Space, SyncKind, SyncOp,
    SyncSummary, TreePrune, UploadStep, validate_op as validate_sync_op,
};
pub use sync_bridge::{SyncApplyResult, SyncOperation, SyncOperationKind, parse_operation};
pub use transfer::{PartStore, StoreError, StoreProof, TransferError, UploadPlan, UploadTarget};

uniffi::setup_scaffolding!();
