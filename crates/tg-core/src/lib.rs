//! Offline transfer primitives. No Telegram connections or credentials.
#![forbid(unsafe_code)]

pub mod bridge;
mod byte_range;
mod manifest;
mod queue;
mod transfer;

pub use bridge::{FolderPruneOutcome, FolderPruneResult, LocalStorageStatus, classify_prune};
pub use byte_range::{ByteRangeError, ByteSelection, PartSlice};
pub use manifest::{
    DEFAULT_PART_BYTES, DownloadError, Manifest, Part, publish_verified,
    publish_verified_cancellable,
};
pub use queue::{
    FolderDelete, FolderEntry, Job, JobState, Lease, Queue, QueueError, QueueOverview,
    RecoveryStep, SavedByteRange, SavedDownload, SavedDownloadError, SearchHit, SnapshotAudit,
    SnapshotIdle, SnapshotPolicy, SnapshotReferencePage, SnapshotTick, Space, TreePrune,
    UploadStep,
};
pub use transfer::{PartStore, StoreError, StoreProof, TransferError, UploadPlan, UploadTarget};

uniffi::setup_scaffolding!();
