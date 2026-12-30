//! The steps the letters of a slide's text advance by: eighths of a point in a shape, 200ths in a
//! chart and in the drawing of a diagram, as PowerPoint 16.114 for Mac set them in its PDF exports
//! (`publishing agreements` in 8 pt Arial reaches 76.51 pt from its first letter to its last on a
//! diagram's node, 77 on eighths).

use typecore_font::AdvanceGrid;
use typecore_model::held::Held;

use crate::Rendered;
use crate::render_slide;
use crate::slide::drawer_tests::diagram::{DRAWING, slide_with};
use crate::slide::drawer_tests::text::{Fonts, dejavu, para, render, runs, text_shape};
use crate::test_support::{with_columns, xml};

/// The words of the shape, of the chart and of the diagram's node.
const WORDS: &str = "Quarterly, Q1, 12";

/// How far the letters of [`WORDS`] in `drawn` advance, px, with the size they are drawn at.
fn advances(drawn: &Rendered) -> (Vec<f64>, f64) {
    let runs = runs(drawn);
    let run = runs.iter().find(|run| run.text() == WORDS);
    let run = run.expect("the words");
    let advances = run.glyphs().iter().map(|glyph| glyph.advance).collect();
    (advances, run.size())
}

/// How far the letters of [`WORDS`] advance on `grid` at `size` px, each by its face's own width.
fn set(grid: AdvanceGrid, size: f64) -> Vec<f64> {
    let face = dejavu();
    let em = f64::from(face.units_per_em());
    let own = |letter| f64::from(face.char_hor_advance(letter).expect("a letter")) / em;
    WORDS
        .chars()
        .map(|letter| grid.snap_px(own(letter) * size))
        .collect()
}

fn same(own: &[f64], other: &[f64]) -> bool {
    own.len() == other.len() && own.iter().zip(other).all(|(a, b)| (a - b).abs() < 1e-6)
}

#[test]
fn the_letters_of_a_shape_advance_by_eighths_of_a_point() {
    let drawn = render(text_shape("rect", "", &para(">", WORDS)));
    let (own, size) = advances(&drawn);
    assert!(same(&own, &set(AdvanceGrid::Eighths, size)), "{own:?}");
}

#[test]
fn the_letters_of_a_chart_advance_by_200ths_of_a_point() {
    let mut deck = with_columns(1, None, Vec::new());
    let mut chart = (*deck.charts[0]).clone();
    let title = format!(
        r#"<c:title xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:rPr lang="en-US" sz="1000" b="0"/><a:t>{WORDS}</a:t></a:r></a:p></c:rich></c:tx></c:title>"#
    );
    let drawn = chart.chart.chart.as_mut().expect("a chart");
    drawn.title = Some(Box::new(xml(&title)));
    deck.charts[0] = Held::new(chart);
    let drawn = render_slide(&deck, 0, &Fonts::new().options()).expect("a slide");
    let (own, size) = advances(&drawn);
    assert!(
        same(&own, &set(AdvanceGrid::TwoHundredths, size)),
        "{own:?}"
    );
    assert!(!same(&own, &set(AdvanceGrid::Eighths, size)), "{own:?}");
}

#[test]
fn the_letters_of_a_diagram_advance_by_200ths_of_a_point() {
    let fonts = Fonts::new();
    let words = DRAWING.replace("Text rectangle", WORDS);
    let drawn = slide_with(Some(&words), &fonts.options());
    let (own, size) = advances(&drawn);
    assert!(
        same(&own, &set(AdvanceGrid::TwoHundredths, size)),
        "{own:?}"
    );
    assert!(!same(&own, &set(AdvanceGrid::Eighths, size)), "{own:?}");
}
