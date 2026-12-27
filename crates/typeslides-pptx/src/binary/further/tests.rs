use typecore_package::limits::{Limit, ReadLimits};

use super::super::body::char_props;
use super::super::font::Fonts;
use super::super::shade::Backdrop;
use super::super::test_records::{Listed, atom, container, font, record, tagged, words};
use super::super::text::{Chars, Para, Run, TextColor};
use super::*;

const NUMBERED: u32 = 0x0300_0000;
const NEXT: u32 = 0x0010_0000;
const EAST_ASIAN: u32 = 0x0100_0000;
const COMPLEX: u32 = 0x0200_0000;

/// An entry of PowerPoint 2000: a numbering from `number` where it is given, and the entry of
/// PowerPoint 2002 it names.
fn entry(number: Option<u16>, next: u32) -> Vec<u8> {
    let mut data = number.map_or_else(
        || words(&[0]),
        |number| {
            let fields = [1u16, 3, number].map(u16::to_le_bytes).concat();
            [words(&[NUMBERED]), fields].concat()
        },
    );
    data.extend(words(&[NEXT, next, 0]));
    data
}

fn fonts(masks: u32, numbers: &[u16]) -> Vec<u8> {
    let numbers = numbers.iter().flat_map(|n| n.to_le_bytes());
    words(&[masks]).into_iter().chain(numbers).collect()
}

/// A text with a paragraph and a character run of ten letters for each of `names`, the entries the
/// character runs name, beside these lists.
fn text(names: &[u8], entries: &[Vec<u8>], fonts: &[Vec<u8>]) -> Text {
    let run = |name: &u8| Run {
        count: 10,
        level: 0,
        props: Chars {
            pp9rt: Some(*name),
            ..Chars::default()
        },
    };
    let paragraph = |_: &u8| Run {
        count: 10,
        level: 0,
        props: Para::default(),
    };
    let mut text = Text {
        runs: names.iter().map(run).collect(),
        paras: names.iter().map(paragraph).collect(),
        ..Text::default()
    };
    let stated = |name, kind, list: &[Vec<u8>]| tagged(name, &[atom(kind, &list.concat())]);
    let data = container(
        kind::CLIENT_DATA,
        &[
            stated("___PPT9", kind::STYLE_TEXT_PROP_9_ATOM, entries),
            stated("___PPT10", kind::STYLE_TEXT_PROP_10_ATOM, fonts),
        ],
    );
    Further::of_shape(&Record::read(&data).unwrap().0).add_to(&mut text);
    text
}

fn numbers(text: &Text) -> Vec<Option<u16>> {
    let marks = text.paras.iter().map(|p| p.props.mark);
    marks
        .map(|mark| match mark {
            Some(Mark::Number(_, first)) => Some(first as u16),
            _ => None,
        })
        .collect()
}

fn further(text: &Text) -> Vec<Option<(Option<u16>, Option<u16>)>> {
    let further = text.runs.iter().map(|run| run.props.further);
    further
        .map(|f| f.map(|f| (f.east_asian, f.complex)))
        .collect()
}

#[test]
fn runs_take_the_fonts_their_entry_names() {
    let text = text(
        &[0, 1, 1, 2],
        &[entry(None, 0), entry(Some(4), 1), entry(None, 2)],
        &[
            fonts(EAST_ASIAN | COMPLEX, &[5, 6]),
            fonts(0, &[]),
            fonts(COMPLEX, &[7]),
        ],
    );
    assert_eq!(
        further(&text),
        [Some((Some(5), Some(6))), None, None, Some((None, Some(7)))]
    );
    assert_eq!(numbers(&text), [None, Some(4), Some(4), None]);
}

#[test]
fn the_seventeenth_run_takes_the_seventeenth_entry() {
    let names: Vec<u8> = (0..20).map(|n| n % 16).collect();
    let entries: Vec<_> = (0..20u16)
        .map(|n| entry(Some(n + 1), u32::from(n % 16)))
        .collect();
    let listed: Vec<_> = (0..20).map(|n| fonts(COMPLEX, &[n])).collect();
    let text = text(&names, &entries, &listed);
    let expected: Vec<_> = (0..20).map(|n| Some(n + 1)).collect();
    assert_eq!(numbers(&text), expected);
    let expected: Vec<_> = (0..20).map(|n| Some((None, Some(n)))).collect();
    assert_eq!(further(&text), expected);
}

#[test]
fn a_run_that_names_an_entry_past_the_last_takes_nothing() {
    let text = text(&[9, 3], &[entry(Some(1), 0)], &[fonts(COMPLEX, &[1])]);
    assert_eq!(numbers(&text), [None, None]);
    // Runs without an entry of PowerPoint 2000 name the first one of PowerPoint 2002.
    assert_eq!(further(&text), [Some((None, Some(1))); 2]);
}

#[test]
fn lists_that_end_within_an_entry_keep_the_entries_before_it() {
    let mut cut = entry(Some(2), 1);
    cut.truncate(9);
    let text = text(
        &[0, 1],
        &[entry(Some(1), 0), cut],
        &[fonts(COMPLEX, &[3]), fonts(EAST_ASIAN | COMPLEX, &[4])],
    );
    assert_eq!(numbers(&text), [Some(1), None]);
    assert_eq!(further(&text), [Some((None, Some(3))); 2]);
}

/// The element and the typeface of each font `chars` is written with.
fn written(chars: &Chars) -> Vec<(String, String)> {
    let own = container(
        kind::FONT_COLLECTION,
        &[
            font(0, "Georgia", 0, 18),
            font(1, "Batang", 129, 18),
            font(2, "Tahoma", 0, 34),
        ],
    );
    let further = container(
        kind::FONT_COLLECTION_10,
        &[font(0, "SimSun", 134, 2), font(1, "Mangal", 0, 2)],
    );
    let read = |list| Record::read(list).unwrap().0;
    let listed = Listed {
        fonts: Fonts::read(Some(&read(&own)), Some(&read(&further))),
        ..Listed::default()
    };
    let cx = listed.context(1 << 20);
    let behind = Backdrop {
        ground: cx.ground,
        letters: TextColor::Scheme(1),
    };
    let (_, inner) = char_props(chars, None, behind, &cx);
    let fonts = inner.split("<a:").skip(1).map(|font| {
        let (tag, rest) = font.split_once(" typeface=\"").unwrap();
        (tag.into(), rest.split('"').next().unwrap().into())
    });
    fonts.collect()
}

fn named(fonts: &[(&str, &str)]) -> Vec<(String, String)> {
    let fonts = fonts.iter();
    fonts
        .map(|(tag, face)| ((*tag).into(), (*face).into()))
        .collect()
}

#[test]
fn a_run_of_powerpoint_2002_names_a_font_for_each_script() {
    let chars = Chars {
        font: Some(0),
        east_asian_font: Some(2),
        further: Some(FurtherFonts {
            east_asian: Some(0),
            complex: Some(1),
        }),
        ..Chars::default()
    };
    let expected = [("latin", "Georgia"), ("ea", "SimSun"), ("cs", "Mangal")];
    assert_eq!(written(&chars), named(&expected));
}

#[test]
fn the_older_font_belongs_to_the_script_of_its_character_set() {
    let older = |number| Chars {
        east_asian_font: Some(number),
        ..Chars::default()
    };
    assert_eq!(written(&older(1)), named(&[("ea", "Batang")]));
    assert_eq!(written(&older(2)), named(&[("cs", "Tahoma")]));
    assert_eq!(written(&older(9)), []);
}

/// An entry of PowerPoint 2000 whose paragraph properties are `masks` and `fields`.
fn marked(masks: u32, fields: &[u16]) -> Vec<u8> {
    let fields = fields.iter().flat_map(|n| n.to_le_bytes());
    let mut data: Vec<u8> = words(&[masks]).into_iter().chain(fields).collect();
    data.extend(words(&[0, 0]));
    data
}

#[test]
fn a_mark_is_a_picture_a_number_or_the_character_of_the_bullet() {
    const PICTURE: u32 = 0x0080_0000;
    const HAS_NUMBER: u32 = 0x0200_0000;
    const SCHEME: u32 = 0x0100_0000;
    let entries: Vec<_> = [
        marked(PICTURE, &[4]),
        marked(PICTURE | HAS_NUMBER, &[u16::MAX, 0]),
        marked(PICTURE | HAS_NUMBER | SCHEME, &[u16::MAX, 1, 7, 3]),
        marked(HAS_NUMBER, &[1]),
        marked(0, &[]),
    ]
    .iter()
    .flat_map(|data| read_entries(data))
    .map(|entry| entry.mark)
    .collect();
    assert_eq!(
        entries,
        [
            Some(Mark::Picture(4)),
            Some(Mark::Character),
            Some(Mark::Number(7, 3)),
            Some(Mark::Number(3, 1)),
            None,
        ]
    );
}

/// A document whose tags state `entries` for the outline, each with the slide and the number of its
/// text.
fn outline(entries: &[(u32, u16, Vec<u8>)]) -> Vec<u8> {
    let stated: Vec<_> = (entries.iter())
        .flat_map(|(slide, number, entry)| {
            [
                record(
                    0,
                    *number,
                    kind::OUTLINE_TEXT_PROPS_HEADER_ATOM,
                    &words(&[*slide, 1]),
                ),
                atom(kind::STYLE_TEXT_PROP_9_ATOM, entry),
            ]
        })
        .collect();
    let tag = tagged("___PPT9", &[container(kind::OUTLINE_TEXT_PROPS_9, &stated)]);
    container(kind::DOCUMENT, &[container(kind::DOC_INFO_LIST, &[tag])])
}

/// The numbers `count` texts of the outline of slide 256 take from the document `doc`.
fn outlined(doc: &[u8], count: usize) -> Vec<Vec<Option<u16>>> {
    let mut texts = vec![text(&[0], &[], &[]); count];
    OutlineTexts::read(&Record::read(doc).unwrap().0, &Held::default())
        .unwrap()
        .add_to(256, &mut texts);
    texts.iter().map(numbers).collect()
}

#[test]
fn a_text_of_the_outline_takes_what_the_document_states_for_it() {
    let doc = outline(&[
        (256, 1, entry(Some(5), 0)),
        (257, 0, entry(Some(6), 0)),
        (256, 1, entry(Some(7), 0)),
        (256, 9, entry(Some(8), 0)),
    ]);
    assert_eq!(outlined(&doc, 2), [[None], [Some(5)]]);
}

#[test]
fn entries_of_the_outline_cut_short_or_without_a_text_change_nothing() {
    let whole = outline(&[(256, 0, entry(Some(5), 0))]);
    assert_eq!(outlined(&whole, 1), [[Some(5)]]);
    for end in 0..whole.len() {
        let mut cut = whole[..end].to_vec();
        cut.resize(whole.len(), 0);
        // Whatever stands there is read or passed over.
        outlined(&cut, 1);
    }
    let unnamed = tagged(
        "___PPT9",
        &[container(
            kind::OUTLINE_TEXT_PROPS_9,
            &[atom(kind::STYLE_TEXT_PROP_9_ATOM, &entry(Some(5), 0))],
        )],
    );
    let doc = container(
        kind::DOCUMENT,
        &[container(kind::DOC_INFO_LIST, &[unnamed])],
    );
    assert_eq!(outlined(&doc, 1), [[None]]);
}

#[test]
fn the_entries_of_the_outline_draw_on_what_the_conversion_holds() {
    let doc = outline(&[(256, 0, entry(Some(5), 0))]);
    let doc = Record::read(&doc).unwrap().0;
    let held = |total_bytes| {
        let limits = ReadLimits {
            total_bytes,
            ..ReadLimits::default()
        };
        OutlineTexts::read(&doc, &Held::new(&limits, 0))
    };
    assert!(held(4096).is_ok());
    assert_eq!(held(64).unwrap_err().limit, Limit::TotalBytes);
}
