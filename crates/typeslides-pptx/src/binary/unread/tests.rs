//! Each presentation here is the records of one, built in the order [MS-PPT] gives them.

use std::collections::BTreeMap;

use typecore_package::Finding;

use super::{PRESENTATION, Unread, survey};
use crate::binary::document::Streams;
use crate::binary::record::{Record, kind};

const SLIDE: &str = "ppt/slides/slide1.xml";
/// The persist identifiers of the document and its slide.
const DOCUMENT_ID: u32 = 1;
const SLIDE_ID: u32 = 2;

/// A record of type `kind`: a container when `version` is `0xF`.
fn record(version: u16, instance: u16, kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = (instance << 4 | version).to_le_bytes().to_vec();
    out.extend(kind.to_le_bytes());
    out.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    out.extend(data);
    out
}

fn atom(kind: u16, data: &[u8]) -> Vec<u8> {
    record(0, 0, kind, data)
}

fn container(kind: u16, records: &[Vec<u8>]) -> Vec<u8> {
    record(0xF, 0, kind, &records.concat())
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn text(instance: u16, text: &str) -> Vec<u8> {
    let data: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    record(0, instance, kind::CSTRING, &data)
}

/// The records a version of PowerPoint adds under its tag `name`.
fn tagged(name: &str, records: &[Vec<u8>]) -> Vec<u8> {
    let blob = atom(kind::BINARY_TAG_DATA_BLOB, &records.concat());
    container(
        kind::PROG_TAGS,
        &[container(kind::PROG_BINARY_TAG, &[text(0, name), blob])],
    )
}

/// A shape with the properties `props` and the records `more`.
fn shape(props: &[(u16, u32)], more: &[Vec<u8>]) -> Vec<u8> {
    let table: Vec<u8> = props
        .iter()
        .flat_map(|(id, value)| [&id.to_le_bytes()[..], &value.to_le_bytes()[..]].concat())
        .collect();
    let mut records = vec![
        record(2, 1, kind::FSP, &words(&[1026, 0xA00])),
        record(3, u16::try_from(props.len()).unwrap(), kind::FOPT, &table),
        atom(kind::CLIENT_ANCHOR, &[0; 8]),
    ];
    records.extend_from_slice(more);
    container(kind::SP_CONTAINER, &records)
}

/// The drawing of a page whose patriarch holds `shapes`.
fn drawing(shapes: &[Vec<u8>]) -> Vec<u8> {
    let patriarch = container(
        kind::SP_CONTAINER,
        &[
            record(1, 0, kind::FSPGR, &[0; 16]),
            record(2, 0, kind::FSP, &words(&[1024, 5])),
        ],
    );
    let group = container(kind::SPGR_CONTAINER, &[&[patriarch], shapes].concat());
    container(kind::DRAWING, &[container(kind::DG_CONTAINER, &[group])])
}

/// What the report says of a presentation whose document container holds `document` and whose one
/// slide holds `slide`.
fn told(document: &[Vec<u8>], slide: &[Vec<u8>]) -> Vec<(String, String)> {
    let mut document = document.to_vec();
    document.push(container(
        kind::SLIDE_LIST_WITH_TEXT,
        &[atom(
            kind::SLIDE_PERSIST_ATOM,
            &words(&[SLIDE_ID, 0, 0, 256, 0]),
        )],
    ));
    let mut stream = container(kind::DOCUMENT, &document);
    let slide_at = stream.len();
    stream.extend(container(kind::SLIDE, slide));
    survey_of(
        stream,
        BTreeMap::from([(DOCUMENT_ID, 0), (SLIDE_ID, slide_at)]),
    )
}

fn survey_of(document: Vec<u8>, persist: BTreeMap<u32, usize>) -> Vec<(String, String)> {
    let streams = Streams {
        document,
        pictures: Vec::new(),
        persist,
        document_ref: DOCUMENT_ID,
    };
    let mut unread = Unread::default();
    survey(
        &mut unread,
        &streams,
        &streams.document_container().expect("the document"),
        &BTreeMap::from([(SLIDE_ID, SLIDE.to_string())]),
        &[true, false],
        &[(7, "https://example.com/".into(), String::new())],
    );
    unread
        .findings()
        .into_iter()
        .map(|Finding { part, message }| {
            let what = message
                .strip_prefix("not read from the binary file: ")
                .expect("how each finding begins");
            (part, what.to_string())
        })
        .collect()
}

fn on_slide(what: &str) -> Vec<(String, String)> {
    vec![(SLIDE.to_string(), what.to_string())]
}

fn on_presentation(what: &str) -> Vec<(String, String)> {
    vec![(PRESENTATION.to_string(), what.to_string())]
}

/// An action on the object it stands with: `instance` 0 for a click, 1 for the pointer over it.
fn action(instance: u16, action: u8, jump: u8, hyperlink: u32, sound: u32) -> Vec<u8> {
    let mut data = words(&[sound, hyperlink]);
    data.extend([action, 0, jump, 0, 0, 0, 0, 0]);
    record(
        0xF,
        instance,
        kind::INTERACTIVE_INFO,
        &atom(kind::INTERACTIVE_INFO_ATOM, &data),
    )
}

#[test]
fn a_presentation_read_whole_says_nothing() {
    let document = [
        atom(kind::DOCUMENT_ATOM, &[0; 40]),
        container(kind::ENVIRONMENT, &[container(kind::FONT_COLLECTION, &[])]),
        atom(0x03EA, &[]),
    ];
    let link = action(0, 4, 0, 7, 0);
    let slide = [
        atom(kind::SLIDE_ATOM, &[0; 24]),
        drawing(&[shape(
            &[(0x0181, 0xFF), (0x0104, 1)],
            &[container(kind::CLIENT_DATA, &[link])],
        )]),
        record(0, 1, kind::COLOR_SCHEME_ATOM, &[0; 32]),
    ];
    assert_eq!(told(&document, &slide), []);
}

#[test]
fn a_slide_s_tables_objects_and_comments_are_counted_on_it() {
    let embedded = container(0x0FCC, &[atom(0x0FC3, &words(&[1, 0, 3, 0, 9, 0]))]);
    let movie = container(
        0x1006,
        &[container(0x1005, &[atom(0x1004, &words(&[4, 0]))])],
    );
    let document = [container(kind::EX_OBJ_LIST, &[embedded, movie])];
    let shows = |id| container(kind::CLIENT_DATA, &[atom(0x0BC1, &words(&[id]))]);
    let table = container(
        kind::SPGR_CONTAINER,
        &[shape(&[(0x039F, 1)], &[]), shape(&[], &[])],
    );
    let slide = [
        drawing(&[
            table,
            shape(&[], &[shows(3)]),
            shape(&[], &[shows(4)]),
            shape(&[(0x023F, 0x0002_0002)], &[]),
        ]),
        tagged(
            "___PPT10",
            &[container(0x2EE0, &[]), container(0x2EE0, &[])],
        ),
    ];
    assert_eq!(
        told(&document, &slide),
        on_slide(
            "1 table (read as a group of shapes); 1 movie (its picture is read); 1 embedded \
             object (its picture is read); 2 comments; 1 shape shadow"
        )
    );
}

#[test]
fn an_object_no_shape_shows_is_named_with_the_presentation() {
    let linked = container(0x0FCE, &[atom(0x0FC3, &words(&[1, 1, 3, 0, 9, 0]))]);
    assert_eq!(
        told(&[container(kind::EX_OBJ_LIST, &[linked])], &[]),
        on_presentation("1 linked object (its picture is read)")
    );
}

#[test]
fn a_timeline_is_named_only_when_it_animates_something() {
    let timeline = |inner: &[Vec<u8>]| {
        [tagged(
            "___PPT10",
            &[container(
                0xF144,
                &[atom(0xF127, &[0; 32]), container(0xF144, inner)],
            )],
        )]
    };
    assert_eq!(told(&[], &timeline(&[])), []);
    assert_eq!(
        told(&[], &timeline(&[container(0xF131, &[])])),
        on_slide("animations")
    );
}

#[test]
fn the_actions_left_out_and_the_sounds_are_counted() {
    let data = |actions: &[Vec<u8>]| shape(&[], &[container(kind::CLIENT_DATA, actions)]);
    let slide = [drawing(&[
        // A jump to the next slide with a sound; the same for the pointer; a macro; a link whose
        // target the file does not hold.
        data(&[action(0, 3, 1, 0, 5), action(1, 3, 1, 0, 0)]),
        data(&[action(0, 1, 0, 0, 0)]),
        data(&[action(0, 4, 0, 8, 0)]),
    ])];
    assert_eq!(
        told(&[], &slide),
        on_slide(
            "1 sound of an action; 1 action for the pointer over an object; 2 click actions \
             (macros, programs, custom shows or missing targets)"
        )
    );
}

#[test]
fn an_unknown_record_and_an_unknown_property_are_named_by_number() {
    let slide = [atom(0x7777, &[]), drawing(&[shape(&[(0x3EEE, 1)], &[])])];
    assert_eq!(
        told(&[atom(0x7778, &[1, 2])], &slide),
        on_presentation("shape properties 0x3EEE; records of the types 0x7777, 0x7778")
    );
}

#[test]
fn a_page_list_with_a_link_names_the_slide_it_is_of() {
    let list = container(
        kind::SLIDE_LIST_WITH_TEXT,
        &[
            atom(kind::SLIDE_PERSIST_ATOM, &words(&[SLIDE_ID, 0, 0, 256, 0])),
            atom(kind::TEXT_HEADER_ATOM, &words(&[0])),
            action(0, 4, 0, 7, 0),
            atom(kind::TEXT_INTERACTIVE_INFO_ATOM, &words(&[0, 3])),
        ],
    );
    assert_eq!(told(&[list], &[]), on_slide("1 link in a placeholder"));
}

#[test]
fn persist_objects_that_overlap_are_looked_at_up_to_a_bound() {
    // Each object begins inside the one before it and runs to the end of the stream.
    let mut document = container(kind::DOCUMENT, &[]);
    let mut persist = BTreeMap::from([(DOCUMENT_ID, 0)]);
    let filler = atom(0x7777, &[0; 4096]);
    let count = 400;
    for i in 0..count {
        persist.insert(SLIDE_ID + i, document.len());
        let rest = (count - i - 1) as usize * 8 + filler.len();
        let mut header = 0xFu16.to_le_bytes().to_vec();
        header.extend(kind::SLIDE.to_le_bytes());
        header.extend(u32::try_from(rest).unwrap().to_le_bytes());
        document.extend(header);
    }
    document.extend(filler);
    let streams = Streams {
        pictures: Vec::new(),
        document_ref: DOCUMENT_ID,
        document,
        persist,
    };
    let parts = streams
        .persist
        .keys()
        .skip(1)
        .map(|id| (*id, format!("ppt/slides/slide{id}.xml")))
        .collect();
    let mut unread = Unread::default();
    let doc = streams.document_container().expect("the document");
    survey(&mut unread, &streams, &doc, &parts, &[], &[]);
    let found = unread.findings();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].message,
        "not read from the binary file: records that overlap; records of the types 0x03EE"
    );
}

#[test]
fn containers_nested_deeper_than_a_thread_s_stack_are_walked() {
    let depth = 200_000usize;
    let mut nested = Vec::new();
    for i in 0..depth {
        nested.extend(0xFu16.to_le_bytes());
        nested.extend(0xF144u16.to_le_bytes());
        nested.extend(u32::try_from((depth - i - 1) * 8).unwrap().to_le_bytes());
    }
    assert!(Record::read(&nested).is_some());
    assert_eq!(told(&[], &[tagged("___PPT10", &[nested])]), []);
}
