//! Presentations built to cost more than their bytes warrant, each converted as a file that is
//! opened. A test holds them by what the conversion keeps in memory, by the bytes it asks for or
//! by what it refuses, never by the clock.

use std::io::{Cursor, Write};
use std::iter;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use typecore_alloc_count::{bytes_asked, measuring, peak_bytes, reset_peak};
use typecore_package::limits::{Limit, ReadLimits};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::escher::prop;
use super::record::kind;
use super::test_records::{atom, container, record, string, utf16, words};
use super::{Converted, convert};
use crate::PptxError;
use compound_file::compound_file;

#[path = "../../../../testing/package-files/compound_file.rs"]
mod compound_file;

const MIB: usize = 1 << 20;
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MAIN: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";

/// What `work` returns, the most bytes it held at once and the bytes it asked for in all.
fn spent<T>(work: impl FnOnce() -> T) -> (T, usize, usize) {
    let _alone = measuring();
    reset_peak();
    let (held, asked) = (peak_bytes(), bytes_asked());
    let out = work();
    (out, peak_bytes() - held, bytes_asked() - asked)
}

/// A binary presentation as it is put together: its document, the objects its persist directory
/// names, and its pictures.
struct File {
    stream: Vec<u8>,
    places: Vec<(u32, u32)>,
    pictures: Vec<u8>,
}

impl File {
    /// One whose document holds `records`.
    fn new(records: &[Vec<u8>]) -> File {
        let mut file = File {
            stream: Vec::new(),
            places: Vec::new(),
            pictures: Vec::new(),
        };
        file.add(1, &container(kind::DOCUMENT, records));
        file
    }

    /// Adds `object` under the identifier `id`, and returns where it stands.
    fn add(&mut self, id: u32, object: &[u8]) -> u32 {
        let at = u32::try_from(self.stream.len()).unwrap();
        self.places.push((id, at));
        self.stream.extend(object);
        at
    }

    fn bytes(&self) -> Vec<u8> {
        let mut stream = self.stream.clone();
        let at = |stream: &Vec<u8>| u32::try_from(stream.len()).unwrap();
        let directory = at(&stream);
        let entries: Vec<u32> = (self.places.iter())
            .flat_map(|(id, place)| [id | 1 << 20, *place])
            .collect();
        stream.extend(atom(kind::PERSIST_DIRECTORY_ATOM, &words(&entries)));
        let edit = at(&stream);
        let fields = [0, 0, 0, directory, 1, 0, 0];
        stream.extend(atom(kind::USER_EDIT_ATOM, &words(&fields)));
        let current = atom(0x0FF6, &words(&[20, 0xE391_C05F, edit, 0, 0]));
        let mut members = vec![("PowerPoint Document", stream), ("Current User", current)];
        if !self.pictures.is_empty() {
            members.push(("Pictures", self.pictures.clone()));
        }
        compound_file(12, &members)
    }

    fn converted(&self, limits: &ReadLimits) -> Result<Converted, PptxError> {
        convert(&self.bytes(), None, limits)
    }
}

/// The list of the pages (`instance` 1 the masters, 0 the slides, 2 the notes), each a persist
/// identifier and the number the page goes by.
fn list(instance: u16, pages: &[(u32, u32)]) -> Vec<u8> {
    let atoms: Vec<Vec<u8>> = pages
        .iter()
        .map(|(id, number)| atom(kind::SLIDE_PERSIST_ATOM, &words(&[*id, 0, 0, *number, 0])))
        .collect();
    record(0xF, instance, kind::SLIDE_LIST_WITH_TEXT, &atoms.concat())
}

/// The page of type `ty` whose drawing holds `shapes`, with `more` beside it.
fn page(ty: u16, notes: u32, shapes: &[Vec<u8>], more: &[Vec<u8>]) -> Vec<u8> {
    let first = container(kind::SP_CONTAINER, &[atom(kind::FSP, &words(&[0, 4]))]);
    let group = container(
        kind::SPGR_CONTAINER,
        &[vec![first], shapes.to_vec()].concat(),
    );
    let drawing = container(kind::DRAWING, &[container(kind::DG_CONTAINER, &[group])]);
    let head = atom(kind::SLIDE_ATOM, &words(&[0, 0, 0, 0, notes, 7]));
    container(ty, &[vec![head, drawing], more.to_vec()].concat())
}

/// A file of one slide with `shapes`, whose document holds `records` too.
fn one_slide(shapes: &[Vec<u8>], records: &[Vec<u8>]) -> File {
    let mut file = File::new(&[records.to_vec(), vec![list(0, &[(2, 256)])]].concat());
    file.add(2, &page(kind::SLIDE, 0, shapes, &[]));
    file
}

/// A file of one master with `shapes` and `more`, and a slide that follows it.
fn one_master(shapes: &[Vec<u8>], more: &[Vec<u8>]) -> File {
    let mut file = File::new(&[list(1, &[(2, 0)]), list(0, &[(3, 256)])]);
    file.add(2, &page(kind::MAIN_MASTER, 0, shapes, more));
    file.add(3, &page(kind::SLIDE, 0, &[], &[]));
    file
}

/// The shape `number` of the preset `preset` that holds `records`.
fn shape(number: u32, preset: u16, records: &[Vec<u8>]) -> Vec<u8> {
    let own = [
        record(2, preset, kind::FSP, &words(&[number, 0xA00])),
        atom(kind::CLIENT_ANCHOR, &words(&[0, 0, 100, 100])),
    ];
    container(
        kind::SP_CONTAINER,
        &[own.to_vec(), records.to_vec()].concat(),
    )
}

/// A shape's properties: those with a value, then those with data.
fn properties(values: &[(u16, u32)], data: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (property, value) in values {
        out.extend(property.to_le_bytes());
        out.extend(value.to_le_bytes());
    }
    for (property, data) in data {
        out.extend((property | 0x8000).to_le_bytes());
        out.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    }
    out.extend(data.iter().flat_map(|(_, data)| data.clone()));
    let count = u16::try_from(values.len() + data.len()).unwrap();
    record(3, count, kind::FOPT, &out)
}

/// The text `text` of a shape with the records `more` about it.
fn text(text: &str, more: &[Vec<u8>]) -> Vec<u8> {
    let own = [
        atom(kind::TEXT_HEADER_ATOM, &words(&[4])),
        atom(kind::TEXT_CHARS_ATOM, &utf16(text)),
    ];
    container(
        kind::CLIENT_TEXTBOX,
        &[own.to_vec(), more.to_vec()].concat(),
    )
}

/// The action `what` (1 a macro, 4 a hyperlink) on the characters `from` to `to` of a text.
fn action(what: u8, hyperlink: u32, name: &str, from: u32, to: u32) -> Vec<u8> {
    let mut data = words(&[0, hyperlink]);
    data.extend([what, 0, 0, 0, 8, 0, 0, 0]);
    let mut records = vec![atom(kind::INTERACTIVE_INFO_ATOM, &data)];
    if !name.is_empty() {
        records.push(string(2, name));
    }
    let mut out = container(kind::INTERACTIVE_INFO, &records);
    out.extend(atom(kind::TEXT_INTERACTIVE_INFO_ATOM, &words(&[from, to])));
    out
}

fn deflated(bytes: &[u8]) -> Vec<u8> {
    let mut out = ZlibEncoder::new(Vec::new(), Compression::best());
    out.write_all(bytes).unwrap();
    out.finish().unwrap()
}

/// A deflated metafile of the bytes `deflated`.
fn metafile(deflated: &[u8]) -> Vec<u8> {
    let mut data = vec![0; 16 + 34];
    data.extend(deflated);
    record(0, 0x3D4, 0xF01A, &data)
}

/// The document's list of pictures, at `places` of the pictures' stream.
fn picture_list(places: &[u32]) -> Vec<u8> {
    let entries: Vec<Vec<u8>> = places
        .iter()
        .map(|place| record(2, 2, kind::FBSE, &words(&[0, 0, 0, 0, 0, 0, 1, *place, 0])))
        .collect();
    let store = container(kind::BSTORE_CONTAINER, &entries);
    container(
        kind::DRAWING_GROUP,
        &[container(kind::DGG_CONTAINER, &[store])],
    )
}

/// The parts of `converted` under `folder`, their relationships left out.
fn parts<'a>(converted: &'a Converted, folder: &str) -> Vec<(&'a str, &'a [u8])> {
    let under = |name: &str| name.starts_with(folder) && !name.contains("_rels/");
    (converted.parts.iter())
        .filter(|(name, _)| under(name))
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect()
}

/// The text of the part `name`.
fn part<'a>(converted: &'a Converted, name: &str) -> &'a str {
    let (_, bytes) = (converted.parts.iter())
        .find(|(part, _)| part == name)
        .unwrap_or_else(|| panic!("no {name}"));
    std::str::from_utf8(bytes).unwrap()
}

/// The limit that refused `outcome`.
#[track_caller]
fn refused(outcome: Result<Converted, PptxError>) -> Limit {
    match outcome {
        Err(PptxError::Limit(limit)) => limit.limit,
        Err(other) => panic!("not a limit: {other}"),
        Ok(_) => panic!("converted"),
    }
}

fn package(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn relationships(entries: &str) -> Vec<u8> {
    format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{entries}</Relationships>").into_bytes()
}

/// The layout `instance` a master holds a newer copy of: its part, called `name`, holds `pictures`
/// and leads to what `links` states, with `more` in the copy.
fn layout(
    instance: u16,
    name: &str,
    pictures: &str,
    links: &str,
    more: &[(&str, Vec<u8>)],
) -> Vec<u8> {
    let xml = format!(
        "<p:sldLayout {MAIN}><p:cSld name=\"One\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{pictures}</p:spTree></p:cSld></p:sldLayout>"
    );
    let main =
        format!("<Relationship Id=\"rId1\" Type=\"{OFFICE}/slideLayout\" Target=\"drs/{name}\"/>");
    let own = format!("drs/_rels/{name}.rels");
    let part = format!("drs/{name}");
    let mut parts = vec![
        ("_rels/.rels", relationships(&main)),
        (part.as_str(), xml.into_bytes()),
        (own.as_str(), relationships(links)),
    ];
    parts.extend(more.iter().cloned());
    record(0, instance, kind::CONTENT_MASTER_INFO, &package(&parts))
}

/// The picture `n` of a layout, shown from the relationship `rId{n}`.
fn picture(n: usize) -> String {
    format!(
        "<p:pic><p:nvPicPr><p:cNvPr id=\"{}\" name=\"\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId{n}\"/></p:blipFill><p:spPr/></p:pic>",
        n + 10
    )
}

#[test]
fn a_page_that_many_identifiers_name_is_read_once() {
    let pages: Vec<(u32, u32)> = (0..200).map(|n| (10 + n, 256 + n)).collect();
    let shapes: Vec<Vec<u8>> = (0..1000).map(|n| shape(2 + n, 1, &[])).collect();
    for (instance, ty, folder) in [
        (0, kind::SLIDE, "ppt/slides/"),
        (1, kind::MAIN_MASTER, "ppt/slideMasters/"),
    ] {
        let mut file = File::new(&[list(instance, &pages)]);
        let at = file.add(10, &page(ty, 0, &shapes, &[]));
        file.places
            .extend(pages[1..].iter().map(|(id, _)| (*id, at)));
        let converted = file.converted(&ReadLimits::default()).expect("one page");
        assert_eq!(parts(&converted, folder).len(), 1, "{folder}");
    }
}

#[test]
fn a_notes_page_many_slides_name_is_read_once() {
    let slides: Vec<(u32, u32)> = (0..100).map(|n| (100 + n, 256 + n)).collect();
    let shapes: Vec<Vec<u8>> = (0..2000).map(|n| shape(2 + n, 1, &[])).collect();
    let mut file = File::new(&[list(0, &slides), list(2, &[(2, 300)])]);
    let notes = page(kind::NOTES, 0, &shapes, &[]);
    file.add(2, &notes);
    for (id, _) in &slides {
        file.add(*id, &page(kind::SLIDE, 300, &[], &[]));
    }
    let limits = ReadLimits {
        total_xml_bytes: 4 * MIB as u64,
        ..ReadLimits::default()
    };
    // Every slide writes the notes, so the limit of a package ends it; the page read is one.
    let (outcome, peak, _) = spent(|| file.converted(&limits));
    assert_eq!(refused(outcome), Limit::TotalXmlBytes);
    assert!(peak < 32 * MIB, "{peak} bytes");
}

#[test]
fn pages_that_overlap_are_refused() {
    let filler = atom(0, &[0; 4096]);
    for (instance, ty) in [(0, kind::SLIDE), (1, kind::MAIN_MASTER), (2, kind::NOTES)] {
        // Each page holds the next one.
        let mut nested = container(ty, &[]);
        for _ in 0..32 {
            nested = container(ty, &[filler.clone(), nested]);
        }
        let pages: Vec<(u32, u32)> = (0..32).map(|n| (100 + n, 256 + n)).collect();
        let slides: Vec<(u32, u32)> = (0..32).map(|n| (200 + n, 256 + n)).collect();
        let mut lists = vec![list(instance, &pages)];
        if instance == 2 {
            lists.push(list(0, &slides));
        }
        let mut file = File::new(&lists);
        let first = file.add(100, &nested);
        let step = u32::try_from(8 + filler.len()).unwrap();
        file.places
            .extend((1..32).map(|n| (100 + n, first + n * step)));
        if instance == 2 {
            for (id, number) in &slides {
                file.add(*id, &page(kind::SLIDE, *number, &[], &[]));
            }
        }
        let error = (file.converted(&ReadLimits::default()))
            .map(|converted| converted.parts.len())
            .expect_err("pages in pages");
        assert!(error.to_string().contains("overlap"), "{error}");
    }
}

#[test]
fn a_link_is_written_no_more_often_than_its_part_may_hold() {
    let pieces = 1000;
    let long = "&".repeat(20_000);
    let link = action(1, 0, &long, 0, 2 * pieces);
    let text = text(&"a\u{b}".repeat(pieces as usize), &[link]);
    let file = one_slide(&[shape(2, 202, &[text])], &[]);
    let limits = ReadLimits {
        xml_part_bytes: MIB as u64,
        ..ReadLimits::default()
    };
    let (outcome, peak, _) = spent(|| file.converted(&limits));
    assert_eq!(refused(outcome), Limit::XmlPartBytes);
    assert!(peak < 16 * MIB, "{peak} bytes");
}

#[test]
fn a_field_that_shows_nothing_makes_no_link() {
    let fields: u32 = 2000;
    let mut more = vec![action(1, 0, &"&".repeat(30_000), 0, fields)];
    more.extend((0..fields).map(|at| atom(kind::FOOTER_MC_ATOM, &words(&[at]))));
    let text = text(&"*".repeat(fields as usize), &more);
    let file = one_slide(&[shape(2, 202, &[text])], &[]);
    let (converted, _, asked) = spent(|| file.converted(&ReadLimits::default()));
    converted.expect("a slide of nothing");
    assert!(asked < 64 * MIB, "{asked} bytes");
}

#[test]
fn an_address_many_texts_lead_to_is_taken_once_and_no_longer_than_one() {
    let runs: u32 = 400;
    let address = format!("https://example.com/{}", "a".repeat(MIB));
    let hyperlink = container(
        kind::EX_HYPERLINK,
        &[
            atom(kind::EX_HYPERLINK_ATOM, &words(&[1])),
            string(1, &address),
        ],
    );
    let links: Vec<Vec<u8>> = (0..runs).map(|n| action(4, 1, "", n, n + 1)).collect();
    let text = text(&"a".repeat(runs as usize), &links);
    let file = one_slide(
        &[shape(2, 202, &[text])],
        &[container(kind::EX_OBJ_LIST, &[hyperlink])],
    );
    let (converted, _, asked) = spent(|| file.converted(&ReadLimits::default()));
    let converted = converted.expect("one address");
    assert!(asked < 64 * MIB, "{asked} bytes");
    let rels = part(&converted, "ppt/slides/_rels/slide1.xml.rels");
    assert_eq!(rels.matches("https://example.com/").count(), 1);
    assert!(rels.len() < 40_000, "{} bytes", rels.len());
}

#[test]
fn a_name_is_read_up_to_one_length() {
    let limits = ReadLimits::default();
    let long = "n".repeat(200_000);
    let footer = container(
        kind::HEADERS_FOOTERS,
        &[
            atom(kind::HEADERS_FOOTERS_ATOM, &words(&[0x0020_0000])),
            string(2, &long),
        ],
    );
    let field = text("*", &[atom(kind::FOOTER_MC_ATOM, &words(&[0]))]);
    let mut file = File::new(&[list(0, &[(2, 256)])]);
    let shapes = [shape(2, 202, &[field])];
    file.add(2, &page(kind::SLIDE, 0, &shapes, &[footer]));
    let converted = file.converted(&limits).expect("one slide");
    let slide = part(&converted, "ppt/slides/slide1.xml");
    let written = slide.matches('n').count();
    assert!(slide.contains("nnnnnnnn"), "the footer is shown");
    assert!(written < 40_000, "{written} letters");
}

#[test]
fn the_styles_of_the_document_are_held_once_for_all_masters() {
    let styles: Vec<Vec<u8>> = (0..2000)
        .map(|ty| record(0, ty, kind::TX_MASTER_STYLE_ATOM, &[0, 0]))
        .collect();
    let masters: Vec<(u32, u32)> = (0..100).map(|n| (100 + n, 1 + n)).collect();
    let mut file = File::new(&[container(kind::ENVIRONMENT, &styles), list(1, &masters)]);
    for (id, _) in &masters {
        file.add(*id, &page(kind::MAIN_MASTER, 0, &[], &[]));
    }
    let (converted, peak, _) = spent(|| file.converted(&ReadLimits::default()));
    let converted = converted.expect("the masters");
    assert_eq!(parts(&converted, "ppt/slideMasters/").len(), 100);
    assert!(peak < 64 * MIB, "{peak} bytes");
}

#[test]
fn the_pictures_of_a_file_together_are_held_to_what_stands_in_memory() {
    let blip = metafile(&deflated(&vec![0; 4 * MIB]));
    let second = u32::try_from(blip.len()).unwrap();
    let mut file = one_slide(&[], &[picture_list(&[0, second])]);
    file.pictures = [blip.clone(), blip].concat();
    let limits = |loaded: usize| ReadLimits {
        loaded_bytes: loaded as u64,
        ..ReadLimits::default()
    };
    assert_eq!(refused(file.converted(&limits(6 * MIB))), Limit::TotalBytes);
    let converted = file.converted(&limits(9 * MIB)).expect("two pictures");
    assert_eq!(parts(&converted, "ppt/media/").len(), 2);
}

#[test]
fn a_picture_the_file_holds_as_it_is_takes_no_more_than_the_file() {
    let mut data = vec![0; 17];
    data.extend(vec![7; 4 * MIB]);
    let mut file = one_slide(&[], &[picture_list(&[0])]);
    file.pictures = record(0, 0x46A, 0xF01D, &data);
    let limits = ReadLimits {
        loaded_bytes: MIB as u64,
        ..ReadLimits::default()
    };
    let converted = file.converted(&limits).expect("a photograph");
    assert_eq!(parts(&converted, "ppt/media/")[0].1.len(), 4 * MIB);
}

#[test]
fn a_damaged_picture_many_entries_name_is_unpacked_once() {
    let whole = deflated(&vec![0; 4 * MIB]);
    let mut file = one_slide(&[], &[picture_list(&[0; 100])]);
    file.pictures = metafile(&whole[..whole.len() - 64]);
    let (converted, _, asked) = spent(|| file.converted(&ReadLimits::default()));
    let converted = converted.expect("a slide without its pictures");
    assert_eq!(parts(&converted, "ppt/media/").len(), 0);
    assert!(asked < 64 * MIB, "{asked} bytes");
}

#[test]
fn what_damaged_pictures_unpack_to_counts() {
    let whole = deflated(&vec![0; 4 * MIB]);
    let blip = metafile(&whole[..whole.len() - 64]);
    let length = u32::try_from(blip.len()).unwrap();
    let places: Vec<u32> = (0..20).map(|n| n * length).collect();
    let mut file = one_slide(&[], &[picture_list(&places)]);
    file.pictures = blip.repeat(20);
    let limits = ReadLimits {
        loaded_bytes: 32 * MIB as u64,
        ..ReadLimits::default()
    };
    assert_eq!(refused(file.converted(&limits)), Limit::TotalBytes);
}

#[test]
fn what_objects_of_a_wrong_length_unpack_to_counts() {
    // The storage states one byte more than it holds.
    let mut storage = words(&[4 * MIB as u32 + 1]);
    storage.extend(deflated(&vec![0; 4 * MIB]));
    let storage = record(0, 1, kind::EX_OLE_OBJ_STG, &storage);
    let objects: Vec<Vec<u8>> = (0..20)
        .map(|n| {
            let named = atom(kind::EX_OLE_OBJ_ATOM, &words(&[1, 0, 1 + n, 0, 100 + n, 0]));
            container(kind::EX_OLE_EMBED, &[named])
        })
        .collect();
    let mut file = one_slide(&[], &[container(kind::EX_OBJ_LIST, &objects)]);
    for n in 0..20 {
        file.add(100 + n, &storage);
    }
    let limits = ReadLimits {
        loaded_bytes: 32 * MIB as u64,
        ..ReadLimits::default()
    };
    assert_eq!(refused(file.converted(&limits)), Limit::TotalBytes);
}

#[test]
fn what_a_copy_holds_as_xml_is_held_to_the_limit_of_xml_whatever_its_name() {
    let limits = ReadLimits {
        xml_part_bytes: MIB as u64,
        ..ReadLimits::default()
    };
    let spaces = " ".repeat(2 * MIB);
    for name in ["layout.xml", "layout.bin"] {
        let file = one_master(&[], &[layout(3, name, &spaces, "", &[])]);
        assert_eq!(
            refused(file.converted(&limits)),
            Limit::XmlPartBytes,
            "{name}"
        );
    }
}

#[test]
fn the_xml_of_the_copies_counts_on_from_one_to_the_next() {
    let limits = ReadLimits {
        total_xml_bytes: 2 * MIB as u64,
        ..ReadLimits::default()
    };
    let spaces = " ".repeat(MIB / 2);
    let copies: Vec<Vec<u8>> = (0..8)
        .map(|n| layout(n, "layout.xml", &spaces, "", &[]))
        .collect();
    let file = one_master(&[], &copies);
    assert_eq!(refused(file.converted(&limits)), Limit::TotalXmlBytes);
    assert!(one_master(&[], &copies[..2]).converted(&limits).is_ok());
}

#[test]
fn a_part_many_relationships_of_a_copy_lead_to_is_taken_once() {
    let count = 200;
    let pictures: String = (0..count).map(picture).collect();
    let link = |kind: &str, target: &str| -> String {
        (0..count)
            .map(|n| {
                format!(
                    "<Relationship Id=\"rId{n}\" Type=\"{OFFICE}/{kind}\" Target=\"{target}\"/>"
                )
            })
            .collect()
    };
    let more = [
        ("drs/data.xml", b"<a/>".to_vec()),
        (
            "drs/_rels/data.xml.rels",
            relationships(&link("image", "one.png")),
        ),
        ("drs/one.png", vec![7; 1000]),
    ];
    let links = link("diagramLayout", "data.xml");
    let copy = layout(3, "layout.xml", &pictures, &links, &more);
    let file = one_master(&[], &[copy]);
    let (converted, _, asked) = spent(|| file.converted(&ReadLimits::default()));
    let converted = converted.expect("a layout");
    assert_eq!(parts(&converted, "ppt/diagrams/").len(), 1);
    assert_eq!(parts(&converted, "ppt/media/").len(), 1);
    assert!(asked < 32 * MIB, "{asked} bytes");
}

#[test]
fn a_relationship_of_a_copy_states_no_more_than_its_own_type() {
    let hostile = format!(
        "{OFFICE}/x&quot; Target=&quot;https://example.com/&quot; TargetMode=&quot;External&quot;/&gt;&lt;Relationship Id=&quot;rId77&quot; Type=&quot;{OFFICE}/image"
    );
    let links = format!(
        "<Relationship Id=\"rId0\" Type=\"{hostile}\" Target=\"one.png\" TargetMode=\"External\"/>"
    );
    let file = one_master(&[], &[layout(3, "layout.xml", &picture(0), &links, &[])]);
    let converted = file.converted(&ReadLimits::default()).expect("a master");
    for (name, bytes) in &converted.parts {
        let text = String::from_utf8_lossy(bytes);
        assert!(!text.contains("rId77"), "{name}: {text}");
    }
}

#[test]
fn a_layout_shows_one_footer_of_its_master() {
    let footer = |n: u32| {
        let place = atom(
            kind::PLACEHOLDER_ATOM,
            &[&[0; 4][..], &[9, 0, 0, 0]].concat(),
        );
        let field = text("*", &[atom(kind::FOOTER_MC_ATOM, &words(&[0]))]);
        shape(2 + n, 1, &[container(kind::CLIENT_DATA, &[place]), field])
    };
    let footers: Vec<Vec<u8>> = (0..300).map(footer).collect();
    let copies: Vec<Vec<u8>> = (0..4)
        .map(|n| layout(n, "layout.xml", "", "", &[]))
        .collect();
    let converted = one_master(&footers, &copies)
        .converted(&ReadLimits::default())
        .expect("a master");
    let layouts = parts(&converted, "ppt/slideLayouts/");
    assert!(layouts.len() >= 4, "{}", layouts.len());
    for (name, bytes) in layouts {
        let shown = String::from_utf8_lossy(bytes)
            .matches("type=\"ftr\"")
            .count();
        assert_eq!(shown, 1, "{name}");
    }
}

#[test]
fn a_slide_is_no_larger_than_a_presentation_can_state() {
    let head = |width: u32, height: u32| {
        let mut data = words(&[width, height, 4320, 5760, 1, 2, 0, 0, 0, 0]);
        data[32] = 1;
        atom(kind::DOCUMENT_ATOM, &data)
    };
    for (width, height, stated) in [
        (i32::MAX as u32, 1, "cx=\"51206400\" cy=\"914400\""),
        (u32::MAX, i32::MIN as u32, "cx=\"914400\" cy=\"914400\""),
        (5760, 4320, "cx=\"9144000\" cy=\"6858000\""),
    ] {
        let converted = one_slide(&[], &[head(width, height)])
            .converted(&ReadLimits::default())
            .expect("a slide");
        let presentation = part(&converted, "ppt/presentation.xml");
        let size = presentation.split("<p:sldSz ").nth(1).unwrap();
        assert!(size.starts_with(stated), "{}", &size[..60]);
    }
}

/// The data of `count` colours, each at its place in a shade.
fn colours(count: u16) -> Vec<u8> {
    let mut data = [count, count, 8]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<u8>>();
    for n in 0..u32::from(count) {
        data.extend(words(&[n * 40, n * 60]));
    }
    data
}

/// A group of five hundred shapes on a diagonal with the properties `own`.
fn diagonal(own: &[(u16, u32)]) -> Vec<u8> {
    let whole = [0, 0, 500, 500];
    let first = container(
        kind::SP_CONTAINER,
        &[
            atom(kind::FSPGR, &words(&whole)),
            record(2, 0, kind::FSP, &words(&[2, 0x201])),
            properties(own, &[]),
            atom(kind::CLIENT_ANCHOR, &words(&whole)),
        ],
    );
    let cells = (0..500).map(|n| {
        let at = atom(kind::CHILD_ANCHOR, &words(&[n, n, n + 1, n + 1]));
        let cell = record(2, 1, kind::FSP, &words(&[3 + n, 0xA02]));
        container(kind::SP_CONTAINER, &[cell, at])
    });
    let shapes: Vec<Vec<u8>> = iter::once(first).chain(cells).collect();
    container(kind::SPGR_CONTAINER, &shapes)
}

#[test]
fn a_group_whose_cells_cannot_fill_their_grid_costs_what_a_group_does() {
    let asked = |own: &[(u16, u32)]| {
        let file = one_slide(&vec![diagonal(own); 16], &[]);
        let (converted, _, asked) = spent(|| file.converted(&ReadLimits::default()));
        let converted = converted.expect("groups");
        let slide = part(&converted, "ppt/slides/slide1.xml");
        assert_eq!(slide.matches("<p:grpSp>").count(), 16);
        assert_eq!(slide.matches("<p:sp>").count(), 16 * 500);
        asked
    };
    let (group, table) = (asked(&[]), asked(&[(prop::TABLE, 1)]));
    // Each states a grid of 250,000 places.
    assert!(
        table < group + 8 * MIB,
        "{table} bytes as tables, {group} as groups"
    );
}

#[test]
fn a_shade_and_the_lines_of_a_word_art_stay_within_their_part() {
    // A shade (7) of a thousand colours.
    let fill = [(prop::FILL_TYPE, 7)];
    let shaded = shape(
        2,
        1,
        &[properties(
            &fill,
            &[(prop::FILL_SHADE_COLORS, colours(1000))],
        )],
    );
    let converted = one_slide(&[shaded], &[])
        .converted(&ReadLimits::default())
        .expect("a shape");
    let stops = part(&converted, "ppt/slides/slide1.xml")
        .matches("<a:gs ")
        .count();
    assert!((100..=600).contains(&stops), "{stops} stops");

    let lines = utf16(&"a\r".repeat(5000));
    let data = [
        (prop::GTEXT_UNICODE, lines),
        (prop::FILL_SHADE_COLORS, colours(200)),
    ];
    let letters = shape(2, 136, &[properties(&fill, &data)]);
    let limits = ReadLimits {
        xml_part_bytes: MIB as u64,
        ..ReadLimits::default()
    };
    let file = one_slide(&[letters], &[]);
    let (outcome, peak, _) = spent(|| file.converted(&limits));
    assert_eq!(refused(outcome), Limit::XmlPartBytes);
    assert!(peak < 16 * MIB, "{peak} bytes");
}
