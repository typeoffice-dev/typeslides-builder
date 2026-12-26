//! Binary presentations and recovered ZIPs built to cost more to read than their bytes warrant:
//! a persist directory that names one record under many identifiers or whose entries overlap,
//! a slide list that names one slide again and again, and a ZIP found again from its local
//! headers past the bounds reading a package keeps.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use typecore_package::Unlocking;
use typecore_package::{Limit, ReadLimits};
use typeslides_pptx::{PptxError, disassemble, read_unlocked, unlock};

use crate::compound_file;

fn deck(name: &str) -> Vec<u8> {
    let dir: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/package-files/binary");
    fs::read(dir.join(name)).expect("the deck")
}

/// The `PowerPoint Document`, `Current User` and `Pictures` streams of a compound file.
struct Streams {
    document: Vec<u8>,
    current_user: Vec<u8>,
    pictures: Option<Vec<u8>>,
}

fn streams(bytes: &[u8]) -> Streams {
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes)).unwrap();
    let mut read = |name: &str| {
        let mut data = Vec::new();
        file.open_stream(name).ok()?.read_to_end(&mut data).ok()?;
        Some(data)
    };
    Streams {
        document: read("/PowerPoint Document").unwrap(),
        current_user: read("/Current User").unwrap(),
        pictures: read("/Pictures"),
    }
}

impl Streams {
    fn compound_file(&self) -> Vec<u8> {
        let mut members = vec![
            ("PowerPoint Document", self.document.clone()),
            ("Current User", self.current_user.clone()),
        ];
        if let Some(pictures) = &self.pictures {
            members.push(("Pictures", pictures.clone()));
        }
        compound_file::compound_file(9, &members)
    }
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// A record: version and instance, type, length, data.
fn record(version_and_instance: u16, kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = version_and_instance.to_le_bytes().to_vec();
    out.extend(kind.to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

const USER_EDIT: u16 = 0x0FF5;
const PERSIST_DIRECTORY: u16 = 0x1772;
const CURRENT_USER: u16 = 0x0FF6;
const HEADER_TOKEN: u32 = 0xE391_C05F;

/// A `Current User` stream naming the user edit at `edit`.
fn current_user(edit: u32) -> Vec<u8> {
    let mut data = vec![0u8; 20];
    put_u32(&mut data, 0, 20);
    put_u32(&mut data, 4, HEADER_TOKEN);
    put_u32(&mut data, 8, edit);
    record(0, CURRENT_USER, &data)
}

/// A user edit atom: the edit before it, its persist directory and the document's identifier.
fn user_edit(previous: u32, directory: u32) -> Vec<u8> {
    let mut data = vec![0u8; 28];
    put_u32(&mut data, 8, previous);
    put_u32(&mut data, 12, directory);
    put_u32(&mut data, 16, 1);
    record(0, USER_EDIT, &data)
}

/// A persist directory atom that lists each `(identifier, offset)` as a group of its own.
fn persist_directory(entries: &[(u32, u32)]) -> Vec<u8> {
    let mut data = Vec::new();
    for (id, offset) in entries {
        data.extend((id | (1 << 20)).to_le_bytes());
        data.extend(offset.to_le_bytes());
    }
    record(0, PERSIST_DIRECTORY, &data)
}

/// The persist directory the chain of user edits of `streams` gives, the newest edit's entries
/// first.
fn persist(streams: &Streams) -> BTreeMap<u32, u32> {
    let mut found = BTreeMap::new();
    let mut at = u32_at(&streams.current_user, 16) as usize;
    let doc = &streams.document;
    for _ in 0..32 {
        let directory = u32_at(doc, at + 8 + 12) as usize;
        let len = u32_at(doc, directory + 4) as usize;
        let data = &doc[directory + 8..directory + 8 + len];
        let mut i = 0;
        while i + 4 <= data.len() {
            let word = u32_at(data, i);
            i += 4;
            for n in 0..(word >> 20) {
                found
                    .entry((word & 0xF_FFFF) + n)
                    .or_insert(u32_at(data, i));
                i += 4;
            }
        }
        match u32_at(doc, at + 8 + 8) {
            0 => break,
            previous => at = previous as usize,
        }
    }
    found
}

/// `base` with a user edit added after its newest one, whose persist directory lists `entries`
/// besides what the edit before it lists; the new edit carries the older one's other fields
/// (the document and the encryption session).
fn with_directory(base: &[u8], entries: &[(u32, u32)]) -> Vec<u8> {
    let mut s = streams(base);
    let newest = u32_at(&s.current_user, 16) as usize;
    let len = u32_at(&s.document, newest + 4) as usize;
    let mut edit = s.document[newest..newest + 8 + len].to_vec();
    let directory_at = s.document.len() as u32;
    s.document.extend(persist_directory(entries));
    let edit_at = s.document.len() as u32;
    put_u32(&mut edit, 8 + 8, newest as u32);
    put_u32(&mut edit, 8 + 12, directory_at);
    s.document.extend(edit);
    put_u32(&mut s.current_user, 16, edit_at);
    s.compound_file()
}

#[test]
fn a_record_named_under_many_identifiers_is_decrypted_once() {
    let base = deck("Password_Protected-hello.ppt");
    let unlocking = Unlocking::password("hello");
    let expected = unlock(&base, &unlocking).unwrap().zip.into_owned();
    let document = *persist(&streams(&base))
        .get(&1)
        .expect("the document container");
    let many: Vec<(u32, u32)> = (0..64).map(|n| (1000 + n, document)).collect();
    let crafted = with_directory(&base, &many);
    let converted = unlock(&crafted, &unlocking).expect("opens as the original does");
    assert_eq!(converted.zip.as_ref(), expected.as_slice());
}

#[test]
fn records_that_overlap_are_refused_instead_of_decrypted_again_and_again() {
    let base = deck("Password_Protected-hello.ppt");
    let length = streams(&base).document.len() as u32;
    let overlapping: Vec<(u32, u32)> = (1..length / 8 - 2).map(|n| (1000 + n, n * 8)).collect();
    let crafted = with_directory(&base, &overlapping);
    let error = unlock(&crafted, &Unlocking::password("hello"))
        .map(|_| ())
        .expect_err("refused");
    assert!(
        error.to_string().contains("persist objects overlap"),
        "{error}"
    );
}

/// A presentation whose document stream is `size` bytes of zeros but for the records `put`
/// writes at their offsets, with the user edits at `edits` (each naming the one after it).
fn crafted(size: usize, edits: &[(usize, usize)], put: &[(usize, Vec<u8>)]) -> Vec<u8> {
    let mut document = vec![0u8; size];
    for (n, (at, directory)) in edits.iter().enumerate() {
        let previous = edits.get(n + 1).map_or(0, |(at, _)| *at as u32);
        let edit = user_edit(previous, *directory as u32);
        document[*at..*at + edit.len()].copy_from_slice(&edit);
    }
    for (at, bytes) in put {
        document[*at..*at + bytes.len()].copy_from_slice(bytes);
    }
    compound_file::compound_file(
        9,
        &[
            ("PowerPoint Document", document),
            ("Current User", current_user(edits[0].0 as u32)),
        ],
    )
}

/// A persist directory atom whose length runs to the end of the stream.
fn long_directory() -> Vec<u8> {
    let mut atom = record(0, PERSIST_DIRECTORY, &[]);
    put_u32(&mut atom, 4, u32::MAX);
    atom
}

#[test]
fn persist_directories_that_overlap_hold_more_entries_than_the_stream_can() {
    // Eight directory headers eight bytes apart, each running to the end of the stream.
    let directories: Vec<(usize, Vec<u8>)> =
        (0..8).map(|n| (1024 + n * 8, long_directory())).collect();
    let edits: Vec<(usize, usize)> = (0..8).map(|n| (4096 + n * 64, 1024 + n * 8)).collect();
    let bytes = crafted(64 * 1024, &edits, &directories);
    let error = read_unlocked(&bytes, &ReadLimits::default(), &Unlocking::default())
        .map(|_| ())
        .expect_err("refused");
    assert!(
        error
            .to_string()
            .contains("persist directories hold more entries"),
        "{error}"
    );
}

#[test]
fn a_directory_that_many_edits_name_is_read_once() {
    let edits: Vec<(usize, usize)> = (0..64).map(|n| (40_000 + n * 64, 1024)).collect();
    let bytes = crafted(64 * 1024, &edits, &[(1024, long_directory())]);
    let error = read_unlocked(&bytes, &ReadLimits::default(), &Unlocking::default())
        .map(|_| ())
        .expect_err("a presentation with no document");
    assert!(
        error.to_string().contains("no document container"),
        "{error}"
    );
}

/// The ids of the slide persist atoms of the slide list (instance 0) of `document`, as the
/// offsets of their persist identifier words.
fn slide_persist_ids(document: &[u8]) -> Vec<usize> {
    // SlideListWithTextContainer, instance 0: version 0xF, type 0x0FF0.
    let header = [0x0F, 0x00, 0xF0, 0x0F];
    let start = document
        .windows(4)
        .position(|w| w == header)
        .expect("the slide list");
    let end = start + 8 + u32_at(document, start + 4) as usize;
    let mut at = start + 8;
    let mut ids = Vec::new();
    while at + 8 <= end.min(document.len()) {
        if u16::from_le_bytes([document[at + 2], document[at + 3]]) == 0x03F3 {
            ids.push(at + 8);
        }
        at += 8 + u32_at(document, at + 4) as usize;
    }
    ids
}

#[test]
fn a_slide_list_that_names_one_sheet_again_writes_it_once() {
    let base = deck("headers_footers.ppt");
    let slides = |bytes: &[u8]| {
        let zip = unlock(bytes, &Unlocking::default())
            .unwrap()
            .zip
            .into_owned();
        let package = read_unlocked(&zip, &ReadLimits::default(), &Unlocking::default()).unwrap();
        disassemble(&package).unwrap().deck.slides.len()
    };
    let before = slides(&base);
    let mut s = streams(&base);
    let ids = slide_persist_ids(&s.document);
    assert!(ids.len() >= 2, "{ids:?}");
    for later in &ids[1..] {
        let first = u32_at(&s.document, ids[0]);
        put_u32(&mut s.document, *later, first);
    }
    assert!(before >= 2, "{before}");
    assert_eq!(slides(&s.compound_file()), 1);
}

fn stored(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    cut_off(entries, zip::CompressionMethod::Stored)
}

/// A ZIP of `entries`, packed by `method`, that ends before its central directory.
fn cut_off(entries: &[(&str, Vec<u8>)], method: zip::CompressionMethod) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(method);
    for (name, data) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(data).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    // The central directory is lost, so the entries are found again from their local headers.
    let eocd = bytes
        .windows(4)
        .rposition(|w| w == [b'P', b'K', 5, 6])
        .unwrap();
    let directory = u32_at(&bytes, eocd + 16) as usize;
    bytes[..directory].to_vec()
}

fn recovered(bytes: &[u8], limits: &ReadLimits) -> Result<(), PptxError> {
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    read_unlocked(bytes, limits, &repair).map(|_| ())
}

fn limit_of(result: Result<(), PptxError>) -> Limit {
    match result {
        Err(PptxError::Limit(e)) => e.limit,
        other => panic!("not a limit error: {other:?}"),
    }
}

/// What is found again stands in memory, the binary parts too, so it is held to what a package may
/// hold loaded and not to what one may hold on the disk.
#[test]
fn recovered_parts_are_held_to_what_stands_in_memory() {
    let mebibytes = |count: usize| vec![0u8; count << 20];
    let packed = zip::CompressionMethod::Deflated;
    let two = cut_off(&[("a.bin", mebibytes(4)), ("b.bin", mebibytes(4))], packed);
    let limits = |loaded: u64| ReadLimits {
        loaded_bytes: loaded << 20,
        ..ReadLimits::default()
    };
    assert_eq!(limit_of(recovered(&two, &limits(6))), Limit::TotalBytes);
    // A part packed as it is takes no more than the file it is in.
    let one = stored(&[("a.bin", mebibytes(4))]);
    assert!(!matches!(
        recovered(&one, &limits(1)),
        Err(PptxError::Limit(_))
    ));
}

fn xml(len: usize) -> Vec<u8> {
    let mut data = b"<a>".to_vec();
    data.resize(len - 4, b' ');
    data.extend(b"</a>");
    data
}

#[test]
fn recovered_xml_parts_count_against_the_xml_limit_of_the_package() {
    let bytes = stored(&[("a.xml", xml(300)), ("b.xml", xml(300))]);
    let limits = ReadLimits {
        total_xml_bytes: 500,
        ..ReadLimits::default()
    };
    assert_eq!(limit_of(recovered(&bytes, &limits)), Limit::TotalXmlBytes);
}

#[test]
fn recovered_relationships_count_against_the_relationship_limit() {
    let rels: String = (0..5)
        .map(|n| format!("<Relationship Id=\"r{n}\" Type=\"t\" Target=\"x{n}\"/>"))
        .collect();
    let part = format!(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{rels}</Relationships>"
    );
    let bytes = stored(&[("_rels/.rels", part.into_bytes())]);
    let limits = ReadLimits {
        relationships: 3,
        ..ReadLimits::default()
    };
    assert_eq!(limit_of(recovered(&bytes, &limits)), Limit::Relationships);
}

/// A stored entry's local file header and data.
fn local_entry(name: &str, data: &[u8]) -> Vec<u8> {
    let mut out = vec![b'P', b'K', 3, 4, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    out.extend(0u32.to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out.extend((name.len() as u16).to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(name.as_bytes());
    out.extend(data);
    out
}

#[test]
fn every_recovered_header_counts_against_the_entry_limit() {
    // One name six times: a name found again keeps its first entry, and each header still counts.
    let bytes: Vec<u8> = (0..6)
        .flat_map(|_| local_entry("a.xml", &xml(10)))
        .collect();
    let limits = ReadLimits {
        entries: 4,
        ..ReadLimits::default()
    };
    assert_eq!(limit_of(recovered(&bytes, &limits)), Limit::Entries);
}

#[test]
fn a_recovered_part_that_states_more_bytes_than_the_bound_is_refused_unread() {
    let mut bytes = stored(&[("a.bin", vec![7; 40])]);
    // The local header states a size far past the part limit and past the package's bytes.
    put_u32(&mut bytes, 18, 0x7FFF_FFFF);
    put_u32(&mut bytes, 22, 0x7FFF_FFFF);
    let limits = ReadLimits {
        part_bytes: 1000,
        ..ReadLimits::default()
    };
    assert_eq!(limit_of(recovered(&bytes, &limits)), Limit::PartBytes);
}
