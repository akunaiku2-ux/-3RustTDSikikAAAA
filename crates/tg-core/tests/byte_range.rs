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
