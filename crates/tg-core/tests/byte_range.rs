use tg_core::{ByteRangeError, Manifest, Part, PartSlice};

fn manifest(lengths: &[u64]) -> Result<Manifest, tg_core::DownloadError> {
    Manifest::v1(
        lengths
            .iter()
            .map(|&bytes| Part {
                bytes,
                sha256: [0; 32],
            })
            .collect(),
        lengths.iter().sum(),
    )
}

#[test]
fn range_spans_uneven_parts_with_exclusive_boundaries() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = manifest(&[2, 5, 3, 6])?;
    let range = manifest.select_bytes(Some("bytes=3-10"))?;
    assert_eq!(range.range(), 3..11);
    assert!(range.is_partial());
    assert_eq!(
        range.parts().collect::<Vec<_>>(),
        [
            PartSlice {
                ordinal: 1,
                offset: 1,
                bytes: 4,
            },
            PartSlice {
                ordinal: 2,
                offset: 0,
                bytes: 3,
            },
            PartSlice {
                ordinal: 3,
                offset: 0,
                bytes: 1,
            },
        ]
    );
    let boundary = manifest.select_bytes(Some("bytes=2-6"))?;
    assert_eq!(boundary.parts().count(), 1);
    assert_eq!(boundary.parts().map(|s| s.bytes).sum::<u64>(), 5);
    Ok(())
}

#[test]
fn resolves_full_suffix_open_ended_and_large_decimal_values()
-> Result<(), Box<dyn std::error::Error>> {
    let manifest = manifest(&[4, 5])?;
    let full = manifest.select_bytes(None)?;
    assert!(!full.is_partial());
    assert_eq!(full.range(), 0..9);
    assert_eq!(full.parts().count(), 2);
    for (header, expected) in [
        ("bytes=-3", 6..9),
        ("bytes=3-", 3..9),
        ("bytes=0003-04", 3..5),
        ("\tByTeS=8-99 ", 8..9),
        ("bytes=-18446744073709551616", 0..9),
        ("bytes=7-18446744073709551616", 7..9),
    ] {
        let range = manifest.select_bytes(Some(header))?;
        assert!(range.is_partial());
        assert_eq!(range.range(), expected);
        assert_eq!(
            range.parts().map(|s| s.bytes).sum::<u64>(),
            expected.end - expected.start
        );
    }
    Ok(())
}

#[test]
fn rejects_unbounded_malformed_and_nonoverlapping_ranges() -> Result<(), Box<dyn std::error::Error>>
{
    use ByteRangeError::{Invalid, Unsatisfiable, Unsupported};
    let object = manifest(&[5])?;
    let too_long = format!("bytes=0-{}", "1".repeat(80));
    for (header, expected) in [
        ("bytes=1-0", Invalid),
        ("bytes=1 -3", Invalid),
        ("bytes=+1-3", Invalid),
        ("bytes=-", Invalid),
        ("bytes=1-\n", Invalid),
        ("bytes=5-", Unsatisfiable),
        ("bytes=-0", Unsatisfiable),
        ("bytes=18446744073709551616-", Unsatisfiable),
        ("bytes=18446744073709551617-18446744073709551616", Invalid),
        ("items=0-1", Unsupported),
        ("bytes=0-1,3-4", Unsupported),
        (&too_long, Invalid),
    ] {
        assert_eq!(object.select_bytes(Some(header)).unwrap_err(), expected);
    }
    let empty = manifest(&[])?;
    assert_eq!(empty.select_bytes(None)?.parts().count(), 0);
    assert_eq!(
        empty.select_bytes(Some("bytes=0-")).unwrap_err(),
        Unsatisfiable
    );
    assert_eq!(
        empty.select_bytes(Some("bytes=-1")).unwrap_err(),
        Unsatisfiable
    );
    Ok(())
}

fn payload_manifest(parts: &[&[u8]]) -> Result<Manifest, tg_core::DownloadError> {
    use sha2::{Digest, Sha256};

    Manifest::v1(
        parts
            .iter()
            .map(|bytes| Part {
                bytes: bytes.len() as u64,
                sha256: Sha256::digest(bytes).into(),
            })
            .collect(),
        parts.iter().map(|bytes| bytes.len() as u64).sum(),
    )
}

#[test]
fn copy_outputs_only_verified_slices_and_does_not_open_other_parts()
-> Result<(), Box<dyn std::error::Error>> {
    use std::io::Cursor;

    let parts = [&b"abcd"[..], &b"efgh"[..], &b"ijkl"[..]];
    let manifest = payload_manifest(&parts)?;
    let range = manifest.select_bytes(Some("bytes=2-5"))?;
    let mut opened = Vec::new();
    let mut output = Vec::new();
    range.copy_verified(
        |ordinal| {
            opened.push(ordinal);
            // The copy must rewind rather than assume a fresh cursor.
            let mut input = Cursor::new(parts[ordinal]);
            input.set_position(2);
            Some(input)
        },
        &mut output,
        || true,
    )?;
    assert_eq!(opened, [0, 1]);
    assert_eq!(output, b"cdef");
    Ok(())
}

#[test]
fn copy_does_not_expose_touched_part_until_its_whole_digest_matches()
-> Result<(), Box<dyn std::error::Error>> {
    use std::io::Cursor;
    use tg_core::DownloadError;

    let manifest = payload_manifest(&[b"abcd", b"efgh"])?;
    let range = manifest.select_bytes(Some("bytes=2-5"))?;
    let mut output = Vec::new();
    // The selected slice "ef" is itself unchanged, but the final byte outside
    // that slice is corrupt. Only the first part's verified slice may be emitted.
    let corrupt = [b"abcd", b"efgX"];
    assert!(matches!(
        range.copy_verified(|i| Some(Cursor::new(corrupt[i])), &mut output, || true),
        Err(DownloadError::WrongHash)
    ));
    assert_eq!(output, b"cd");
    output.clear();
    assert!(matches!(
        range.copy_verified(|_| Some(Cursor::new(b"abcde")), &mut output, || true),
        Err(DownloadError::WrongLength)
    ));
    assert!(output.is_empty());
    Ok(())
}

#[test]
fn cancelling_writer_stops_before_opening_next_part() -> Result<(), Box<dyn std::error::Error>> {
    use std::cell::Cell;
    use std::io::{self, Cursor, Write};
    use tg_core::DownloadError;

    struct StopOnWrite<'a>(&'a Cell<bool>);
    impl Write for StopOnWrite<'_> {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            assert_eq!(data, b"cd");
            self.0.set(false);
            Ok(data.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let manifest = payload_manifest(&[b"abcd", b"efgh"])?;
    let range = manifest.select_bytes(Some("bytes=2-5"))?;
    let active = Cell::new(true);
    assert!(matches!(
        range.copy_verified(
            |i| {
                assert_eq!(i, 0);
                Some(Cursor::new(b"abcd"))
            },
            StopOnWrite(&active),
            || active.get(),
        ),
        Err(DownloadError::Cancelled)
    ));
    assert!(!active.get());
    Ok(())
}

#[test]
fn copy_retries_interrupted_reads_and_still_observes_cancellation()
-> Result<(), Box<dyn std::error::Error>> {
fn interrupted_reads_retry_and_remain_cancellable() -> Result<(), Box<dyn std::error::Error>> {
    use std::cell::Cell;
    use std::io::{self, Cursor, Read, Seek, SeekFrom};
    use tg_core::DownloadError;

    // Interrupts the first read of each 4-byte window so every retry path is exercised.
    struct InterruptOnce<'a> {
        input: Cursor<&'static [u8]>,
        seen: &'a Cell<u8>,
    }
    impl Read for InterruptOnce<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let flag = 1 << self.input.position();
            if self.seen.get() & flag == 0 {
                self.seen.set(self.seen.get() | flag);
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.input.read(buf)
        }
    }
    impl Seek for InterruptOnce<'_> {
        fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
            self.input.seek(from)
        }
    }

    // Interrupts a fixed number of reads, then behaves normally and counts calls.
    struct InterruptedReader<'a> {
        inner: Cursor<&'a [u8]>,
        remaining: usize,
        calls: &'a Cell<usize>,
    }
    impl Read for InterruptedReader<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.calls.set(self.calls.get() + 1);
            if self.remaining > 0 {
                self.remaining -= 1;
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.inner.read(buffer)
        }
    }
    impl Seek for InterruptedReader<'_> {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    let manifest = payload_manifest(&[b"abcd"])?;
    let range = manifest.select_bytes(Some("bytes=2-3"))?;
    let seen = Cell::new(0);
    let open = |_| {
        Some(InterruptOnce {
            input: Cursor::new(b"abcd"),
            seen: &seen,
        })
    };
    let mut output = Vec::new();
    range.copy_verified(open, &mut output, || true)?;
    // Verification read, exact-length EOF check, and the second (slice) read.
    assert_eq!(seen.get(), 0b10101);
    assert_eq!(output, b"cd");

    seen.set(0);
    output.clear();
    assert!(matches!(
        range.copy_verified(open, &mut output, || seen.get() == 0),
        Err(DownloadError::Cancelled)
    ));
    assert!(output.is_empty());
    Ok(())
}

#[test]
fn interrupted_reads_retry_and_remain_cancellable() -> Result<(), Box<dyn std::error::Error>> {
    use std::cell::Cell;
    use std::io::{self, Cursor, Read, Seek, SeekFrom};
    use tg_core::DownloadError;

    struct InterruptedReader<'a> {
        inner: Cursor<&'a [u8]>,
        remaining: usize,
        calls: &'a Cell<usize>,
    }
    impl Read for InterruptedReader<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.calls.set(self.calls.get() + 1);
            if self.remaining > 0 {
                self.remaining -= 1;
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.inner.read(buffer)
        }
    }
    impl Seek for InterruptedReader<'_> {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    let manifest = payload_manifest(&[b"abcd"])?;

    let selection = manifest.select_bytes(Some("bytes=1-2"))?;
    let calls = Cell::new(0);
    let mut output = Vec::new();
    selection.copy_verified(
        |_| {
            Some(InterruptedReader {
                inner: Cursor::new(b"abcd"),
                remaining: 2,
                calls: &calls,
            })
        },
        &mut output,
        || true,
    )?;
    assert_eq!(output, b"bc");
    assert!(calls.get() >= 4);

    // A cancellation observed between interrupts still stops the copy.
    calls.set(0);
    output.clear();
    assert!(matches!(
        selection.copy_verified(
            |_| {
                Some(InterruptedReader {
                    inner: Cursor::new(b"abcd"),
                    remaining: 2,
                    calls: &calls,
                })
            },
            &mut output,
            || calls.get() < 2,
        ),
        Err(DownloadError::Cancelled)
    ));
    Ok(())
}
