use std::collections::BTreeMap;

use super::{NamedShows, settings_xml};
use crate::binary::DEFAULT_SCHEME;
use crate::binary::record::{Record, kind};
use crate::binary::test_records::{Listed, atom, container, string, utf16, words};
use crate::binary::xml::Colors;

/// The document with a show `name` of the slides `ids`.
fn document(name: &str, ids: &[u32]) -> Vec<u8> {
    let show = [string(0, name), atom(kind::NAMED_SHOW_SLIDES, &words(ids))];
    let shows = container(kind::NAMED_SHOW, &show);
    let list = container(kind::NAMED_SHOWS, &[shows]);
    container(kind::DOCUMENT, &[list])
}

/// The settings with the flags `flags`, the slides 2 to 4 and the show `name`.
fn settings(flags: u16, name: &str) -> Vec<u8> {
    let mut data = vec![0x00, 0xB0, 0x50, 0xFE];
    data.extend(120_000i32.to_le_bytes());
    data.extend([2, 0, 4, 0]);
    let mut name = utf16(name);
    name.resize(64, 0);
    data.extend(name);
    data.extend(flags.to_le_bytes());
    data.extend([0; 2]);
    atom(kind::SHOW_SETTINGS, &data)
}

#[test]
fn a_named_show_leaves_out_the_slides_the_presentation_does_not_hold() {
    let bytes = document("A & B", &[258, 256, 999, 256]);
    let (doc, _) = Record::read(&bytes).unwrap();
    let rels = BTreeMap::from([(256, "rId2".to_string()), (258, "rId4".to_string())]);
    let listed = Listed::default();
    let cx = listed.context(usize::MAX);
    assert_eq!(
        NamedShows::read(&doc).xml(&rels, &cx),
        "<p:custShowLst><p:custShow name=\"A &amp; B\" id=\"0\"><p:sldLst><p:sld r:id=\"rId4\"/><p:sld r:id=\"rId2\"/><p:sld r:id=\"rId2\"/></p:sldLst></p:custShow></p:custShowLst>"
    );
    assert_eq!(NamedShows::default().xml(&rels, &cx), "");
}

#[test]
fn the_settings_of_the_show_are_written_flag_by_flag() {
    let bytes = document("Short", &[256]);
    let (doc, _) = Record::read(&bytes).unwrap();
    let shows = NamedShows::read(&doc);
    let colors = Colors::Named(&DEFAULT_SCHEME);
    let pen = "<p:penClr><a:srgbClr val=\"00B050\"/></p:penClr>";
    for (flags, name, expected) in [
        (
            0b0000_0001,
            "",
            "<p:showPr showNarration=\"1\"><p:present/><p:sldAll/>",
        ),
        (
            0b1110_0100,
            "",
            "<p:showPr loop=\"1\" useTimings=\"0\"><p:kiosk restart=\"120000\"/><p:sldRg st=\"2\" end=\"4\"/>",
        ),
        (
            0b1_0101_1011,
            "Short",
            "<p:showPr showAnimation=\"0\"><p:browse showScrollbar=\"0\"/><p:custShow id=\"0\"/>",
        ),
        // A show the presentation does not hold: all slides are shown.
        (0b0100_1001, "Long", "<p:showPr><p:present/><p:sldAll/>"),
    ] {
        let bytes = settings(flags, name);
        let (atom, _) = Record::read(&bytes).unwrap();
        assert_eq!(
            settings_xml(&atom, &shows, &colors),
            Some(format!("{expected}{pen}</p:showPr>")),
            "{flags:b}"
        );
    }
    let (cut, _) = Record::read(&[0, 0, 1, 4, 4, 0, 0, 0, 0, 0, 0, 0]).unwrap();
    assert_eq!(settings_xml(&cut, &shows, &colors), None);
}
