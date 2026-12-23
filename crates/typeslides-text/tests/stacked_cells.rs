//! A stacked (`wordArtVert`) cell is the cell of the face its character is drawn in: an
//! East Asian character of a run naming a Latin and an East Asian family takes the East
//! Asian face's cell, and a space or a Latin letter of the same run the Latin face's.
//! CJK equality: Korean, Japanese, Simplified and Traditional Chinese runs are read alike.
//!
//! The faces are the app font set's Carlito (standing in for Calibri) and its four Noto
//! Sans CJK faces, whose cells differ from Carlito's.

use crate::common;

use std::sync::Arc;

use typecore_font::text_model::RunProperties;
use typecore_font::{
    BufferFontResolver, CjkPlatform, FontFace, FontMapping, FontReport, LastResortResolver,
    PairedTextMeasurer, ScriptFontContext, stacked_cell_of,
};
use typecore_text::drawn::stacked::cell_px;
use typecore_text::text_block::PX_PER_PT;
use typecore_units::Pt;

const SIZE_PT: f64 = 18.0;

fn face(name: &str) -> Arc<FontFace> {
    Arc::new(FontFace::from_shared(Arc::new(common::font(name)), 0).expect("the face parses"))
}

/// The cell `face` gives at [`SIZE_PT`], in px.
fn face_cell(face: &FontFace) -> f64 {
    stacked_cell_of(face).expect("the face has an extent").pitch * SIZE_PT * PX_PER_PT
}

#[test]
fn each_character_takes_the_cell_of_the_face_it_is_drawn_in() {
    let latin = face("Carlito-Regular.ttf");
    let latin_cell = face_cell(&latin);
    let cases = [
        (
            "ko-KR",
            '한',
            "NotoSansCJKkr-Regular.otf",
            "Noto Sans CJK KR",
        ),
        (
            "ja-JP",
            'か',
            "NotoSansCJKjp-Regular.otf",
            "Noto Sans CJK JP",
        ),
        (
            "zh-CN",
            '汉',
            "NotoSansCJKsc-Regular.otf",
            "Noto Sans CJK SC",
        ),
        (
            "zh-TW",
            '漢',
            "NotoSansCJKtc-Regular.otf",
            "Noto Sans CJK TC",
        ),
    ];
    for (lang, ch, file, family) in cases {
        let east_asian = face(file);
        let east_asian_cell = face_cell(&east_asian);
        assert!(
            (east_asian_cell - latin_cell).abs() > 1.0,
            "the premise: {family} and Carlito give cells {east_asian_cell} and {latin_cell}"
        );
        let mut buffer = BufferFontResolver::new();
        buffer.insert_arc("Calibri", Arc::clone(&latin));
        buffer.insert_arc(family, Arc::clone(&east_asian));
        let script_fonts = ScriptFontContext::empty();
        let mapping = FontMapping::new();
        let measurer =
            PairedTextMeasurer::new(&buffer, &script_fonts, &mapping, CjkPlatform::MacOs);
        let props = RunProperties {
            font_family: Some("Calibri".to_owned()),
            font_family_ea: Some(family.to_owned()),
            font_size: Some(Pt::new(SIZE_PT)),
            lang: Some(lang.to_owned()),
            ..RunProperties::default()
        };
        let cell = |text: &str| cell_px(&measurer, text, &props, SIZE_PT).pitch;
        let ideograph = cell(&ch.to_string());
        assert!(
            (ideograph - east_asian_cell).abs() < 1e-9,
            "{lang} {ch}: {ideograph}, {family} gives {east_asian_cell}"
        );
        for latin_text in [" ", "1", "A"] {
            let got = cell(latin_text);
            assert!(
                (got - latin_cell).abs() < 1e-9,
                "{lang} {latin_text:?}: {got}, Carlito gives {latin_cell}"
            );
        }
    }
}

/// A character the run's face lacks stands in the cell of the face that draws it: Hangul
/// in a run naming only Calibri (Carlito) is drawn by the chain's last-resort Korean face,
/// and takes that face's cell.
#[test]
fn a_character_drawn_by_a_fallback_face_takes_that_faces_cell() {
    let latin = face("Carlito-Regular.ttf");
    let korean = face("NotoSansCJKkr-Regular.otf");
    assert!(
        latin.glyph_index('한').is_none(),
        "the premise: Carlito lacks Hangul"
    );
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Calibri", Arc::clone(&latin));
    let resolver = LastResortResolver::new(
        buffer,
        vec![Arc::clone(&korean)],
        Arc::new(FontReport::new()),
    );
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::MacOs);
    let props = RunProperties {
        font_family: Some("Calibri".to_owned()),
        font_size: Some(Pt::new(SIZE_PT)),
        lang: Some("en-US".to_owned()),
        ..RunProperties::default()
    };
    let hangul = cell_px(&measurer, "한", &props, SIZE_PT).pitch;
    assert!(
        (hangul - face_cell(&korean)).abs() < 1e-9,
        "{hangul}, Noto Sans CJK KR gives {}, Carlito {}",
        face_cell(&korean),
        face_cell(&latin)
    );
}
