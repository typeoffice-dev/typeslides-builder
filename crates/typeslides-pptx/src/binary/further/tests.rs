use super::super::body::char_props;
use super::super::font::Fonts;
use super::super::test_records::{Listed, atom, container, font, tagged, words};
use super::super::text::{Chars, Para, Run};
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
    let mut text = Arc::new(Text {
        runs: names.iter().map(run).collect(),
        paras: names.iter().map(paragraph).collect(),
        ..Text::default()
    });
    let stated = |name, kind, list: &[Vec<u8>]| tagged(name, &[atom(kind, &list.concat())]);
    let data = container(
        kind::CLIENT_DATA,
        &[
            stated("___PPT9", kind::STYLE_TEXT_PROP_9_ATOM, entries),
            stated("___PPT10", kind::STYLE_TEXT_PROP_10_ATOM, fonts),
        ],
    );
    add_further(&mut text, &Record::read(&data).unwrap().0);
    Arc::unwrap_or_clone(text)
}

fn numbers(text: &Text) -> Vec<Option<u16>> {
    let numbers = text.paras.iter().map(|p| p.props.auto_number);
    numbers.map(|n| n.map(|(_, first)| first as u16)).collect()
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
    let (_, inner) = char_props(chars, &listed.context(1 << 20));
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
