//! Lines holding an equation set in Cambria Math against where PowerPoint put their
//! baselines.
//!
//! Every figure here was measured in PowerPoint 16.113 for Mac, in PDF exports of
//! top-anchored boxes with no inset: three lines of Calibri `H`, the equation twice and
//! then `Hx`, each baseline read in whole points below the block's top. The equation's box
//! comes from [`MathMeasurer`] and the line it asks for from [`AtomicLine::of`], the path a
//! laid-out text body takes. The harness that finds Cambria and ignores a trial where it is
//! absent is `cambria-trials`.

use std::sync::Arc;

use typecore_cambria_trials::{Check, Failed, frac, math_index, matrix, o_math, r, sup};
use typecore_font::text_measurer::{HeuristicTextMeasurer, TextMeasurer};
use typecore_font::text_model::RunProperties;
use typecore_math::inline_omml;
use typecore_math::typeset::MathFontSource;
use typecore_text::text_block::first_baseline_offset_pt;
use typecore_text::{AtomicLine, EquationFace, MathMeasurer, baseline_on_whole_point_pt};

mod scripts_and_radicals;
mod sweeps;
use scripts_and_radicals::*;
use sweeps::*;

/// Cambria Math out of the collection `bytes`.
fn equation_face(bytes: &[u8]) -> EquationFace<'static> {
    EquationFace::of(
        MathFontSource::probe(Arc::new(bytes.to_vec()), math_index(bytes))
            .expect("Cambria Math carries a MATH table"),
    )
}

/// The measurer a laid-out body asks, its equations set in `face`.
fn measurer<'a>(face: &'a EquationFace<'a>) -> MathMeasurer<'a> {
    MathMeasurer::new(Box::new(HeuristicTextMeasurer), face)
}

/// The baselines of a box of three lines, `H` and `body` twice and then `Hx`, at `size`,
/// below the block's top, as the product's line boxes put them.
fn equation_line_baselines(m: &dyn TextMeasurer, body: &str, size: f64) -> [f64; 3] {
    mixed_line_baselines(m, body, size, size)
}

/// The same box with the text at `text` pt and the equation at `size`.
fn mixed_line_baselines(m: &dyn TextMeasurer, body: &str, text: f64, size: f64) -> [f64; 3] {
    // An equation beside text is set inline, as the paragraph builder writes it.
    let props = RunProperties {
        math: Some(inline_omml(&o_math(body))),
        ..RunProperties::default()
    };
    let line = AtomicLine::of(&[(String::new(), props)], size, 1.0, m);
    // Calibri's share of the single line above its baseline.
    let calibri = 1.2 * 1950.0 / 2500.0;
    let pitch = 1.2 * text;
    let (above, below) = line.line_box_pt(pitch, text, calibri);
    let alone = first_baseline_offset_pt(text, line.ascender_ratio(calibri), 1.0, false);
    let first = line.first_offset_pt(alone, pitch, text, calibri);
    let (text_above, _) = AtomicLine::default().line_box_pt(pitch, text, calibri);
    [
        baseline_on_whole_point_pt(first),
        baseline_on_whole_point_pt(first + below + above),
        baseline_on_whole_point_pt(first + below + above + below + text_above),
    ]
}

/// The equation sizes of the sweeps: 14 to 31 pt in half points.
fn sweep_sizes() -> impl Iterator<Item = f64> {
    (0..35).map(|i| 14.0 + 0.5 * f64::from(i))
}

/// The misses of one sweep of boxes, Calibri `H` at 20 pt and `body` at each of
/// [`sweep_sizes`] twice and then `Hx`, against PowerPoint's three baselines in whole
/// points below the block's top.
fn sweep_misses(m: &dyn TextMeasurer, body: &str, drawn: &[[u16; 3]; 35]) -> Vec<String> {
    let mut misses = Vec::new();
    for (size, theirs) in sweep_sizes().zip(drawn) {
        let ours = mixed_line_baselines(m, body, 20.0, size);
        for (o, t) in ours.iter().zip(theirs) {
            if (o - f64::from(*t)).abs() > 1e-9 {
                misses.push(format!("{body} at {size} pt: {ours:?}, drawn {theirs:?}"));
            }
        }
    }
    misses
}

fn main() {
    let checks: Vec<Check> = vec![
        (
            "a_line_whose_script_sets_its_top_keeps_the_scripts_room",
            a_line_whose_script_sets_its_top_keeps_the_scripts_room,
        ),
        (
            "a_line_holding_a_radical_steps_by_the_smaller_share_below",
            a_line_holding_a_radical_steps_by_the_smaller_share_below,
        ),
        (
            "a_line_holding_a_fraction_a_matrix_or_a_radical_sits_where_powerpoint_sets_it",
            a_line_holding_a_fraction_a_matrix_or_a_radical_sits_where_powerpoint_sets_it,
        ),
        (
            "an_equation_larger_than_its_text_steps_its_line_as_text_of_its_size",
            an_equation_larger_than_its_text_steps_its_line_as_text_of_its_size,
        ),
        (
            "a_line_whose_equation_reaches_below_the_text_takes_the_deep_share_above",
            a_line_whose_equation_reaches_below_the_text_takes_the_deep_share_above,
        ),
        (
            "a_line_whose_nary_limit_sets_its_top_takes_the_limits_reach",
            a_line_whose_nary_limit_sets_its_top_takes_the_limits_reach,
        ),
    ];
    typecore_cambria_trials::run(checks);
}
