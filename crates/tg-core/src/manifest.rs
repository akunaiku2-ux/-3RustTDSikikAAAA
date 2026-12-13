use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

/// Reserved headroom below the provisional 2 GB remote object ceiling.
pub const DEFAULT_PART_BYTES: u64 = 1_900_000_000;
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
    Io(io::Error),
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::InvalidManifest => "invalid manifest",
            Self::MissingPart => "missing part",
            Self::WrongLength => "part length differs from manifest",
            Self::WrongHash => "part checksum differs from manifest",
            Self::Io(_) => "download I/O failed",
        };
        f.write_str(message)
    }
}

impl std::error::Error for DownloadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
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
/// The caller supplies a fresh, private staging path; errors do not remove an existing file.
pub fn publish_verified<R: Read>(
    manifest: &Manifest,
    mut open_part: impl FnMut(usize) -> Option<R>,
    stage: &Path,
    destination: &Path,
) -> Result<(), DownloadError> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(stage)?;
    let result = assemble(manifest, &mut open_part, file).and_then(|()| {
        fs::hard_link(stage, destination)?;
        Ok(())
    });
    // Publication already succeeded if the link exists. Never delete the destination
    // to compensate for a staging cleanup error; private staging is reclaimed separately.
    let _cleanup = fs::remove_file(stage);
    result
}

fn assemble<R: Read>(
    manifest: &Manifest,
    open_part: &mut impl FnMut(usize) -> Option<R>,
    mut file: fs::File,
) -> Result<(), DownloadError> {
    let mut buffer = vec![0; BUFFER_BYTES];
    for (ordinal, part) in manifest.parts.iter().enumerate() {
        let source = open_part(ordinal).ok_or(DownloadError::MissingPart)?;
        let mut bounded = source.take(part.bytes);
        let mut hasher = Sha256::new();
        while bounded.limit() != 0 {
            let count = bounded.read(&mut buffer)?;
            if count == 0 {
                return Err(DownloadError::WrongLength);
            }
            hasher.update(&buffer[..count]);
            file.write_all(&buffer[..count])?;
        }
        if bounded.into_inner().read(&mut buffer[..1])? != 0 {
            return Err(DownloadError::WrongLength);
        }
        let actual: [u8; 32] = hasher.finalize().into();
        if actual != part.sha256 {
            return Err(DownloadError::WrongHash);
        }
    }
    file.sync_all()?;
    Ok(())
}
