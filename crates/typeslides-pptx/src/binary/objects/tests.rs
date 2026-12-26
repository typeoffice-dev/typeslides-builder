use std::io::Write as _;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use typecore_package::limits::{Limit, LimitExceeded, ReadLimits};

use super::{linked_file, read_storage};
use crate::PptxError;
use crate::binary::held::Held;
use crate::binary::record::{Record, kind};
use crate::binary::test_records::{record as binary_record, utf16, words};

/// The class of a moniker of the system's own, by the byte that tells them apart.
fn class(first: u8) -> Vec<u8> {
    vec![first, 3, 0, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46]
}

/// A `FileMoniker` of `path`, `parents` folders up, with the path in UTF-16 when `unicode`.
fn file(parents: u16, path: &str, unicode: bool) -> Vec<u8> {
    let mut out = class(0x03);
    out.extend(parents.to_le_bytes());
    let narrow: Vec<u8> = path
        .chars()
        .map(|c| u8::try_from(c).ok().filter(u8::is_ascii).unwrap_or(b'?'))
        .chain([0])
        .collect();
    out.extend(u32::try_from(narrow.len()).unwrap().to_le_bytes());
    out.extend(narrow);
    out.extend([0xFF, 0xFF, 0xAD, 0xDE]);
    out.extend([0; 20]);
    if unicode {
        let path = utf16(path);
        let length = u32::try_from(path.len()).unwrap();
        out.extend((length + 6).to_le_bytes());
        out.extend(length.to_le_bytes());
        out.extend([3, 0]);
        out.extend(path);
    } else {
        out.extend([0; 4]);
    }
    out
}

/// An `ItemMoniker` of `name` after an exclamation mark.
fn item(name: &str) -> Vec<u8> {
    let mut out = class(0x04);
    for text in ["!", name] {
        out.extend(u32::try_from(text.len() + 1).unwrap().to_le_bytes());
        out.extend(text.bytes().chain([0]));
    }
    out
}

fn composite(count: u32, parts: &[Vec<u8>]) -> Vec<u8> {
    [class(0x09), count.to_le_bytes().to_vec(), parts.concat()].concat()
}

/// The `\x01Ole` stream of an object linked by the monikers `relative` and `absolute`.
fn stream(relative: &[u8], absolute: &[u8]) -> Vec<u8> {
    let mut out = words(&[0x0200_0001, 1, 1, 0, 0]);
    for moniker in [relative, absolute] {
        let length = match moniker.len() {
            0 => 0,
            n => u32::try_from(n + 4).unwrap(),
        };
        out.extend(length.to_le_bytes());
        out.extend(moniker);
    }
    out
}

#[test]
fn a_linked_object_names_its_file_and_the_place_in_it() {
    let path = "C:\\numbers\\sales.xlsx";
    let place = composite(2, &[file(0, path, false), item("Sheet1!R1C1:R3C3")]);
    let mut address = vec![
        0xE0, 0xC9, 0xEA, 0x79, 0xF9, 0xBA, 0xCE, 0x11, 0x8C, 0x82, 0, 0xAA, 0, 0x4B, 0xA9, 0x0B,
    ];
    let url = utf16("https://example.com/sales.xlsx\0");
    address.extend(u32::try_from(url.len()).unwrap().to_le_bytes());
    address.extend(url);
    for (relative, absolute, expected) in [
        (
            vec![],
            file(0, path, false),
            "file:///C:/numbers/sales.xlsx",
        ),
        (
            vec![],
            place,
            "file:///C:/numbers/sales.xlsx!Sheet1!R1C1:R3C3",
        ),
        // The path beside the presentation goes before the one from the root.
        (
            file(2, "sales.xlsx", false),
            file(0, path, false),
            "../../sales.xlsx",
        ),
        (
            vec![],
            file(0, "C:\\매출.xlsx", true),
            "file:///C:/매출.xlsx",
        ),
        // The sign of an address and a space are written as an address holds them.
        (
            vec![],
            composite(2, &[file(0, "C:\\my 5% cut.xlsx", false), item("Q 1")]),
            "file:///C:/my%205%25%20cut.xlsx!Q%201",
        ),
        (vec![], address, "https://example.com/sales.xlsx"),
    ] {
        assert_eq!(
            linked_file(&stream(&relative, &absolute)).as_deref(),
            Some(expected)
        );
    }
}

#[test]
fn the_link_powerpoint_writes_to_a_file_is_read() {
    // The stream PowerPoint 16.114 writes for an object linked to `C:\numbers\my costs.xlsx`, up
    // to where the classes and the times begin.
    let mut stream = words(&[0x0200_0001, 9, 3, 0, 0, 0, 0x85]);
    stream.extend([
        3, 3, 0, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46, 0, 0, 0x19, 0, 0, 0,
    ]);
    stream.extend(b"C:\\numbers\\my costs.xlsx\0");
    stream.extend([0xFF, 0xFF, 0xAD, 0xDE]);
    stream.extend([0; 20]);
    stream.extend([0x36, 0, 0, 0, 0x30, 0, 0, 0, 7, 0]);
    stream.extend(utf16("C:/numbers/my costs.xlsx"));
    assert_eq!(
        linked_file(&stream).as_deref(),
        Some("file:///C:/numbers/my%20costs.xlsx")
    );
}

#[test]
fn a_moniker_that_is_none_names_no_file() {
    let whole = stream(&[], &file(0, "C:\\sales.xlsx", true));
    for end in 0..whole.len() {
        assert_eq!(linked_file(&whole[..end]), None, "cut off at {end}");
    }
    let inner = composite(1, &[file(0, "C:\\sales.xlsx", false)]);
    for moniker in [
        // More parts than there are, a composite in a composite, and a path past the longest.
        composite(u32::MAX, &[item("a")]),
        composite(1, &[inner]),
        file(u16::MAX, "sales.xlsx", false),
        file(0, &"a".repeat(40_000), true),
        // A path in a code page the file does not state.
        file(0, "매출.xlsx", false)
            .into_iter()
            .map(|b| if b == b'?' { 0xB8 } else { b })
            .collect(),
        class(0x05),
    ] {
        assert_eq!(linked_file(&stream(&[], &moniker)), None);
    }
}

/// What the storage record of `data`, deflated when `instance` is 1, is read as below `bound`.
fn stored(instance: u16, data: &[u8], bound: u64) -> Result<Option<Vec<u8>>, PptxError> {
    let bytes = binary_record(0, instance, kind::EX_OLE_OBJ_STG, data);
    let (record, _) = Record::read(&bytes).expect("the record");
    let limits = ReadLimits {
        part_bytes: bound,
        ..ReadLimits::default()
    };
    let held = Held::new(&limits, 0);
    read_storage(&record, "ppt/embeddings/oleObject1.bin", &held)
}

#[test]
fn a_storage_inflates_to_the_length_it_states_within_the_bound_of_a_part() {
    let plain = vec![7u8; 100_000];
    let mut deflated = ZlibEncoder::new(Vec::new(), Compression::default());
    deflated.write_all(&plain).unwrap();
    let deflated = deflated.finish().unwrap();
    let says = |length: u32| [&length.to_le_bytes()[..], &deflated].concat();
    assert_eq!(
        stored(1, &says(100_000), 1 << 20).unwrap().as_deref(),
        Some(&plain[..])
    );
    // PowerPoint leaves out the checksum that ends the deflated data.
    let whole = says(100_000);
    assert_eq!(
        stored(1, &whole[..whole.len() - 4], 1 << 20)
            .unwrap()
            .as_deref(),
        Some(&plain[..])
    );
    // It states more than it holds, or holds nothing that is deflated.
    assert_eq!(stored(1, &says(100_001), 1 << 20).unwrap(), None);
    assert_eq!(stored(1, &[1, 0, 0, 0, 9, 9], 1 << 20).unwrap(), None);
    assert_eq!(stored(1, &[1, 0], 1 << 20).unwrap(), None);
    for (instance, data) in [(0, plain.clone()), (1, says(100_000))] {
        match stored(instance, &data, 99_999) {
            Err(PptxError::Limit(LimitExceeded { limit, bound, .. })) => {
                assert_eq!((limit, bound), (Limit::PartBytes, 99_999));
            }
            other => panic!("{other:?}"),
        }
    }
}
