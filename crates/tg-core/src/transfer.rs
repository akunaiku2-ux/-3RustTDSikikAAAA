mod encoding;

use crate::manifest::{BUFFER_BYTES, MAX_PARTS};
use crate::{DEFAULT_PART_BYTES, Manifest, Part, QueueError, Space};
use sha2::{Digest, Sha256};
use std::io::{self, Read};
use std::num::NonZeroU64;

#[derive(Debug)]
pub struct UploadPlan {
    manifest: Manifest,
    fingerprint: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct UploadTarget {
    pub space: Space,
    pub object: i64,
    pub job_id: i64,
}

#[derive(Debug)]
pub enum StoreError {
    /// The store positively refused this operation, without side effects.
    FloodWait(NonZeroU64),
    /// Acceptance is not known. The worker must not retry automatically.
    Uncertain,
}

#[derive(Debug, Eq, PartialEq)]
pub enum StoreProof {
    /// Authoritative absence after the original attempt has stopped. Not a timed-out lookup.
    Absent,
    /// Exact match for the supplied hash/length or full published manifest and target.
    Exact,
    /// Partial, inconsistent, or unsupported observations.
    Unknown,
}

pub trait PartStore {
    /// Consume exactly one part before reporting success. A part alone is not visible.
    fn put_part(
        &mut self,
        target: UploadTarget,
        ordinal: usize,
        part: Part,
        source: &mut dyn Read,
    ) -> Result<(), StoreError>;

    /// Publish only after all parts have been confirmed against this manifest.
    fn publish(&mut self, target: UploadTarget, manifest: &Manifest) -> Result<(), StoreError>;

    /// Read-only observation. Return Unknown if the previous attempt may still commit.
    fn inspect_part(
        &mut self,
        target: UploadTarget,
        ordinal: usize,
        part: Part,
    ) -> Result<StoreProof, StoreError>;

    /// Read-only observation of the entire committed manifest, not just an object name.
    fn inspect_publication(
        &mut self,
        target: UploadTarget,
        manifest: &Manifest,
    ) -> Result<StoreProof, StoreError>;
}

#[derive(Debug)]
pub enum TransferError {
    Queue(QueueError),
    Source(io::Error),
    InvalidPlan,
    MissingSavedPlan,
    PlanChanged,
    PartMismatch,
    /// A snapshot step was stopped before dispatch and released its guarded claim.
    Cancelled,
    StoreUncertain,
}

impl std::fmt::Display for TransferError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::Queue(_) => "queue operation failed",
            Self::Source(_) => "upload source I/O failed",
            Self::InvalidPlan => "invalid upload plan",
            Self::MissingSavedPlan => "no saved upload plan for this job in the selected scope",
            Self::PlanChanged => "upload plan does not match the queued job",
            Self::PartMismatch => "upload content or consumption differs from its plan",
            Self::Cancelled => "snapshot step cancelled before store dispatch",
            Self::StoreUncertain => "store outcome needs reconciliation",
        };
        f.write_str(message)
    }
}

impl std::error::Error for TransferError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Queue(error) => Some(error),
            Self::Source(error) => Some(error),
            _ => None,
        }
    }
}

impl From<QueueError> for TransferError {
    fn from(error: QueueError) -> Self {
        Self::Queue(error)
    }
}

impl From<io::Error> for TransferError {
    fn from(error: io::Error) -> Self {
        Self::Source(error)
    }
}

impl UploadPlan {
    /// Preflight an immutable source in bounded chunks. Keep the source available for reread.
    pub fn scan<R: Read>(mut source: R, part_bytes: NonZeroU64) -> Result<Self, TransferError> {
        if part_bytes.get() > DEFAULT_PART_BYTES {
            return Err(TransferError::InvalidPlan);
        }
        let mut parts = Vec::new();
        let mut buffer = vec![0; BUFFER_BYTES];
        let mut total = 0_u64;
        loop {
            if parts.len() == MAX_PARTS {
                // Only probe for EOF; never read or hash another full part.
                if source.read(&mut buffer[..1])? == 0 {
                    break;
                }
                return Err(TransferError::InvalidPlan);
            }
            let mut slice = source.by_ref().take(part_bytes.get());
            let mut hash = Sha256::new();
            let mut bytes = 0_u64;
            loop {
                let read = slice.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                hash.update(&buffer[..read]);
                bytes += read as u64;
            }
            if bytes == 0 {
                break;
            }
            let sha256: [u8; 32] = hash.finalize().into();
            total = total.checked_add(bytes).ok_or(TransferError::InvalidPlan)?;
            parts.push(Part { bytes, sha256 });
            if bytes < part_bytes.get() {
                break;
            }
        }
        let manifest = Manifest::v1(parts, total).map_err(|_| TransferError::InvalidPlan)?;
        Ok(Self::from_manifest(manifest))
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub(crate) fn offset(&self, ordinal: usize) -> u64 {
        // At most MAX_PARTS parts of DEFAULT_PART_BYTES.
        ordinal as u64 * self.manifest.parts().first().map_or(0, |part| part.bytes)
    }

    fn from_manifest(manifest: Manifest) -> Self {
        let mut fingerprint = Sha256::new();
        fingerprint.update(b"tg-cloud-upload-plan-v1\0");
        for part in manifest.parts() {
            fingerprint.update(part.bytes.to_be_bytes());
            fingerprint.update(part.sha256);
        }
        Self {
            manifest,
            fingerprint: fingerprint.finalize().into(),
        }
    }

    pub(crate) fn fingerprint(&self) -> &[u8] {
        &self.fingerprint
    }
}

pub(crate) struct CheckedPart<R> {
    source: io::Take<R>,
    hash: Sha256,
    expected: Part,
}

impl<R: Read> CheckedPart<R> {
    pub(crate) fn new(source: R, expected: Part) -> Self {
        Self {
            source: source.take(expected.bytes),
            hash: Sha256::new(),
            expected,
        }
    }

    pub(crate) fn verify(self) -> Result<(), TransferError> {
        let actual: [u8; 32] = self.hash.finalize().into();
        if self.source.limit() != 0 || actual != self.expected.sha256 {
            return Err(TransferError::PartMismatch);
        }
        Ok(())
    }
}

impl<R: Read> Read for CheckedPart<R> {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        let size = self.source.read(data)?;
        self.hash.update(&data[..size]);
        Ok(size)
    }
}
