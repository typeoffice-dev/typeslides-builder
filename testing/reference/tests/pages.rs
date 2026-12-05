//! Which slide each page of `PowerPoint`'s PDF is.
//!
//! `PowerPoint` leaves hidden slides out of the PDF, so the pages are
//! assigned to the slides the deck shows, in deck order. The decks here
//! have four slides with the second hidden, so a hidden slide sits between
//! two shown ones and neither "drop the last" nor "shift by one" passes.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use typeslides_reference::deck::{
    CopyEdits, MappingError, clock_fields, freeze_clock, is_hidden, map_pages, read_slides,
    show_slide, slide_parts, write_copy,
};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

#[test]
fn pages_skip_a_hidden_slide_in_the_middle() {
    let hidden = [false, true, false, false];
    assert_eq!(map_pages(&hidden, 3), Ok(vec![1, 3, 4]));
}

#[test]
fn a_page_count_other_than_the_shown_slides_is_refused() {
    let hidden = [false, true, false, false];
    assert_eq!(
        map_pages(&hidden, 4),
        Err(MappingError::PageCount {
            pages: 4,
            shown: vec![1, 3, 4],
            hidden: vec![2]
        })
    );
    assert!(map_pages(&hidden, 2).is_err());
}

#[test]
fn the_refusal_names_the_slides_shown_and_hidden() {
    let mut hidden = vec![false; 210];
    hidden[40] = true;
    hidden[41] = true;
    hidden[199] = true;
    let message = map_pages(&hidden, 214).expect_err("refused").to_string();
    assert_eq!(
        message,
        "the PDF has 214 pages and the deck shows 207 slides (1-40, 43-199, 201-210) and hides \
         41-42, 200, so no page can be matched to a slide"
    );
    let message = map_pages(&[false, false], 3)
        .expect_err("refused")
        .to_string();
    assert_eq!(
        message,
        "the PDF has 3 pages and the deck shows 2 slides (1-2), so no page can be matched to a slide"
    );
}

#[test]
fn show_is_an_xsd_boolean() {
    assert!(is_hidden(
        "<?xml version=\"1.0\"?><p:sld xmlns:p=\"x\" show=\"0\"><p:cSld/></p:sld>"
    ));
    assert!(is_hidden("<p:sld show=\"false\" xmlns:p=\"x\">"));
    assert!(!is_hidden("<p:sld show=\"1\">"));
    assert!(!is_hidden("<p:sld show=\"true\">"));
    assert!(!is_hidden("<p:sld xmlns:p=\"x\"><p:cSld/></p:sld>"));
}

/// A presentation whose list order differs from its part names: slide 1
/// of the deck is `slide4.xml`, and so on.
const PRESENTATION: &str = "<?xml version=\"1.0\"?><p:presentation xmlns:p=\"p\" xmlns:r=\"r\">\
    <p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>\
    <p:sldIdLst><p:sldId id=\"256\" r:id=\"rId5\"/><p:sldId id=\"257\" r:id=\"rId2\"/>\
    <p:sldId id=\"258\" r:id=\"rId4\"/><p:sldId id=\"259\" r:id=\"rId3\"/></p:sldIdLst>\
    </p:presentation>";
const RELS: &str = "<?xml version=\"1.0\"?><Relationships xmlns=\"x\">\
    <Relationship Id=\"rId1\" Type=\"m\" Target=\"slideMasters/slideMaster1.xml\"/>\
    <Relationship Id=\"rId2\" Type=\"s\" Target=\"slides/slide1.xml\"/>\
    <Relationship Id=\"rId3\" Type=\"s\" Target=\"/ppt/slides/slide2.xml\"/>\
    <Relationship Id=\"rId4\" Type=\"s\" Target=\"./slides/../slides/slide3.xml\"/>\
    <Relationship Id=\"rId5\" Type=\"s\" Target=\"slides/slide4.xml\"/></Relationships>";

#[test]
fn deck_order_comes_from_the_slide_list_not_the_part_names() {
    assert_eq!(
        slide_parts(PRESENTATION, RELS).expect("resolves"),
        vec![
            "ppt/slides/slide4.xml",
            "ppt/slides/slide1.xml",
            "ppt/slides/slide3.xml",
            "ppt/slides/slide2.xml"
        ]
    );
}

fn deck(dir: &Path) -> PathBuf {
    let path = dir.join("deck.pptx");
    let mut zip = ZipWriter::new(std::fs::File::create(&path).expect("created"));
    let options = SimpleFileOptions::default();
    let mut part = |name: &str, text: &str| {
        zip.start_file(name, options).expect("started");
        zip.write_all(text.as_bytes()).expect("written");
    };
    part("ppt/presentation.xml", PRESENTATION);
    part("ppt/_rels/presentation.xml.rels", RELS);
    // Deck slide 2 is `slide1.xml`: the hidden one sits second in the deck
    // and first among the part names.
    part("ppt/slides/slide1.xml", "<p:sld xmlns:p=\"p\" show=\"0\"/>");
    part("ppt/slides/slide2.xml", "<p:sld xmlns:p=\"p\"/>");
    part("ppt/slides/slide3.xml", "<p:sld xmlns:p=\"p\" show=\"1\"/>");
    part("ppt/slides/slide4.xml", "<p:sld xmlns:p=\"p\"/>");
    zip.finish().expect("finished");
    path
}

#[test]
fn a_deck_read_whole_maps_its_three_pages_around_the_hidden_second_slide() {
    let dir = std::env::temp_dir().join(format!(
        "typeslides-reference-pages-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("made");
    let slides = read_slides(&deck(&dir)).expect("reads");
    std::fs::remove_dir_all(&dir).expect("removed");
    assert_eq!(slides.hidden, vec![false, true, false, false]);
    assert_eq!(slides.hidden_numbers(), vec![2]);
    assert_eq!(map_pages(&slides.hidden, 3), Ok(vec![1, 3, 4]));
}

#[test]
fn a_shown_slide_keeps_every_attribute_but_show() {
    assert_eq!(
        show_slide(
            "<?xml version=\"1.0\"?><p:sld xmlns:p=\"x\" show=\"0\" name='a'><p:cSld/></p:sld>"
        ),
        "<?xml version=\"1.0\"?><p:sld xmlns:p=\"x\" name='a'><p:cSld/></p:sld>"
    );
    assert_eq!(
        show_slide("<p:sld show=\"false\"><p:cSld show=\"0\"/></p:sld>"),
        "<p:sld><p:cSld show=\"0\"/></p:sld>"
    );
    assert_eq!(
        show_slide("<p:sld xmlns:p=\"x\"/>"),
        "<p:sld xmlns:p=\"x\"/>"
    );
}

#[test]
fn a_shown_copy_hides_no_slide_and_keeps_the_other_parts() {
    let dir = std::env::temp_dir().join(format!(
        "typeslides-reference-shown-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("made");
    let copy = dir.join("shown.pptx");
    write_copy(
        &deck(&dir),
        &copy,
        CopyEdits {
            show_slides: true,
            freeze_clock: false,
        },
    )
    .expect("copied");
    let slides = read_slides(&copy).expect("reads");
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&copy).expect("opened")).expect("zip");
    let mut presentation = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("ppt/presentation.xml").expect("part"),
        &mut presentation,
    )
    .expect("read");
    std::fs::remove_dir_all(&dir).expect("removed");
    assert_eq!(slides.hidden, vec![false; 4]);
    assert_eq!(presentation, PRESENTATION);
}

const FIELD: &str = "<a:p><a:fld id=\"{1}\" type=\"datetime9\"><a:rPr lang=\"en-US\" smtClean=\"0\"/>\
    <a:pPr><a:tabLst><a:tab pos=\"1\"/></a:tabLst></a:pPr><a:t>2011-12-19 10:20:04 AM</a:t></a:fld>\
    <a:fld id=\"{2}\" type=\"slidenum\"><a:t>1</a:t></a:fld>\
    <a:fld id=\"{3}\" type=\"datetime1\"><a:rPr><a:solidFill/></a:rPr><a:t/></a:fld></a:p>";

#[test]
fn a_frozen_clock_leaves_a_run_with_the_stored_text_and_other_fields_alone() {
    assert_eq!(
        freeze_clock(FIELD),
        "<a:p><a:r><a:rPr lang=\"en-US\" smtClean=\"0\"/><a:t>2011-12-19 10:20:04 AM</a:t></a:r>\
         <a:fld id=\"{2}\" type=\"slidenum\"><a:t>1</a:t></a:fld>\
         <a:r><a:rPr><a:solidFill/></a:rPr><a:t></a:t></a:r></a:p>"
    );
    assert_eq!(freeze_clock("<a:p><a:r/></a:p>"), "<a:p><a:r/></a:p>");
}

#[test]
fn the_clock_fields_of_a_deck_are_read_in_deck_order() {
    let dir = std::env::temp_dir().join(format!(
        "typeslides-reference-clock-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("made");
    let path = dir.join("clock.pptx");
    let mut zip = ZipWriter::new(std::fs::File::create(&path).expect("created"));
    let options = SimpleFileOptions::default();
    let mut part = |name: &str, text: &str| {
        zip.start_file(name, options).expect("started");
        zip.write_all(text.as_bytes()).expect("written");
    };
    part("ppt/presentation.xml", PRESENTATION);
    part("ppt/_rels/presentation.xml.rels", RELS);
    part("ppt/slides/slide1.xml", "<p:sld xmlns:p=\"p\"/>");
    part("ppt/slides/slide2.xml", FIELD);
    part("ppt/slides/slide3.xml", "<p:sld xmlns:p=\"p\"/>");
    part("ppt/slides/slide4.xml", "<p:sld xmlns:p=\"p\"/>");
    zip.finish().expect("finished");
    let fields = clock_fields(&path).expect("reads");
    std::fs::remove_dir_all(&dir).expect("removed");
    assert_eq!(
        fields,
        vec!["datetime9 2011-12-19 10:20:04 AM", "datetime1 "]
    );
}
