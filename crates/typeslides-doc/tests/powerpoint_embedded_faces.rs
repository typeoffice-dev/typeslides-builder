//! A deck PowerPoint saved with its faces embedded reads back with those faces: the parts are
//! MicroType Express compressed subsets PowerPoint wrote itself
//! (`testing/fixtures/embedded-fonts`).

use crate::common;

use std::path::Path;

use common::app_fonts;
use typecore_doc::Files;
use typecore_font::embedded::embedded_face_bytes;
use typecore_model::relationship::{RelKind, RelTarget};
use typeslides_doc::text_resolver;
use typeslides_model::deck::Deck;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/fixtures/embedded-fonts")
            .join(name),
    )
    .expect("the fixture reads")
}

#[test]
fn powerpoints_compressed_subsets_decode_and_draw_their_family() {
    let package = typeslides_pptx::read(&fixture("powerpoint-stix-used.pptx")).unwrap();
    let deck = typeslides_pptx::disassemble(&package).unwrap().deck;
    assert_eq!(deck.presentation.embed_true_type_fonts, Some(true));
    assert_eq!(deck.presentation.save_subset_fonts, Some(true));
    let list = deck.presentation.embedded_font_lst.as_deref().unwrap();
    assert_eq!(list.embedded_font.len(), 1);
    let fonts: Vec<(String, Vec<u8>)> = deck
        .presentation_rels
        .iter()
        .filter(|r| r.kind == RelKind::Font)
        .map(|r| {
            let RelTarget::Asset(path) = &r.target else {
                panic!("a font part")
            };
            (path.clone(), deck.assets.load(path).unwrap().to_vec())
        })
        .collect();
    assert_eq!(fonts.len(), 4);
    for (path, part) in &fonts {
        // Compressed (0x4) and a subset (0x1).
        assert_eq!(
            u32::from_le_bytes(part[12..16].try_into().unwrap()),
            0x5,
            "{path}"
        );
        let sfnt = embedded_face_bytes(part, path).expect("the compressed part decodes");
        let face = ttf_parser::Face::parse(&sfnt, 0).expect("the face parses");
        // The subset keeps every glyph ID and maps the deck's characters.
        for c in "Embed WWW iii Bold".chars().filter(|c| *c != ' ') {
            let glyph = face.glyph_index(c).unwrap_or_else(|| panic!("{path}: {c}"));
            assert!(face.glyph_bounding_box(glyph).is_some(), "{path}: {c}");
        }
        assert!(
            face.glyph_index('Ж').is_none(),
            "{path}: a character the deck does not use"
        );
    }
    let resolver = text_resolver(&deck, &Files::new(), &app_fonts()).unwrap();
    assert!(resolver.resolve("STIX Two Text").is_some());
}

/// The embedded faces of the PowerPoint-saved fixture `name`: each part's path and bytes.
fn parts(name: &str) -> (Deck, Vec<(String, Vec<u8>)>) {
    let package = typeslides_pptx::read(&fixture(name)).unwrap();
    let deck = typeslides_pptx::disassemble(&package).unwrap().deck;
    let parts = deck
        .presentation_rels
        .iter()
        .filter(|r| r.kind == RelKind::Font)
        .map(|r| {
            let RelTarget::Asset(path) = &r.target else {
                panic!("a font part")
            };
            (path.clone(), deck.assets.load(path).unwrap().to_vec())
        })
        .collect();
    (deck, parts)
}

/// PowerPoint embedded Crimson Text's four faces for text in all four slots, each a compressed
/// subset (`testing/powerpoint-probes/embedded-fonts`, `crimson-styles-used`).
#[test]
fn powerpoints_four_crimson_faces_decode() {
    let (deck, parts) = parts("powerpoint-crimson-styles-used.pptx");
    assert_eq!(parts.len(), 4);
    for (path, part) in &parts {
        let sfnt = embedded_face_bytes(part, path).expect("the part decodes");
        let face = ttf_parser::Face::parse(&sfnt, 0).unwrap();
        for c in "RegularBoldItalicBoth".chars() {
            assert!(face.glyph_index(c).is_some(), "{path}: {c}");
        }
    }
    let resolver = text_resolver(&deck, &Files::new(), &app_fonts()).unwrap();
    assert!(resolver.resolve("Crimson Text").is_some());
}

/// PowerPoint's Gowun Dodum subset keeps the deck's Hangul and the date characters it adds to
/// a Hangul face, and states charset 129 (written -127).
#[test]
fn powerpoints_hangul_subset_decodes_with_its_date_characters() {
    let (deck, parts) = parts("powerpoint-gowun-used.pptx");
    let entry = &deck
        .presentation
        .embedded_font_lst
        .as_deref()
        .unwrap()
        .embedded_font[0];
    assert_eq!(entry.font.as_deref().and_then(|f| f.charset), Some(-127));
    let [(path, part)] = parts.as_slice() else {
        panic!("one part")
    };
    let sfnt = embedded_face_bytes(part, path).expect("the part decodes");
    let face = ttf_parser::Face::parse(&sfnt, 0).unwrap();
    for c in "한글임베드가나다년월일요화수목금토오전후".chars() {
        assert!(face.glyph_index(c).is_some(), "{c}");
    }
    assert!(
        face.glyph_index('뷁').is_none(),
        "a syllable neither the deck nor the date words use"
    );
}
