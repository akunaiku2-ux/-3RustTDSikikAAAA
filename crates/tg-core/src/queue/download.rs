use super::upload::decode_saved_plan;
use super::{DONE, Queue, QueueError};
use crate::{
    ByteRangeError, ByteSelection, DownloadError, Space, UploadPlan, UploadTarget,
    publish_verified_cancellable,
};
use rusqlite::{OptionalExtension, params};
use std::io::{Read, Seek, Write};
use std::ops::Range;
use std::path::Path;

#[derive(Debug)]
pub enum SavedDownloadError {
    /// No completed upload with a saved manifest in this scope.
    Unavailable,
    Queue(QueueError),
    Download(DownloadError),
}

impl std::fmt::Display for SavedDownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable => f.write_str("no completed upload with a saved manifest"),
            Self::Queue(error) => std::fmt::Display::fmt(error, f),
            Self::Download(error) => std::fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for SavedDownloadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unavailable => None,
            Self::Queue(error) => Some(error),
            Self::Download(error) => Some(error),
        }
    }
}

/// A completed upload pinned to its saved target and validated manifest. This
/// owns its data; no SQLite statement or lock remains open during playback.
/// It is not an authorization token or proof that a local part still exists.
pub struct SavedDownload {
    target: UploadTarget,
    plan: UploadPlan,
}

/// A byte range resolved before opening any part. The adapter receives the
/// scoped target pinned by the completed upload, not a user-supplied object ID.
pub struct SavedByteRange<'a> {
    target: UploadTarget,
    selection: ByteSelection<'a>,
}

impl SavedDownload {
    pub fn total_bytes(&self) -> u64 {
        self.plan.manifest().bytes()
    }

    pub fn select_bytes(&self, header: Option<&str>) -> Result<SavedByteRange<'_>, ByteRangeError> {
        Ok(SavedByteRange {
            target: self.target,
            selection: self.plan.manifest().select_bytes(header)?,
        })
    }
}

impl SavedByteRange<'_> {
    /// Selected offsets in the complete object, with an exclusive end.
    pub fn range(&self) -> Range<u64> {
        self.selection.range()
    }

    pub fn is_partial(&self) -> bool {
        self.selection.is_partial()
    }

    /// Copy from trusted, immutable, seekable local parts for the pinned target.
    /// A later error can leave a verified prefix; not atomic file publication.
    /// See [`ByteSelection::copy_verified`] for verification and cancellation details.
    pub fn copy_verified<R: Read + Seek>(
        &self,
        mut open_part: impl FnMut(UploadTarget, usize) -> Option<R>,
        writer: impl Write,
        keep_going: impl FnMut() -> bool,
    ) -> Result<(), DownloadError> {
        self.selection.copy_verified(
            |ordinal| open_part(self.target, ordinal),
            writer,
            keep_going,
        )
    }
}

impl Queue {
    /// Publish a verified local copy of a completed upload in the given scope.
    /// The adapter receives the persisted target, never a caller-supplied object ID.
    /// The queue does not hold a transaction or change job state during reads. This
    /// synchronous helper is for offline adapters, not a scheduled download lane.
    /// Use a fresh private staging path and an established destination directory
    /// on the same filesystem; a destination is never overwritten.
    pub fn publish_saved_download<R: Read>(
        &self,
        space: Space,
        id: i64,
        open_part: impl FnMut(UploadTarget, usize) -> Option<R>,
        stage: &Path,
        destination: &Path,
    ) -> Result<(), SavedDownloadError> {
        self.publish_saved_download_cancellable(space, id, open_part, stage, destination, || true)
    }

    /// Like [`Self::publish_saved_download`], stopping before publication when
    /// `keep_going` returns `false`. An in-progress blocking read or sync cannot
    /// be interrupted. A verified file already linked is kept.
    pub fn publish_saved_download_cancellable<R: Read>(
        &self,
        space: Space,
        id: i64,
        mut open_part: impl FnMut(UploadTarget, usize) -> Option<R>,
        stage: &Path,
        destination: &Path,
        keep_going: impl FnMut() -> bool,
    ) -> Result<(), SavedDownloadError> {
        let saved = self.prepare_saved_download(space, id)?;
        publish_verified_cancellable(
            saved.plan.manifest(),
            |ordinal| open_part(saved.target, ordinal),
            stage,
            destination,
            keep_going,
        )
        .map_err(SavedDownloadError::Download)
    }

    /// Load only a completed upload in the requested scope. Checks the stored
    /// plan fingerprint and final checkpoint; no part I/O or queue mutation.
    /// Runtime adapters still must authorize the scope before calling this.
    pub fn prepare_saved_download(
        &self,
        space: Space,
        id: i64,
    ) -> Result<SavedDownload, SavedDownloadError> {
        if space.account <= 0 || space.room <= 0 || id <= 0 {
            return Err(SavedDownloadError::Queue(QueueError::InvalidInput));
        }
        let (object, checkpoint, plan) = self
            .db
            .query_row(
                "SELECT object, checkpoint, upload_plan, plan_bytes FROM jobs
                 WHERE id=?1 AND account=?2 AND space=?3 AND state=?4
                 AND plan_bytes IS NOT NULL",
                params![id, space.account, space.room, DONE],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        decode_saved_plan(row.get_ref(2)?, row.get_ref(3)?),
                    ))
                },
            )
            .optional()
            .map_err(QueueError::from)
            .map_err(SavedDownloadError::Queue)?
            .ok_or(SavedDownloadError::Unavailable)?;
        let plan = plan.map_err(SavedDownloadError::Queue)?;
        if object <= 0 || usize::try_from(checkpoint).ok() != Some(plan.manifest().parts().len()) {
            return Err(SavedDownloadError::Queue(QueueError::CorruptState));
        }
        Ok(SavedDownload {
            target: UploadTarget {
                space,
                object,
                job_id: id,
            },
            plan,
        })
    }
}
