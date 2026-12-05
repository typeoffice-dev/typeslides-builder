//! The equations PowerPoint wrote into SlideGlance 1's math decks, read through the model
//! and the text crate and measured by the equation measurer.
//!
//! The decks are in `testing/corpus/decks/first-product` (provenance in
//! `testing/corpus/sources.json`): `math.pptx` one Office Math structure or setting per
//! slide, `math-wrap.pptx` long equations at several widths and lines broken by hand, and
//! `math-settings.pptx` an `m:mathPr` written into each equation, which PowerPoint 16.113
//! for Mac draws as nothing at all.

use std::collections::BTreeSet;
use std::path::Path;

use typecore_font::text_measurer::{HeuristicTextMeasurer, TextMeasurer};
use typecore_font::text_model::TextRun;
use typecore_math::drawn_by_powerpoint;
use typecore_math::typeset::MathFontSource;
use typecore_text::{EquationFace, MathMeasurer, math_markup};
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_text::applied::shape_text_body;

/// Every run of every text box of `deck`'s slides, by slide number.
fn runs(deck: &str) -> Vec<(usize, TextRun)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/first-product")
        .join(deck);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let package = typeslides_pptx::read(&bytes).unwrap_or_else(|e| panic!("{deck}: {e:?}"));
    let deck_model = typeslides_pptx::disassemble(&package)
        .unwrap_or_else(|e| panic!("{deck}: {e:?}"))
        .deck;
    let mut out = Vec::new();
    for s in 0..deck_model.slides.len() {
        let scope = Scope::slide(&deck_model, s).unwrap_or_else(|e| panic!("{e:?}"));
        let Some(tree) = deck_model.slides[s]
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        else {
            continue;
        };
        for entry in &tree.choice {
            let p::GroupShapeChoiceChoice::Sp(shape) = entry else {
                continue;
            };
            let body = shape_text_body(&scope, shape).unwrap_or_else(|e| panic!("{e}"));
            for para in body.into_iter().flat_map(|b| b.paragraphs) {
                out.extend(para.runs.into_iter().map(|run| (s + 1, run)));
            }
        }
    }
    out
}

/// An equation's slide, the start of its markup, and its width and height in pixels where
/// it measures to a box.
type Measured = (usize, String, Option<(f64, f64)>);

/// The equations among `runs`, each with the box it measures to at its size (18 pt where
/// it states none), in pixels.
fn boxes(runs: &[(usize, TextRun)]) -> Vec<Measured> {
    let face = EquationFace::of(MathFontSource::bundled());
    let m = MathMeasurer::new(Box::new(HeuristicTextMeasurer), &face);
    runs.iter()
        .filter_map(|(slide, run)| {
            let markup = math_markup(&run.properties)?;
            let size = run.properties.font_size.map_or(18.0, |s| s.raw());
            let own = m.atomic_run_box(&run.properties, size);
            Some((
                *slide,
                markup.chars().take(120).collect(),
                own.map(|b| (b.advance, b.height())),
            ))
        })
        .collect()
}

fn assert_every_equation_takes_room(deck: &str, slides: usize) {
    let found = boxes(&runs(deck));
    let empty: Vec<_> = found
        .iter()
        .filter(|(_, _, own)| !own.is_some_and(|(w, h)| w > 0.0 && h > 0.0))
        .collect();
    assert!(
        empty.is_empty(),
        "{deck}: equations that take no room: {empty:#?}"
    );
    let covered: BTreeSet<usize> = found.iter().map(|(s, _, _)| *s).collect();
    assert_eq!(
        covered.len(),
        slides,
        "{deck}: every slide holds an equation; found on {covered:?}"
    );
    println!("{deck}: {} equations measured", found.len());
}

#[test]
fn every_equation_of_the_structures_deck_takes_room() {
    assert_every_equation_takes_room("math.pptx", 16);
}

#[test]
fn every_equation_of_the_line_breaking_deck_takes_room() {
    assert_every_equation_takes_room("math-wrap.pptx", 12);
}

#[test]
fn an_equation_stating_document_defaults_draws_nothing_and_takes_no_room() {
    // Slides 1, 3 and 4 each hold one text box named `none`, whose equation states no
    // `m:mathPr`, beside the settings variants; every equation of slide 2 states one. The
    // runs that held a variant keep no markup and no fallback text, so only the three
    // `none` equations are measured.
    let equations = boxes(&runs("math-settings.pptx"));
    let slides: Vec<usize> = equations.iter().map(|(s, _, _)| *s).collect();
    assert_eq!(slides, [1, 3, 4], "{equations:#?}");
    for (slide, markup, own) in &equations {
        assert!(
            drawn_by_powerpoint(markup),
            "slide {slide}: an equation stating m:mathPr is still measured: {markup}"
        );
        assert!(own.is_some_and(|(w, _)| w > 0.0), "slide {slide}: {markup}");
    }
}
