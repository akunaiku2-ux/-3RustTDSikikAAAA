use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

/// Reserved headroom below the provisional 2 GB remote object ceiling.
pub const DEFAULT_PART_BYTES: u64 = 1_900_000_000;
pub(crate) const MAX_PARTS: usize = 32_768;
pub(crate) const BUFFER_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub bytes: u64,
    pub sha256: [u8; 32],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Manifest {
    parts: Vec<Part>,
    bytes: u64,
}

#[derive(Debug)]
pub enum DownloadError {
    InvalidManifest,
    MissingPart,
    WrongLength,
    WrongHash,
    /// Cancellation was observed. The file publisher has not linked the destination.
    /// A streaming writer may already have received a verified prefix.
    Cancelled,
    Io(io::Error),
    /// The verified destination was linked, but syncing its directory failed.
    /// Do not delete or overwrite it on retry; its persistence is unconfirmed.
    PublishedNotSynced(io::Error),
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::InvalidManifest => "invalid manifest",
            Self::MissingPart => "missing part",
            Self::WrongLength => "part length differs from manifest",
            Self::WrongHash => "part checksum differs from manifest",
            Self::Cancelled => "download cancelled",
            Self::Io(_) => "download I/O failed",
            Self::PublishedNotSynced(_) => "verified download linked but directory sync failed",
        };
        f.write_str(message)
    }
}

impl std::error::Error for DownloadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) | Self::PublishedNotSynced(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for DownloadError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl Manifest {
    pub fn v1(parts: Vec<Part>, bytes: u64) -> Result<Self, DownloadError> {
        if parts.len() > MAX_PARTS {
            return Err(DownloadError::InvalidManifest);
        }
        let sum = parts.iter().try_fold(0_u64, |sum, part| {
            if part.bytes == 0 || part.bytes > DEFAULT_PART_BYTES {
                return None;
            }
            sum.checked_add(part.bytes)
        });
        if sum != Some(bytes) {
            return Err(DownloadError::InvalidManifest);
        }
        Ok(Self { parts, bytes })
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}

/// Write incrementally to a caller-owned staging name and publish without overwriting.
/// Both paths must reside on the same filesystem. Not a SAF or encrypted operation.
/// The caller supplies a fresh, private staging path and an already established
/// destination directory. A directory sync error leaves the verified file linked.
pub fn publish_verified<R: Read>(
    manifest: &Manifest,
    open_part: impl FnMut(usize) -> Option<R>,
    stage: &Path,
    destination: &Path,
) -> Result<(), DownloadError> {
    publish_verified_cancellable(manifest, open_part, stage, destination, || true)
}

/// Like [`publish_verified`], with cooperative cancellation. Return `false` from
/// `keep_going` to stop before linking the destination. Checks occur before opening
/// staging, between part reads, and before publication; they cannot interrupt a
/// blocking operation. Once linked, the destination is kept and its directory is synced.
pub fn publish_verified_cancellable<R: Read>(
    manifest: &Manifest,
    open_part: impl FnMut(usize) -> Option<R>,
    stage: &Path,
    destination: &Path,
    keep_going: impl FnMut() -> bool,
) -> Result<(), DownloadError> {
    publish_verified_with_sync(manifest, open_part, stage, destination, keep_going, |dir| {
        fs::File::open(dir)?.sync_all()
    })
}

fn publish_verified_with_sync<R: Read>(
    manifest: &Manifest,
    mut open_part: impl FnMut(usize) -> Option<R>,
    stage: &Path,
    destination: &Path,
    mut keep_going: impl FnMut() -> bool,
    sync_directory: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<(), DownloadError> {
    check_cancel(&mut keep_going)?;
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(stage)?;
    let result = assemble(manifest, &mut open_part, file, &mut keep_going).and_then(|()| {
        check_cancel(&mut keep_going)?;
        fs::hard_link(stage, destination)?;
        sync_directory(parent).map_err(DownloadError::PublishedNotSynced)
    });
    // Publication already succeeded if the link exists. Never delete the destination
    // to compensate for a staging cleanup error; private staging is reclaimed separately.
    let _cleanup = fs::remove_file(stage);
    result
}

pub(crate) fn check_cancel(keep_going: &mut impl FnMut() -> bool) -> Result<(), DownloadError> {
    if keep_going() {
        Ok(())
    } else {
        Err(DownloadError::Cancelled)
    }
}

// An interrupted syscall is retryable, but every retry must observe cancellation.
pub(crate) fn read_cancellable(
    reader: &mut impl Read,
// Interrupted reads have made no progress. Recheck cancellation before retrying,
// including during the EOF probe, rather than turning a transient signal into failure.
pub(crate) fn read_cancellable(
    source: &mut impl Read,
    buffer: &mut [u8],
    keep_going: &mut impl FnMut() -> bool,
) -> Result<usize, DownloadError> {
    loop {
        check_cancel(keep_going)?;
        match reader.read(buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => return Ok(result?),
        match source.read(buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => return result.map_err(DownloadError::from),
        }
    }
}

fn assemble<R: Read>(
    manifest: &Manifest,
    open_part: &mut impl FnMut(usize) -> Option<R>,
    mut file: fs::File,
    keep_going: &mut impl FnMut() -> bool,
) -> Result<(), DownloadError> {
    let mut buffer = vec![0; BUFFER_BYTES];
    for (ordinal, part) in manifest.parts.iter().enumerate() {
        check_cancel(keep_going)?;
        let source = open_part(ordinal).ok_or(DownloadError::MissingPart)?;
        verify_part_into(source, *part, &mut file, &mut buffer, keep_going)?;
    }
    check_cancel(keep_going)?;
    file.sync_all()?;
    Ok(())
}

/// Verify full consumption and checksum while writing to private staging or a sink.
/// Do not pass a public writer: a hash error is only known at the end of the part.
pub(crate) fn verify_part_into(
    source: impl Read,
    part: Part,
    mut sink: impl Write,
    buffer: &mut [u8],
    keep_going: &mut impl FnMut() -> bool,
) -> Result<(), DownloadError> {
    let mut bounded = source.take(part.bytes);
    let mut hasher = Sha256::new();
    while bounded.limit() != 0 {
        check_cancel(keep_going)?;
        let count = read_cancellable(&mut bounded, buffer, keep_going)?;
        if count == 0 {
            return Err(DownloadError::WrongLength);
        }
        hasher.update(&buffer[..count]);
        sink.write_all(&buffer[..count])?;
    }
    check_cancel(keep_going)?;
    if read_cancellable(&mut bounded.into_inner(), &mut buffer[..1], keep_going)? != 0 {
        return Err(DownloadError::WrongLength);
    }
    let actual: [u8; 32] = hasher.finalize().into();
    if actual != part.sha256 {
        return Err(DownloadError::WrongHash);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn failed_directory_sync_preserves_verified_destination()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir =
            std::env::temp_dir().join(format!("tg-core-download-sync-{}", std::process::id()));
        fs::create_dir(&dir)?;
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _result = fs::remove_dir_all(&self.0);
            }
        }
        let cleanup = Cleanup(dir);
        let stage = cleanup.0.join("stage");
        let destination = cleanup.0.join("destination");
        let payload = b"verified";
        let manifest = Manifest::v1(
            vec![Part {
                bytes: payload.len() as u64,
                sha256: Sha256::digest(payload).into(),
            }],
            payload.len() as u64,
        )?;
        let source = |_| Some(Cursor::new(payload));
        let result = publish_verified_with_sync(
            &manifest,
            source,
            &stage,
            &destination,
            || true,
            |parent| {
                assert_eq!(parent, cleanup.0);
                assert_eq!(fs::read(&destination)?, payload);
                Err(io::Error::other("injected directory sync failure"))
            },
        );
        assert!(matches!(result, Err(DownloadError::PublishedNotSynced(_))));
        assert!(!stage.exists());
        assert!(matches!(
            publish_verified(&manifest, source, &stage, &destination),
            Err(DownloadError::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists
        ));
        assert_eq!(fs::read(&destination)?, payload);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&destination)?.permissions().mode() & 0o077, 0);
        }
        Ok(())
    }
}
