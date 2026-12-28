use std::collections::BTreeMap;

use typecore_package::Finding;

use super::{PRESENTATION, Unread, survey};
use crate::binary::document::Streams;
use crate::binary::escher::prop;
use crate::binary::record::{Record, kind};
use crate::binary::test_records::{atom, container, record, tagged, words};

const SLIDE: &str = "ppt/slides/slide1.xml";
/// The persist identifiers of the document and its slide.
const DOCUMENT_ID: u32 = 1;
const SLIDE_ID: u32 = 2;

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
        last_view: 1,
        summary: Vec::new(),
        document_summary: Vec::new(),
    };
    let mut unread = Unread::default();
    survey(
        &mut unread,
        &streams,
        &streams.document_container().expect("the document"),
        &BTreeMap::from([(SLIDE_ID, SLIDE.to_string())]),
        &[true, false],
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

#[test]
fn a_presentation_read_whole_says_nothing() {
    let document = [
        atom(kind::DOCUMENT_ATOM, &[0; 40]),
        container(kind::ENVIRONMENT, &[container(kind::FONT_COLLECTION, &[])]),
        atom(0x03EA, &[]),
    ];
    let slide = [
        atom(kind::SLIDE_ATOM, &[0; 24]),
        drawing(&[shape(
            &[(0x0181, 0xFF), (0x0104, 1)],
            &[container(
                kind::CLIENT_DATA,
                &[container(kind::INTERACTIVE_INFO, &[])],
            )],
        )]),
        record(0, 1, kind::COLOR_SCHEME_ATOM, &[0; 32]),
        tagged(
            "___PPT10",
            &[
                container(kind::COMMENT_10, &[]),
                container(kind::EXT_TIME_NODE, &[]),
            ],
        ),
    ];
    assert_eq!(told(&document, &slide), []);
}

#[test]
fn a_slide_s_objects_are_counted_on_it() {
    let control = container(0x0FEE, &[atom(0x0FC3, &words(&[1, 2, 3, 0, 9, 0]))]);
    let movie = container(
        0x1006,
        &[container(0x1005, &[atom(0x1004, &words(&[4, 0]))])],
    );
    let document = [container(kind::EX_OBJ_LIST, &[control, movie])];
    let shows = |id| container(kind::CLIENT_DATA, &[atom(0x0BC1, &words(&[id]))]);
    let slide = [drawing(&[
        shape(&[], &[shows(3)]),
        shape(&[], &[shows(4)]),
        shape(&[(0x027F, 0x0001_0001)], &[]),
    ])];
    assert_eq!(
        told(&document, &slide),
        on_slide("1 control (its picture is read); 1 perspective effect")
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
fn an_unknown_record_and_an_unknown_property_are_named_by_number() {
    let slide = [atom(0x7777, &[]), drawing(&[shape(&[(0x3EEE, 1)], &[])])];
    assert_eq!(
        told(&[atom(0x7778, &[1, 2])], &slide),
        on_presentation("shape properties 0x3EEE; records of the types 0x7777, 0x7778")
    );
}

#[test]
fn how_a_shape_looks_is_not_named_where_its_newer_copy_states_it() {
    // A perspective that is shown, and the turn of the font, which is no part of the look.
    let properties = [(0x0089, 1), (0x027F, 0x0001_0001)];
    assert_eq!(
        told(&[], &[drawing(&[shape(&properties, &[])])]),
        [
            on_presentation("the font turn and links of text boxes"),
            on_slide("1 perspective effect"),
        ]
        .concat()
    );
    let copied = [&properties[..], &[(0x8000 | prop::NEWER_COPY, 0)]].concat();
    assert_eq!(
        told(&[], &[drawing(&[shape(&copied, &[])])]),
        on_presentation("the font turn and links of text boxes")
    );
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
        last_view: 1,
        summary: Vec::new(),
        document_summary: Vec::new(),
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
    survey(&mut unread, &streams, &doc, &parts, &[]);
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
        nested.extend(kind::DGG_CONTAINER.to_le_bytes());
        nested.extend(u32::try_from((depth - i - 1) * 8).unwrap().to_le_bytes());
    }
    assert!(Record::read(&nested).is_some());
    assert_eq!(told(&[container(kind::DRAWING_GROUP, &[nested])], &[]), []);
}
