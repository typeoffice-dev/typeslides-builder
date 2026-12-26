//! Reading refuses a package past its read limits, within a time and memory bound: a package
//! larger than the input limit, a part that inflates far past its size, an XML part past the
//! XML part limit, XML parts past the package's XML limit together, a package ending in more
//! end records than the limit, a central directory of more entries than the limit, an entry whose
//! name is longer than the limit, a relationships part of more relationships than the limit.

use std::io::{Cursor, Write};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use typecore_alloc_count::{Counting, bytes_alive, peak_bytes, reset_peak};
use typecore_package::deferred::PackageOrigin;
use typecore_package::{Limit, LimitExceeded, NAME_BYTES, ReadLimits};
use typeslides_pptx::clipboard::{ClipError, read_clip_with};
use typeslides_pptx::{PptxError, read, read_deferred, read_with};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// One test at a time, so a measured peak is that test's read alone.
static ONE: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What `f` returns, the time it took and the most bytes it held allocated at once.
fn measured<T>(f: impl FnOnce() -> T) -> (T, Duration, usize) {
    let base = bytes_alive();
    reset_peak();
    let start = Instant::now();
    let out = f();
    let took = start.elapsed();
    (out, took, peak_bytes().saturating_sub(base))
}

const MIB: u64 = 1 << 20;

fn deflated() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

/// A package of `parts`, each its name and bytes, deflated.
fn package(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in parts {
        zip.start_file(*name, deflated()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

const CONTENT_TYPES: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#;

/// A package whose `ppt/media/bomb.bin` holds `size` zero bytes, a thousandth of that
/// deflated.
fn bomb(size: u64) -> Vec<u8> {
    let zeros = vec![0u8; usize::try_from(size).unwrap()];
    package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("ppt/media/bomb.bin", &zeros),
    ])
}

fn limit_of<T>(result: Result<T, PptxError>) -> LimitExceeded {
    match result {
        Err(PptxError::Limit(e)) => e,
        Err(e) => panic!("refused, but not by a read limit: {e}"),
        Ok(_) => panic!("the package read"),
    }
}

/// `bytes` with each size field of the entry `name` (local header and central directory)
/// set to `size`: a header that understates what the entry inflates to.
fn understated(mut bytes: Vec<u8>, name: &str, size: u32) -> Vec<u8> {
    let name = name.as_bytes();
    let mut at = 0;
    while at + 4 <= bytes.len() {
        let (field, name_at) = match &bytes[at..at + 4] {
            b"PK\x03\x04" => (at + 22, at + 30),
            b"PK\x01\x02" => (at + 24, at + 46),
            _ => {
                at += 1;
                continue;
            }
        };
        if bytes.get(name_at..name_at + name.len()) == Some(name) {
            bytes[field..field + 4].copy_from_slice(&size.to_le_bytes());
        }
        at += 4;
    }
    bytes
}

#[test]
fn a_part_read_is_held_once_in_a_buffer_of_its_size() {
    let _one = one_at_a_time();
    // 40 MiB: a buffer grown by doubling would hold 64 MiB for it.
    let size = 40 * MIB as usize;
    let mut video = vec![0u8; size];
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for b in video.iter_mut() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *b = state as u8;
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file("[Content_Types].xml", deflated()).unwrap();
    zip.write_all(CONTENT_TYPES).unwrap();
    zip.start_file("ppt/media/video.mp4", stored).unwrap();
    zip.write_all(&video).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    drop(video);
    let (result, _, peak) = measured(|| read(&bytes));
    let package = result.unwrap();
    assert!(
        package
            .parts
            .iter()
            .any(|p| p.name == "ppt/media/video.mp4")
    );
    assert!(peak < size + size / 16, "{peak} bytes for a part of {size}");
}

#[test]
fn a_header_that_overstates_a_part_reserves_no_more_than_the_package_holds() {
    let _one = one_at_a_time();
    // 1 MiB of noise deflated, stated at 512 MiB: within the part limit, and as much as its
    // compressed bytes could inflate to.
    let mut noise = vec![0u8; MIB as usize];
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for b in noise.iter_mut() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *b = state as u8;
    }
    let bytes = package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("ppt/media/noise.bin", &noise),
    ]);
    let bytes = understated(bytes, "ppt/media/noise.bin", 512 * MIB as u32);
    let (result, _, peak) = measured(|| read(&bytes));
    match result {
        Err(PptxError::Zip(m)) => assert!(m.contains("not the 536870912"), "{m}"),
        other => panic!("not refused for its stated size: {other:?}"),
    }
    assert!(peak < 16 * MIB as usize, "{peak} bytes");
    let origin = PackageOrigin::Memory(bytes.into());
    let (result, _, peak) = measured(|| read_deferred(origin, &ReadLimits::default()));
    assert!(
        matches!(result, Err(PptxError::Zip(_))),
        "{:?}",
        result.err()
    );
    assert!(peak < 16 * MIB as usize, "{peak} bytes");
}

/// `bytes` with each compressed size field of the entry `name` set to `size`.
fn compressed_stated(mut bytes: Vec<u8>, name: &str, size: u32) -> Vec<u8> {
    let name = name.as_bytes();
    let mut at = 0;
    while at + 4 <= bytes.len() {
        let (field, name_at) = match &bytes[at..at + 4] {
            b"PK\x03\x04" => (at + 18, at + 30),
            b"PK\x01\x02" => (at + 20, at + 46),
            _ => {
                at += 1;
                continue;
            }
        };
        if bytes.get(name_at..name_at + name.len()) == Some(name) {
            bytes[field..field + 4].copy_from_slice(&size.to_le_bytes());
        }
        at += 4;
    }
    bytes
}

#[test]
fn a_header_that_overstates_a_parts_compressed_bytes_reserves_no_more_than_the_package_holds() {
    let _one = one_at_a_time();
    let mut noise = vec![0u8; MIB as usize];
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for b in noise.iter_mut() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *b = state as u8;
    }
    let bytes = package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("ppt/media/noise.bin", &noise),
    ]);
    // 512 MiB stated over 1 GiB of compressed bytes the package does not hold.
    let bytes = understated(bytes, "ppt/media/noise.bin", 512 * MIB as u32);
    let bytes = compressed_stated(bytes, "ppt/media/noise.bin", 1 << 30);
    let (result, _, peak) = measured(|| read(&bytes));
    assert!(result.is_err(), "the package read");
    assert!(peak < 16 * MIB as usize, "{peak} bytes");
}

#[test]
fn a_part_that_inflates_past_the_part_limit_is_refused() {
    let _one = one_at_a_time();
    let limits = ReadLimits {
        part_bytes: MIB,
        ..ReadLimits::default()
    };
    let bytes = bomb(32 * MIB);
    assert!(bytes.len() < 256 * 1024, "{} bytes", bytes.len());
    let (result, took, peak) = measured(|| read_with(&bytes, &limits));
    let e = limit_of(result);
    assert_eq!(e.limit, Limit::PartBytes);
    assert_eq!(e.part.as_deref(), Some("ppt/media/bomb.bin"));
    assert_eq!(e.bound, MIB);
    assert!(took < Duration::from_secs(2), "{took:?}");
    assert!(peak < (4 * MIB) as usize, "{peak} bytes");
}

#[test]
fn a_header_that_understates_a_part_is_refused_without_inflating_past_it() {
    let _one = one_at_a_time();
    let limits = ReadLimits {
        part_bytes: MIB,
        ..ReadLimits::default()
    };
    // Stated at the limit, under it and past it: the reader inflates no further than the
    // smaller of the stated size and the limit.
    for stated in [MIB as u32, 100, 2 * MIB as u32] {
        let bytes = understated(bomb(32 * MIB), "ppt/media/bomb.bin", stated);
        let (result, took, peak) = measured(|| read_with(&bytes, &limits));
        assert!(result.is_err(), "stated {stated}: the package read");
        assert!(took < Duration::from_secs(2), "stated {stated}: {took:?}");
        assert!(peak < (4 * MIB) as usize, "stated {stated}: {peak} bytes");
    }
}

#[test]
fn parts_that_inflate_past_the_package_limit_together_are_refused() {
    let _one = one_at_a_time();
    let limits = ReadLimits {
        part_bytes: MIB,
        total_bytes: 3 * MIB / 2,
        ..ReadLimits::default()
    };
    let half = vec![0u8; (MIB / 2) as usize];
    let bytes = package(&[
        ("ppt/media/a.bin", &half),
        ("ppt/media/b.bin", &half),
        ("ppt/media/c.bin", &half),
        ("ppt/media/d.bin", &half),
    ]);
    let e = limit_of(read_with(&bytes, &limits));
    assert_eq!(e.limit, Limit::TotalBytes);
    assert_eq!(e.part.as_deref(), Some("ppt/media/d.bin"));
    assert_eq!(e.bound, 3 * MIB / 2);
}

/// A package of `count` empty entries.
fn entries(count: u64) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for i in 0..count {
        zip.start_file(format!("e/{i}"), stored).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn a_package_of_more_entries_than_the_default_limit_is_refused() {
    let _one = one_at_a_time();
    // More than 0xFFFF entries: the directory ends in a ZIP64 end record.
    let bytes = entries(ReadLimits::default().entries + 1);
    let (result, took, peak) = measured(|| read(&bytes));
    let e = limit_of(result);
    assert_eq!(e.limit, Limit::Entries);
    assert_eq!(e.part, None);
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert!(
        peak < 4 * bytes.len(),
        "{peak} bytes for {} bytes",
        bytes.len()
    );
}

#[test]
fn a_package_of_more_entries_than_a_limit_is_refused() {
    let _one = one_at_a_time();
    let limits = ReadLimits {
        entries: 100,
        ..ReadLimits::default()
    };
    let e = limit_of(read_with(&entries(101), &limits));
    assert_eq!(e.limit, Limit::Entries);
    assert_eq!(e.bound, 100);
    assert!(read_with(&entries(100), &limits).is_ok());
}

#[test]
fn a_package_of_more_entries_than_the_limit_is_refused_before_any_entry_is_read() {
    let _one = one_at_a_time();
    // Every entry inflates to 4 MiB: reading even one costs more than the whole refusal may.
    let zeros = vec![0u8; (4 * MIB) as usize];
    let names: Vec<String> = (0..8).map(|i| format!("ppt/media/{i}.bin")).collect();
    let parts: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &zeros[..])).collect();
    let bytes = package(&parts);
    let limits = ReadLimits {
        entries: 7,
        ..ReadLimits::default()
    };
    let (result, _, peak) = measured(|| read_with(&bytes, &limits));
    assert_eq!(limit_of(result).limit, Limit::Entries);
    assert!(peak < MIB as usize, "{peak} bytes");
}

#[test]
fn a_large_central_directory_is_parsed_in_time_and_memory_in_proportion_to_it() {
    let _one = one_at_a_time();
    let bytes = entries(4 * ReadLimits::default().entries);
    let (result, took, peak) = measured(|| read(&bytes));
    assert_eq!(limit_of(result).limit, Limit::Entries);
    assert!(took < Duration::from_secs(2), "{took:?}");
    assert!(
        peak < 4 * bytes.len(),
        "{peak} bytes for {} bytes",
        bytes.len()
    );
}

/// Where each central directory header of `bytes` starts.
fn central_headers(bytes: &[u8]) -> Vec<usize> {
    bytes
        .windows(4)
        .enumerate()
        .filter(|(_, w)| *w == b"PK\x01\x02")
        .map(|(at, _)| at)
        .collect()
}

/// A directory of `count` entries ending, in place of its end record, in `records` end
/// records each stating `count` entries from another entry on: each one the reader tries
/// parses the directory from a different start until it runs off its end.
fn end_records(count: u16, records: usize) -> Vec<u8> {
    let mut bytes = entries(u64::from(count));
    bytes.truncate(bytes.len() - 22);
    let headers = central_headers(&bytes);
    assert!(headers.len() > records);
    for &at in headers.iter().skip(1).take(records) {
        let at = u32::try_from(at).unwrap();
        let size = u32::try_from(bytes.len()).unwrap() - at;
        bytes.extend_from_slice(b"PK\x05\x06");
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        bytes.extend_from_slice(&count.to_le_bytes());
        bytes.extend_from_slice(&count.to_le_bytes());
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(&at.to_le_bytes());
        bytes.extend_from_slice(&[0, 0]);
    }
    bytes
}

/// A package of `count` empty entries, each named by `name_len` bytes.
fn long_names(count: u64, name_len: usize) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for i in 0..count {
        let mut name = format!("e/{i}/");
        name.extend(std::iter::repeat_n('n', name_len - name.len()));
        zip.start_file(name, stored).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// `bytes`, a package ending in its one end record, ending in `records` end records in its
/// place, each stating the directory's entries from another header on.
fn with_end_records(mut bytes: Vec<u8>, records: usize) -> Vec<u8> {
    let count = u16::from_le_bytes(
        bytes[bytes.len() - 12..bytes.len() - 10]
            .try_into()
            .unwrap(),
    );
    bytes.truncate(bytes.len() - 22);
    let headers = central_headers(&bytes);
    assert!(headers.len() > records);
    for &at in headers.iter().take(records) {
        let at = u32::try_from(at).unwrap();
        let size = u32::try_from(bytes.len()).unwrap() - at;
        bytes.extend_from_slice(b"PK\x05\x06");
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        bytes.extend_from_slice(&count.to_le_bytes());
        bytes.extend_from_slice(&count.to_le_bytes());
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(&at.to_le_bytes());
        bytes.extend_from_slice(&[0, 0]);
    }
    bytes
}

#[test]
fn a_directory_further_from_the_end_than_the_limit_is_refused_before_it_is_parsed() {
    let _one = one_at_a_time();
    // 1,024 entries of 4,000-byte names: a directory of about 4 MiB, the names held twice over
    // per parse.
    let bytes = long_names(1_024, 4_000);
    let limits = ReadLimits {
        directory_bytes: 2 * MIB,
        ..ReadLimits::default()
    };
    let (result, took, peak) = measured(|| read_with(&bytes, &limits));
    let e = limit_of(result);
    assert_eq!(e.limit, Limit::DirectoryBytes);
    assert_eq!((e.part, e.bound), (None, 2 * MIB));
    assert!(took < Duration::from_millis(200), "{took:?}");
    assert!(peak < 256 * 1024, "{peak} bytes");
    // The directory starts 4 MiB from the end: within a limit of 8 MiB it reads.
    let limits = ReadLimits {
        directory_bytes: 8 * MIB,
        ..ReadLimits::default()
    };
    assert!(read_with(&bytes, &limits).is_ok());
}

#[test]
fn end_records_up_to_the_limit_over_a_directory_within_its_limit_cost_a_bounded_multiple_of_it() {
    let _one = one_at_a_time();
    let records = usize::try_from(ReadLimits::default().end_records).unwrap();
    let bytes = with_end_records(long_names(1_024, 4_000), records);
    let directory = bytes.len() - central_headers(&bytes)[0];
    let limits = ReadLimits {
        directory_bytes: directory as u64,
        ..ReadLimits::default()
    };
    let (result, took, peak) = measured(|| read_with(&bytes, &limits));
    assert!(result.is_ok(), "{:?}", result.err());
    assert!(took < Duration::from_secs(2), "{took:?}");
    // The reader keeps the names of the directory it takes, twice over, and only the fixed
    // header fields of each it tried before.
    assert!(
        peak < 3 * directory,
        "{peak} bytes for a directory of {directory} bytes and {records} end records"
    );
}

#[test]
fn a_package_with_an_entry_name_past_the_limit_is_refused() {
    let _one = one_at_a_time();
    let longest = usize::try_from(NAME_BYTES).unwrap();
    assert!(read(&long_names(1, longest)).is_ok());
    // What leads from such a part would each state its folder again.
    let bytes = long_names(1, longest + 1);
    let origin = PackageOrigin::Memory(bytes.clone().into());
    let deferred = read_deferred(origin, &ReadLimits::default());
    for e in [limit_of(read(&bytes)), limit_of(deferred)] {
        assert_eq!(
            (e.limit, e.part, e.bound),
            (Limit::NameBytes, None, NAME_BYTES)
        );
    }
}

#[test]
fn a_package_is_opened_without_searching_its_bytes_for_signatures() {
    let _one = one_at_a_time();
    // A part of central directory header signatures: a reader that searched the package for
    // where its directory starts would note each of them.
    let signatures = b"PK\x01\x02".repeat(8 * MIB as usize);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file("[Content_Types].xml", deflated()).unwrap();
    zip.write_all(CONTENT_TYPES).unwrap();
    zip.start_file("ppt/media/signatures.bin", stored).unwrap();
    zip.write_all(&signatures).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    drop(signatures);
    let origin = PackageOrigin::Memory(bytes.into());
    let (result, took, peak) = measured(|| read_deferred(origin, &ReadLimits::default()));
    assert!(result.is_ok(), "{:?}", result.err());
    assert!(took < Duration::from_secs(2), "{took:?}");
    assert!(peak < 2 * MIB as usize, "{peak} bytes");
}

#[test]
fn end_records_up_to_the_limit_are_tried_in_time_and_memory_in_proportion_to_the_input() {
    let _one = one_at_a_time();
    let records = usize::try_from(ReadLimits::default().end_records).unwrap();
    let bytes = end_records(20_000, records);
    let (result, took, peak) = measured(|| read(&bytes));
    assert!(result.is_err(), "the package read");
    assert!(took < Duration::from_secs(2), "{took:?}");
    assert!(
        peak < 4 * records * bytes.len(),
        "{peak} bytes for {} bytes",
        bytes.len()
    );
}

#[test]
fn a_package_of_more_end_records_than_the_limit_is_refused_before_any_is_tried() {
    let _one = one_at_a_time();
    // As many as the comment of the last record could hold.
    let bytes = end_records(20_000, 0xFFFF / 22);
    let (result, took, peak) = measured(|| read(&bytes));
    let e = limit_of(result);
    assert_eq!(e.limit, Limit::EndRecords);
    assert_eq!(e.part, None);
    assert_eq!(e.bound, ReadLimits::default().end_records);
    assert!(took < Duration::from_millis(200), "{took:?}");
    assert!(peak < MIB as usize, "{peak} bytes");
}

/// A relationships part of `count` relationships.
fn rels(count: u64) -> Vec<u8> {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for i in 0..count {
        xml.push_str(&format!(
            r#"<Relationship Id="rId{i}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.com/{i}" TargetMode="External"/>"#
        ));
    }
    xml.push_str("</Relationships>");
    xml.into_bytes()
}

#[test]
fn a_relationships_part_of_more_relationships_than_the_default_limit_is_refused() {
    let _one = one_at_a_time();
    let many = rels(ReadLimits::default().relationships + 1);
    let bytes = package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("ppt/slides/_rels/slide1.xml.rels", &many),
    ]);
    let (result, took, _) = measured(|| read(&bytes));
    let e = limit_of(result);
    assert_eq!(e.limit, Limit::Relationships);
    assert_eq!(e.part.as_deref(), Some("ppt/slides/_rels/slide1.xml.rels"));
    assert_eq!(e.bound, ReadLimits::default().relationships);
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[test]
fn a_clip_past_the_part_limit_is_refused() {
    let _one = one_at_a_time();
    let limits = ReadLimits {
        part_bytes: MIB,
        ..ReadLimits::default()
    };
    let bytes = bomb(4 * MIB);
    match read_clip_with(&bytes, &limits) {
        Err(ClipError::Limit(e)) => {
            assert_eq!(e.limit, Limit::PartBytes);
            assert_eq!(e.part.as_deref(), Some("ppt/media/bomb.bin"));
        }
        Err(e) => panic!("refused, but not by a read limit: {e}"),
        Ok(_) => panic!("the clip read"),
    }
}

#[test]
fn a_refusal_names_the_limit_and_the_part() {
    let _one = one_at_a_time();
    let limits = ReadLimits {
        part_bytes: MIB,
        ..ReadLimits::default()
    };
    let e = limit_of(read_with(&bomb(2 * MIB), &limits));
    assert_eq!(
        e.to_string(),
        "read limit: the part ppt/media/bomb.bin inflates past the part limit of 1048576 bytes"
    );
}

#[test]
fn an_xml_part_past_the_xml_part_limit_is_refused_and_a_binary_part_as_large_is_not() {
    let _one = one_at_a_time();
    let limits = ReadLimits {
        part_bytes: 4 * MIB,
        xml_part_bytes: MIB,
        ..ReadLimits::default()
    };
    let mut xml = br#"<?xml version="1.0" encoding="UTF-8"?><p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#.to_vec();
    xml.resize((2 * MIB) as usize, b' ');
    xml.extend_from_slice(b"</p:sld>");
    let bytes = package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("ppt/slides/slide1.xml", &xml),
    ]);
    let e = limit_of(read_with(&bytes, &limits));
    assert_eq!(e.limit, Limit::XmlPartBytes);
    assert_eq!(e.part.as_deref(), Some("ppt/slides/slide1.xml"));
    assert_eq!(e.bound, MIB);
    assert_eq!(
        e.to_string(),
        "read limit: the XML part ppt/slides/slide1.xml inflates past the XML part limit of \
         1048576 bytes"
    );
    let bytes = package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("ppt/media/image1.bin", &xml),
    ]);
    assert!(read_with(&bytes, &limits).is_ok());
}

/// A slide part of `size` bytes, mostly white space.
fn slide_xml(size: usize) -> Vec<u8> {
    let mut xml = br#"<?xml version="1.0" encoding="UTF-8"?><p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#.to_vec();
    xml.resize(size, b' ');
    xml.extend_from_slice(b"</p:sld>");
    xml
}

/// Limits under which one 600 KiB XML part reads and two do not.
fn one_xml_part() -> ReadLimits {
    ReadLimits {
        total_xml_bytes: MIB,
        ..ReadLimits::default()
    }
}

#[test]
fn xml_parts_past_the_xml_limit_together_are_refused_and_binary_parts_as_large_are_not() {
    let _one = one_at_a_time();
    let xml = slide_xml(600 << 10);
    let bytes = package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("ppt/slides/slide1.xml", &xml),
        ("ppt/slides/slide2.xml", &xml),
    ]);
    let e = limit_of(read_with(&bytes, &one_xml_part()));
    assert_eq!(e.limit, Limit::TotalXmlBytes);
    assert_eq!(e.part.as_deref(), Some("ppt/slides/slide2.xml"));
    assert_eq!(e.bound, MIB);
    assert_eq!(
        e.to_string(),
        "read limit: the XML parts of the package inflate past the XML limit of 1048576 bytes \
         at the part ppt/slides/slide2.xml"
    );
    let bytes = package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("ppt/slides/slide1.xml", &xml),
        ("ppt/media/image1.bin", &xml),
        ("ppt/media/image2.bin", &xml),
    ]);
    assert!(read_with(&bytes, &one_xml_part()).is_ok());
}

#[test]
fn a_clip_whose_xml_parts_pass_the_xml_limit_together_is_refused() {
    let _one = one_at_a_time();
    let xml = slide_xml(600 << 10);
    let bytes = package(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("clipboard/drawings/drawing1.xml", &xml),
        ("clipboard/theme/theme1.xml", &xml),
    ]);
    match read_clip_with(&bytes, &one_xml_part()) {
        Err(ClipError::Limit(e)) => {
            assert_eq!(e.limit, Limit::TotalXmlBytes);
            assert_eq!(e.part.as_deref(), Some("clipboard/theme/theme1.xml"));
        }
        Err(e) => panic!("refused, but not by a read limit: {e}"),
        Ok(_) => panic!("the clip read"),
    }
}

/// A package of three entries whose ZIP64 end record, which its saturated end record leads
/// to, states `declared` entries.
fn zip64_declaring(declared: u64) -> Vec<u8> {
    let mut bytes = entries(3);
    let directory = central_headers(&bytes)[0] as u64;
    bytes.truncate(bytes.len() - 22);
    let size = bytes.len() as u64 - directory;
    let record = bytes.len() as u64;
    bytes.extend_from_slice(b"PK\x06\x06");
    bytes.extend_from_slice(&44u64.to_le_bytes());
    bytes.extend_from_slice(&[45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    bytes.extend_from_slice(&declared.to_le_bytes());
    bytes.extend_from_slice(&declared.to_le_bytes());
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(&directory.to_le_bytes());
    bytes.extend_from_slice(b"PK\x06\x07");
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&record.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(b"PK\x05\x06");
    bytes.extend_from_slice(&[0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]);
    bytes.extend_from_slice(&[0xFF; 8]);
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

#[test]
fn a_small_package_whose_zip64_end_record_declares_billions_of_entries_fails_in_bounded_memory() {
    let _one = one_at_a_time();
    // The same records stating the three entries the directory holds read.
    let limits = ReadLimits {
        entries: 2,
        ..ReadLimits::default()
    };
    assert_eq!(
        limit_of(read_with(&zip64_declaring(3), &limits)).limit,
        Limit::Entries
    );
    let bytes = zip64_declaring(4_000_000_000);
    assert!(bytes.len() < 1024, "{} bytes", bytes.len());
    let (result, took, peak) = measured(|| read(&bytes));
    assert!(result.is_err(), "the package read");
    assert!(took < Duration::from_millis(100), "{took:?}");
    assert!(peak < 64 * 1024, "{peak} bytes");
}

#[test]
fn a_package_larger_than_the_input_limit_is_refused_before_it_is_read() {
    let _one = one_at_a_time();
    let bytes = entries(1000);
    let limits = ReadLimits {
        input_bytes: bytes.len() as u64 - 1,
        ..ReadLimits::default()
    };
    let (result, _, peak) = measured(|| read_with(&bytes, &limits));
    let e = limit_of(result);
    assert_eq!(e.limit, Limit::InputBytes);
    assert_eq!(e.part, None);
    assert_eq!(
        e.to_string(),
        format!(
            "read limit: the package is larger than the input limit of {} bytes",
            bytes.len() - 1
        )
    );
    assert!(peak < 1024, "{peak} bytes");
    let limits = ReadLimits {
        input_bytes: bytes.len() as u64,
        ..ReadLimits::default()
    };
    assert!(read_with(&bytes, &limits).is_ok());
}

#[test]
fn a_clip_larger_than_the_input_limit_is_refused() {
    let _one = one_at_a_time();
    let bytes = bomb(MIB);
    let limits = ReadLimits {
        input_bytes: 1024,
        ..ReadLimits::default()
    };
    match read_clip_with(&bytes, &limits) {
        Err(ClipError::Limit(e)) => assert_eq!(e.limit, Limit::InputBytes),
        Err(e) => panic!("refused, but not by a read limit: {e}"),
        Ok(_) => panic!("the clip read"),
    }
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn measure_directory_parse() {
    let _one = one_at_a_time();
    let records = usize::try_from(ReadLimits::default().end_records).unwrap();
    let limits = ReadLimits {
        directory_bytes: 64 * MIB,
        ..ReadLimits::default()
    };
    for (name, bytes) in [
        ("65,534 entries", with_end_records(entries(65_534), records)),
        (
            "16 MiB of names",
            with_end_records(long_names(256, 64_000), records),
        ),
    ] {
        let directory = bytes.len() - central_headers(&bytes)[0];
        let (result, took, peak) = measured(|| read_with(&bytes, &limits));
        println!(
            "{name}: directory {directory} B, {records} end records: peak {peak} B ({:.2}x), {took:?}, {}",
            peak as f64 / directory as f64,
            result.is_ok()
        );
    }
}
