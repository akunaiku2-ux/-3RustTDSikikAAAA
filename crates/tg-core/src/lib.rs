//! Offline transfer primitives. No Telegram connections or credentials.
#![forbid(unsafe_code)]

mod manifest;
mod queue;

pub use manifest::{DEFAULT_PART_BYTES, DownloadError, Manifest, Part, publish_verified};
pub use queue::{Job, JobState, Lease, Queue, QueueError, SearchHit, Space};
