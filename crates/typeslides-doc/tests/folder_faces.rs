//! A font the author puts in the deck folder's `fonts/` measures the text set in its
//! typeface, after the deck's embedded faces and before the app font set.

use crate::common;

use common::{
    eot, files, first_width, fixture_face, font_deck, font_deck_of, lay_out_in_app_fonts, test_face,
};
use typecore_doc::Files;
use typecore_doc::{UnreadFace, UnreadReason};
use typeslides_doc::DeckModel;

const TYPEFACE: &str = "Typecore Test";
const FOLDER_FACE: &str = "fonts/TypecoreTest-Regular.ttf";
const EMBEDDED_PART: &str = "fonts/brand.fntdata";

/// The width of the deck's text box with `deck_files` beside the deck.
fn width(typeface: &str, deck_files: &Files) -> i64 {
    first_width(&lay_out_in_app_fonts(
        &font_deck(typeface, None),
        deck_files,
    ))
}

#[test]
fn a_font_in_the_deck_folder_measures_the_text_set_in_its_typeface() {
    let in_folder = lay_out_in_app_fonts(
        &font_deck(TYPEFACE, None),
        &files([(FOLDER_FACE, test_face())]),
    );
    let embedded = lay_out_in_app_fonts(
        &font_deck(TYPEFACE, Some(EMBEDDED_PART)),
        &files([(EMBEDDED_PART, eot(&test_face()))]),
    );
    let neither = width(TYPEFACE, &Files::new());
    let in_folder_model = DeckModel::of(&in_folder);
    assert!(in_folder_model.layout.unread_faces.is_empty());
    assert_eq!(
        first_width(&in_folder),
        first_width(&embedded),
        "the folder's face measures the words as the same face embedded does"
    );
    assert_ne!(
        first_width(&in_folder),
        neither,
        "the folder's face and the app font set's face measure the words apart"
    );
}

#[test]
fn a_ttf_otf_or_ttc_under_fonts_is_a_face_whatever_the_case_of_its_extension() {
    let collection = fixture_face("TypecoreTest.ttc");
    let open_type = fixture_face("TypecoreTest-FallbackC.otf");
    let cases = [
        ("fonts/a.ttf", test_face(), TYPEFACE),
        ("fonts/A.TTF", test_face(), TYPEFACE),
        ("fonts/nested/b.ttc", collection, TYPEFACE),
        ("fonts/c.OTF", open_type, "Typecore Test Fallback C"),
    ];
    for (path, bytes, typeface) in cases {
        let bare = width(typeface, &Files::new());
        let supplied = lay_out_in_app_fonts(&font_deck(typeface, None), &files([(path, bytes)]));
        let supplied_model = DeckModel::of(&supplied);
        assert!(supplied_model.layout.unread_faces.is_empty(), "{path}");
        assert_ne!(first_width(&supplied), bare, "{path} is read as a face");
    }
}

#[test]
fn a_file_outside_fonts_or_with_another_extension_is_not_read() {
    let bare = width(TYPEFACE, &Files::new());
    for path in [
        "TypecoreTest-Regular.ttf",
        "assets/TypecoreTest-Regular.ttf",
        "myfonts/TypecoreTest-Regular.ttf",
        "fonts/TypecoreTest-Regular.ttf.txt",
        "fonts/TypecoreTest-Regular.woff2",
    ] {
        let built = lay_out_in_app_fonts(&font_deck(TYPEFACE, None), &files([(path, test_face())]));
        let deck_model = DeckModel::of(&built);
        assert_eq!(
            first_width(&built),
            bare,
            "{path} is not a face of the deck"
        );
        assert!(deck_model.layout.unread_faces.is_empty(), "{path}");
    }
}

/// `fixture_face("TypecoreTest.ttc")` with the second face's offset moved past the end
/// of the file: the first face parses and the collection does not.
fn collection_with_a_bad_second_face() -> Vec<u8> {
    let mut bytes = fixture_face("TypecoreTest.ttc");
    bytes[16..20].copy_from_slice(&0xFFFF_FFF0_u32.to_be_bytes());
    bytes
}

#[test]
fn a_file_under_fonts_that_is_not_a_font_is_reported_and_the_layout_goes_on() {
    let bare = width(TYPEFACE, &Files::new());
    let broken = |path: &str, bytes: Vec<u8>| {
        let built = lay_out_in_app_fonts(
            &font_deck(TYPEFACE, None),
            &files([(path, bytes), (FOLDER_FACE, test_face())]),
        );
        let deck_model = DeckModel::of(&built);
        (deck_model.layout.unread_faces.clone(), first_width(&built))
    };
    let unread = |path: &str| {
        vec![UnreadFace {
            typeface: None,
            source: path.to_owned(),
            reason: UnreadReason::NotAFont,
        }]
    };
    for (path, bytes) in [
        ("fonts/broken.ttf", b"not a font".to_vec()),
        ("fonts/empty.otf", Vec::new()),
        ("fonts/short.ttc", b"ttcf\0\x01\0\0\0\0\0\x05".to_vec()),
        ("fonts/none.ttc", b"ttcf\0\x01\0\0\0\0\0\0".to_vec()),
        ("fonts/split.ttc", collection_with_a_bad_second_face()),
    ] {
        let (reported, measured) = broken(path, bytes);
        assert_eq!(reported, unread(path), "{path}");
        assert_ne!(
            measured, bare,
            "{path} does not stop the folder's good face being read"
        );
    }
}

/// The fixture face with the advance of its one letter, `A`, doubled: the same family,
/// weight and style, and a different width. The face has one horizontal metric, which
/// both of its glyphs share.
fn widened_face() -> Vec<u8> {
    let mut bytes = test_face();
    let tables = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
    let record = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&at| &bytes[at..at + 4] == b"hmtx")
        .expect("the fixture face has an hmtx table");
    let offset = u32::from_be_bytes([
        bytes[record + 8],
        bytes[record + 9],
        bytes[record + 10],
        bytes[record + 11],
    ]) as usize;
    let advance = u16::from_be_bytes([bytes[offset], bytes[offset + 1]]);
    bytes[offset..offset + 2].copy_from_slice(&(advance * 2).to_be_bytes());
    bytes
}

#[test]
fn an_embedded_face_wins_over_a_folder_face_of_the_same_typeface() {
    let laid = |embedded_part: Option<&str>, deck_files: &Files| {
        first_width(&lay_out_in_app_fonts(
            &font_deck_of("AAAA", TYPEFACE, embedded_part),
            deck_files,
        ))
    };
    let embedded_only = laid(
        Some(EMBEDDED_PART),
        &files([(EMBEDDED_PART, eot(&widened_face()))]),
    );
    let both = laid(
        Some(EMBEDDED_PART),
        &files([
            (EMBEDDED_PART, eot(&widened_face())),
            (FOLDER_FACE, test_face()),
        ]),
    );
    let folder_only = laid(None, &files([(FOLDER_FACE, test_face())]));
    assert!(
        embedded_only > folder_only,
        "the two faces measure the words apart"
    );
    assert_eq!(
        both, embedded_only,
        "the exported PPTX carries the embedded face only, so it is the one measured"
    );
}
