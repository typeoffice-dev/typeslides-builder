//! The measurer a build lays out with measures what the drawer draws:
//! the run shaped, so a kerned pair is measured at the width it is drawn
//! at and a placed line's characters stand where they are drawn.
//!
//! The face is the bundled DejaVu Sans, whose `kern` table closes `A`
//! and `V` by 131 of its 2048 units.

use crate::common;

use std::sync::Arc;

use typecore_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
use typecore_font::{
    FontFace, FontStyle, Kinsoku, SetFont, ShapeOptions, TextMeasurer, font_set_measurer,
    glyph_advance_px, shape, shaped_advance_px, snap_advance_px,
};
use typecore_text::body::{FRAME_ROUNDING_PX, MeasureConstraint, MeasureContext, TextRequest};
use typecore_text::{BlockAnchor, BlockBox, column_holding, line_glyphs, place_paragraphs};
use typecore_units::{HundredthPt, Pt};

const SIZE_PT: f64 = 18.0;

fn dejavu() -> Arc<Vec<u8>> {
    Arc::new(common::font("DejaVuSans.ttf"))
}

/// A run in DejaVu Sans that asks for kerning from 12 pt, which the
/// 18 pt text reaches.
fn kerned_run() -> RunProperties {
    RunProperties {
        font_family: Some("DejaVu Sans".to_owned()),
        font_size: Some(Pt::new(SIZE_PT)),
        kern: Some(HundredthPt::new(1200)),
        ..RunProperties::default()
    }
}

fn px(face: &FontFace, units: i64) -> f64 {
    units as f64 * SIZE_PT * (96.0 / 72.0) / f64::from(face.units_per_em())
}

/// The pair `AV`, kerned by the run, measures at the shaped width the
/// drawer steps by, which is narrower than the two `hmtx` advances.
#[test]
fn a_kerned_pair_measures_at_the_width_it_is_drawn_at() {
    let bytes = dejavu();
    let face = FontFace::from_shared(Arc::clone(&bytes), 0).expect("parses");
    let kerned = ShapeOptions {
        kern: true,
        ..ShapeOptions::default()
    };
    let drawn = shaped_advance_px(&face, "AV", kerned, SIZE_PT);
    let unkerned = shaped_advance_px(&face, "AV", ShapeOptions::default(), SIZE_PT);
    assert!(
        unkerned - drawn > 1.0,
        "the premise: DejaVu kerns AV ({drawn} against {unkerned})"
    );
    let measurer = font_set_measurer(&[SetFont {
        bytes,
        family: Some("DejaVu Sans".to_owned()),
    }])
    .expect("the face measures");
    let measured =
        measurer.measure_run_width("AV", SIZE_PT, FontStyle::default(), &kerned_run(), None);
    assert!(
        (measured - drawn).abs() < 1e-9,
        "measured {measured}, drawn {drawn}"
    );
    // A run that asks for no kerning measures unkerned, as it is drawn.
    let plain = RunProperties {
        kern: None,
        ..kerned_run()
    };
    let measured = measurer.measure_run_width("AV", SIZE_PT, FontStyle::default(), &plain, None);
    assert!((measured - unkerned).abs() < 1e-9);
}

/// In a placed line the `V` of a kerned `AV` starts where the drawer
/// puts it: after `A`'s kerned advance, not its `hmtx` one.
#[test]
fn a_placed_lines_kerned_character_starts_where_it_is_drawn() {
    let bytes = dejavu();
    let face = FontFace::from_shared(Arc::clone(&bytes), 0).expect("parses");
    let measurer = font_set_measurer(&[SetFont {
        bytes,
        family: Some("DejaVu Sans".to_owned()),
    }])
    .expect("the face measures");
    let paragraphs = [Paragraph {
        runs: vec![TextRun {
            text: "AVA".to_owned(),
            properties: kerned_run(),
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }];
    let placed = place_paragraphs(
        &paragraphs,
        BlockBox {
            width: 2000.0,
            height: 400.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
            spc_first_last_para: false,
            face_lines: false,
        },
        SIZE_PT,
        true,
        0.0,
        1.0,
        false,
        &Kinsoku::default(),
        &measurer,
    );
    let glyphs = line_glyphs(&paragraphs[0], &placed[0].line, SIZE_PT, 1.0, &measurer);
    let shaped = shape(
        &face,
        "AVA",
        ShapeOptions {
            kern: true,
            ..ShapeOptions::default()
        },
    );
    let pen: Vec<f64> = shaped
        .iter()
        .scan(0.0, |x, glyph| {
            let at = *x;
            *x += glyph_advance_px(glyph, px(&face, 1));
            Some(at)
        })
        .collect();
    assert_eq!(glyphs.len(), 3);
    for ((glyph, drawn), shaped) in glyphs.iter().zip(&pen).zip(&shaped) {
        assert!(
            (glyph.x - drawn).abs() < 1e-9,
            "character {} placed at {}, drawn at {drawn}",
            glyph.offset,
            glyph.x
        );
        // The character names the shaped glyph and its kerned advance.
        let named = glyph
            .drawn
            .as_ref()
            .expect("a shaping measurer names the glyph");
        assert!(named.face.same_face(&face));
        assert_eq!(named.glyphs.len(), 1);
        assert_eq!(named.glyphs[0].id, shaped.glyph.0);
        assert!((named.glyphs[0].advance - glyph_advance_px(shaped, px(&face, 1))).abs() < 1e-9);
    }
}

/// A measurer that does not shape places characters and names no glyph.
#[test]
fn a_measurer_that_does_not_shape_names_no_glyph() {
    let paragraphs = [Paragraph {
        runs: vec![TextRun {
            text: "AV".to_owned(),
            properties: kerned_run(),
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }];
    let measurer = typecore_font::HeuristicTextMeasurer;
    let placed = place_paragraphs(
        &paragraphs,
        BlockBox {
            width: 2000.0,
            height: 400.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
            spc_first_last_para: false,
            face_lines: false,
        },
        SIZE_PT,
        true,
        0.0,
        1.0,
        false,
        &Kinsoku::default(),
        &measurer,
    );
    let glyphs = line_glyphs(&paragraphs[0], &placed[0].line, SIZE_PT, 1.0, &measurer);
    assert_eq!(glyphs.len(), 2);
    assert!(glyphs.iter().all(|g| g.drawn.is_none() && g.advance > 0.0));
}

/// The advances a line's characters take from one run: a ligature's
/// f and i each take their own glyph's advance, because Latin text is
/// shaped without its optional ligatures as PowerPoint draws it; a
/// combining mark advances nothing, and the advances sum to the run's
/// width.
#[test]
fn a_latin_pair_keeps_its_own_advances_and_a_mark_advances_nothing() {
    let bytes = dejavu();
    let face = FontFace::from_shared(Arc::clone(&bytes), 0).expect("parses");
    let pair = shape(&face, "fi", ShapeOptions::default());
    assert_eq!(pair.len(), 2, "f and i stay two glyphs");
    let measurer = font_set_measurer(&[SetFont {
        bytes,
        family: Some("DejaVu Sans".to_owned()),
    }])
    .expect("the face measures");
    let plain = RunProperties {
        kern: None,
        ..kerned_run()
    };
    let text = "fie\u{0301}x";
    let advances = measurer.measure_run_advances(text, SIZE_PT, FontStyle::default(), &plain, None);
    assert_eq!(advances.len(), text.chars().count());
    let f = snap_advance_px(px(&face, i64::from(pair[0].x_advance)));
    let i = snap_advance_px(px(&face, i64::from(pair[1].x_advance)));
    assert!((advances[0] - f).abs() < 1e-9, "{advances:?}");
    assert!((advances[1] - i).abs() < 1e-9, "{advances:?}");
    assert!(advances[2] > 0.0, "{advances:?}");
    assert!(advances[3].abs() < 1e-9, "the mark: {advances:?}");
    let width = measurer.measure_run_width(text, SIZE_PT, FontStyle::default(), &plain, None);
    assert!((advances.iter().sum::<f64>() - width).abs() < 1e-9);
}

/// Words that never wrap need their own width, a kerned line's off the advance grid, where
/// words that may wrap need the column on the grid holding them (PowerPoint 16.114,
/// `testing/powerpoint-probes/autofit`, `nowrap`; the `autofit_need_probe` trials lay the
/// readings out in Calibri).
#[test]
fn words_that_never_wrap_need_their_own_width() {
    let bytes = dejavu();
    let face = FontFace::from_shared(Arc::clone(&bytes), 0).expect("parses");
    let kerned = ShapeOptions {
        kern: true,
        ..ShapeOptions::default()
    };
    let width = shaped_advance_px(&face, "AVAV", kerned, SIZE_PT);
    assert!(
        column_holding(width) - width > 0.01,
        "the premise: {width} px is off the grid"
    );
    let measurer = font_set_measurer(&[SetFont {
        bytes,
        family: Some("DejaVu Sans".to_owned()),
    }])
    .expect("the face measures");
    let mut ctx = MeasureContext::new(Box::new(measurer), Kinsoku::default());
    let paragraph = Paragraph {
        runs: vec![TextRun {
            text: "AVAV".to_owned(),
            properties: kerned_run(),
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    };
    let mut request = TextRequest::new(vec![paragraph], Pt::new(SIZE_PT));
    request.wrap = false;
    let never = ctx
        .measure_text(&request, MeasureConstraint::default())
        .width;
    assert!(
        (never - FRAME_ROUNDING_PX - width).abs() < 1e-9,
        "{never} against {width}"
    );
    request.wrap = true;
    let may = ctx
        .measure_text(&request, MeasureConstraint::default())
        .width;
    assert!(
        (may - FRAME_ROUNDING_PX - column_holding(width)).abs() < 1e-9,
        "{may} against {}",
        column_holding(width)
    );
}
