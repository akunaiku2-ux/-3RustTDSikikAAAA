use crate::manifest::{BUFFER_BYTES, check_cancel, read_cancellable, verify_part_into};
use crate::{DownloadError, Manifest};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;

const MAX_RANGE_HEADER_BYTES: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ByteRangeError {
    /// The header is malformed or exceeds the parser budget.
    Invalid,
    /// Unknown range unit or a multi-range request.
    Unsupported,
    /// A syntactically valid range selects no bytes of this manifest.
    Unsatisfiable,
}

impl std::fmt::Display for ByteRangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid byte range",
            Self::Unsupported => "unsupported byte range",
            Self::Unsatisfiable => "byte range does not overlap this object",
        })
    }
}

impl std::error::Error for ByteRangeError {}

/// A selection within one immutable manifest. Offsets use an exclusive end.
/// Planning does not read, verify, or make the selected part bytes available.
#[derive(Debug)]
pub struct ByteSelection<'a> {
    manifest: &'a Manifest,
    range: Range<u64>,
    partial: bool,
}

/// Slice within one manifest part, in manifest ordinal order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PartSlice {
    pub ordinal: usize,
    pub offset: u64,
    pub bytes: u64,
}

impl ByteSelection<'_> {
    pub fn range(&self) -> Range<u64> {
        self.range.clone()
    }

    /// True if the caller requested an explicit range, even when it covers the whole object.
    pub fn is_partial(&self) -> bool {
        self.partial
    }

    /// Iterate over the touched parts without allocating a list of slices.
    pub fn parts(&self) -> impl Iterator<Item = PartSlice> + '_ {
        let start = self.range.start;
        let end = self.range.end;
        self.manifest
            .parts()
            .iter()
            .enumerate()
            .scan(0_u64, move |offset, (ordinal, part)| {
                let part_start = *offset;
                if part_start >= end {
                    return None;
                }
                // Manifest validation guarantees all cumulative lengths fit in u64.
                *offset += part.bytes;
                Some((ordinal, part_start, *offset))
            })
            .filter_map(move |(ordinal, part_start, part_end)| {
                let first = start.max(part_start);
                let after = end.min(part_end);
                if first < after {
                    Some(PartSlice {
                        ordinal,
                        offset: first - part_start,
                        bytes: after - first,
                    })
                } else {
                    None
                }
            })
    }

    /// Copy the selected bytes from trusted, immutable, seekable local parts.
    /// Each touched part is verified in full before any of its bytes are written.
    /// The same reader is rewound for its slice: the adapter must guarantee that
    /// its backing bytes cannot change between verification and the second read.
    /// Only touched parts are opened. Memory is bounded to one transfer buffer,
    /// but even a small selection can require reading and hashing a whole part.
    /// On error or cancellation the writer may retain a verified prefix, not a
    /// complete range. The callback cannot interrupt a blocked reader or writer.
    pub fn copy_verified<R: Read + Seek>(
        &self,
        mut open_part: impl FnMut(usize) -> Option<R>,
        mut writer: impl Write,
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<(), DownloadError> {
        check_cancel(&mut keep_going)?;
        let mut buffer = vec![0; BUFFER_BYTES];
        for slice in self.parts() {
            check_cancel(&mut keep_going)?;
            let mut source = open_part(slice.ordinal).ok_or(DownloadError::MissingPart)?;
            source.rewind()?;
            let part = self.manifest.parts()[slice.ordinal];
            verify_part_into(&mut source, part, io::sink(), &mut buffer, &mut keep_going)?;
            check_cancel(&mut keep_going)?;
            source.seek(SeekFrom::Start(slice.offset))?;
            let mut selected = source.take(slice.bytes);
            while selected.limit() != 0 {
                check_cancel(&mut keep_going)?;
                let count = read_cancellable(&mut selected, &mut buffer, &mut keep_going)?;
                if count == 0 {
                    return Err(DownloadError::WrongLength);
                }
                check_cancel(&mut keep_going)?;
                writer.write_all(&buffer[..count])?;
            }
        }
        Ok(())
    }
}

impl Manifest {
    /// Resolve an optional HTTP-style Range value against this manifest only.
    /// Accepts a single `bytes=` range: closed, open-ended, or suffix. No header
    /// selects the whole object (including empty). Multiple ranges are unsupported.
    /// An adapter still needs authorization, response policy, and verified backing data.
    pub fn select_bytes(&self, header: Option<&str>) -> Result<ByteSelection<'_>, ByteRangeError> {
        let range = header
            .map(|header| parse_range(header, self.bytes()))
            .transpose()?
            .unwrap_or(0..self.bytes());
        Ok(ByteSelection {
            manifest: self,
            range,
            partial: header.is_some(),
        })
    }
}

fn parse_range(header: &str, size: u64) -> Result<Range<u64>, ByteRangeError> {
    use ByteRangeError::{Invalid, Unsatisfiable, Unsupported};
    if header.len() > MAX_RANGE_HEADER_BYTES {
        return Err(Invalid);
    }
    let (unit, value) = header
        .trim_matches([' ', '\t'])
        .split_once('=')
        .ok_or(Invalid)?;
    if !unit.eq_ignore_ascii_case("bytes") || value.contains(',') {
        return Err(Unsupported);
    }
    let (left, right) = value.split_once('-').ok_or(Invalid)?;
    if left.is_empty() {
        let suffix = decimal(right)?.min(size);
        if suffix == 0 {
            return Err(Unsatisfiable);
        }
        return Ok(size - suffix..size);
    }
    let start = decimal(left)?;
    let last = if right.is_empty() {
        u64::MAX
    } else {
        let last = decimal(right)?;
        // Compare normalized digits before clamping: even two overflowing
        // offsets can be ordered incorrectly in a closed range.
        let left = left.trim_start_matches('0');
        let right = right.trim_start_matches('0');
        if (left.len(), left) > (right.len(), right) {
            return Err(Invalid);
        }
        last
    };
    if start >= size {
        return Err(Unsatisfiable);
    }
    Ok(start..last.saturating_add(1).min(size))
}

fn decimal(value: &str) -> Result<u64, ByteRangeError> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ByteRangeError::Invalid);
    }
    // Values above u64 are beyond the largest representable manifest offset.
    Ok(value.bytes().fold(0_u64, |number, digit| {
        number
            .saturating_mul(10)
            .saturating_add(u64::from(digit - b'0'))
    }))
}
