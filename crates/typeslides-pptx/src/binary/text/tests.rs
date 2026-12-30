use super::{MAX_TAB_STOPS, read_texts};
use crate::binary::body::text_body;
use crate::binary::language::Language;
use crate::binary::record::{Record, kind};
use crate::binary::sheet::Shape;
use crate::binary::test_records::{Listed, atom, utf16, words};
use crate::binary::xml::Rels;

fn halves(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// The text body the text `text` with the records `more` is written as in a presentation whose
/// text is in `language`.
fn written(text: &str, more: &[Vec<u8>], language: Language) -> String {
    let mut records = vec![
        atom(kind::TEXT_HEADER_ATOM, &words(&[4])),
        atom(kind::TEXT_CHARS_ATOM, &utf16(text)),
    ];
    records.extend_from_slice(more);
    let texts = read_texts(records.iter().map(|r| Record::read(r).unwrap().0));
    let listed = Listed::default();
    let mut cx = listed.context(1 << 20);
    cx.language = language;
    text_body(
        &Shape::default(),
        &texts[0],
        None,
        &cx,
        &mut Rels::default(),
        true,
    )
}

/// A `StyleTextPropAtom` of one run of paragraphs, whose properties are `masks` and `data`, over
/// `count` characters that state nothing.
fn style(count: u32, masks: u32, data: &[u16]) -> Vec<u8> {
    let mut bytes = words(&[count]);
    bytes.extend(halves(&[0]));
    bytes.extend(words(&[masks]));
    bytes.extend(halves(data));
    bytes.extend(words(&[count, 0]));
    atom(kind::STYLE_TEXT_PROP_ATOM, &bytes)
}

#[test]
fn a_paragraph_keeps_its_tab_stops_direction_and_line_rules() {
    // The default distance, a stop of each kind, the alignment on the line, the three rules of
    // breaking lines, and right to left.
    let masks = 1 << 15 | 1 << 20 | 1 << 16 | 0x7 << 17 | 1 << 21;
    let stops = [4, 144, 0, 288, 1, 432, 2, 576, 3];
    let mut data = vec![288];
    data.extend(stops);
    data.extend([2, 0b101, 1]);
    let xml = written("ab", &[style(3, masks, &data)], Language::default());
    for part in [
        " defTabSz=\"457200\"",
        " fontAlgn=\"ctr\"",
        " rtl=\"1\"",
        " eaLnBrk=\"1\"",
        " latinLnBrk=\"1\"",
        " hangingPunct=\"1\"",
        "<a:tabLst><a:tab pos=\"228600\" algn=\"l\"/><a:tab pos=\"457200\" algn=\"ctr\"/>\
         <a:tab pos=\"685800\" algn=\"r\"/><a:tab pos=\"914400\" algn=\"dec\"/></a:tabLst>",
    ] {
        assert!(xml.contains(part), "{part} in {xml}");
    }
}

/// Each of the ways a paragraph stands in its column ([MS-PPT] `TextAlignmentEnum`) is written as
/// the one the format names alike.
#[test]
fn a_paragraph_keeps_each_way_it_is_aligned() {
    for (align, name) in [
        (0, "l"),
        (1, "ctr"),
        (2, "r"),
        (3, "just"),
        (4, "dist"),
        (5, "thaiDist"),
        (6, "justLow"),
    ] {
        let xml = written("ab", &[style(3, 1 << 11, &[align])], Language::default());
        assert!(xml.contains(&format!(" algn=\"{name}\"")), "{align}: {xml}");
    }
}

#[test]
fn the_tab_stops_of_the_ruler_hold_for_paragraphs_without_their_own() {
    let ruler = |stops: &[u16]| {
        let mut bytes = words(&[0x1 | 0x4]);
        bytes.extend(halves(&[144]));
        bytes.extend(halves(stops));
        atom(kind::TEXT_RULER_ATOM, &bytes)
    };
    let list = "<a:tabLst><a:tab pos=\"914400\" algn=\"l\"/></a:tabLst>";
    let xml = written("ab", &[ruler(&[1, 576, 0])], Language::default());
    assert!(xml.contains(" defTabSz=\"228600\""), "{xml}");
    assert!(xml.contains(list), "{xml}");

    let own = style(3, 1 << 20, &[1, 288, 2]);
    let xml = written("ab", &[ruler(&[1, 576, 0]), own], Language::default());
    assert!(xml.contains("<a:tab pos=\"457200\" algn=\"r\"/>"), "{xml}");
    assert!(!xml.contains(list), "{xml}");
}

#[test]
fn a_list_of_tab_stops_stops_at_the_most_a_paragraph_takes_and_at_the_end_of_the_record() {
    let mut data = vec![60_000];
    data.extend(std::iter::repeat_n(7, 2 * (MAX_TAB_STOPS + 8)));
    for stops in [&data[..], &data[..5]] {
        let xml = written("ab", &[style(3, 1 << 20, stops)], Language::default());
        let count = xml.matches("<a:tab ").count();
        assert!(count <= MAX_TAB_STOPS, "{count}");
        assert!(xml.contains("<a:t>ab</a:t>"), "{xml}");
    }
}

#[test]
fn a_run_is_in_the_language_it_states_or_the_document_does() {
    // "ab" in English beside Korean, "cd" without a language, "ef" not proofed.
    let mut info = words(&[2, 0b110]);
    info.extend(halves(&[0x0409, 0x0412]));
    info.extend(words(&[2, 0, 3, 0b010]));
    info.extend(halves(&[0x0400]));
    let japanese = Language {
        id: Some(0x0411),
        other: Some(0),
    };
    let xml = written(
        "abcdef",
        &[atom(kind::TEXT_SPECIAL_INFO_ATOM, &info)],
        japanese,
    );
    let runs: Vec<_> = xml.split("<a:r>").skip(1).collect();
    assert_eq!(runs.len(), 3, "{xml}");
    for (run, language, text) in [
        (
            runs[0],
            "<a:rPr lang=\"en-US\" altLang=\"ko-KR\" dirty",
            "ab",
        ),
        (runs[1], "<a:rPr lang=\"ja-JP\" dirty", "cd"),
        (runs[2], "<a:rPr lang=\"ja-JP\" noProof=\"1\" dirty", "ef"),
    ] {
        assert!(run.contains(language), "{language} in {run}");
        assert!(run.contains(&format!("<a:t>{text}</a:t>")), "{run}");
    }
}

#[test]
fn language_runs_end_where_their_record_does() {
    // A run that says it holds more smart tags than any record could.
    let mut info = words(&[2, 0b110]);
    info.extend(halves(&[0x0412, 0x0409]));
    info.extend(words(&[2, 1 << 9, u32::MAX, u32::MAX, 0b010]));
    let xml = written(
        "abcd",
        &[atom(kind::TEXT_SPECIAL_INFO_ATOM, &info)],
        Language::default(),
    );
    assert!(xml.contains("lang=\"ko-KR\" altLang=\"en-US\""), "{xml}");
    assert!(xml.contains("<a:t>cd</a:t>"), "{xml}");
}
