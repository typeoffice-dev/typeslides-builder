//! The transitions that cut the slides into pieces, at places worked out from their rules on a
//! slide of 16 by 9 (`crate::mosaic`, and the honeycomb of `crate::fitted`).

use crate::tests::{black_then_white, raster, share_of_b};
use crate::transition;

/// How white the points are at `ms` of the second in which `body` brings a white slide in after a
/// black one, or, with `leaving`, takes it away for a black one.
fn whites(body: &str, leaving: bool, ms: u32, points: &[(f64, f64)]) -> Vec<f64> {
    let (black, white, t) = black_then_white(body);
    let (a, b) = if leaving {
        (white, black)
    } else {
        (black, white)
    };
    let played = transition(&a, &b, &t, ms).expect("composes");
    played.frame.list.validate().expect("a valid list");
    assert_eq!(t.approximated(), !played.approximated.is_empty());
    let (pixels, w, h) = raster(&played);
    points
        .iter()
        .map(|&(x, y)| share_of_b(&pixels, w, x * f64::from(w), y * f64::from(h)))
        .collect()
}

fn near(found: &[f64], expected: &[f64]) {
    assert!(
        found
            .iter()
            .zip(expected)
            .all(|(f, e)| (f - e).abs() < 0.04),
        "{found:?} drawn, {expected:?} expected"
    );
}

#[test]
fn a_honeycomb_goes_and_comes_in_cells_through_black_and_is_reported() {
    let body = "<p14:honeycomb/>";
    assert!(black_then_white(body).2.approximated());
    let places: Vec<(f64, f64)> = (0..10).map(|k| (0.05 + 0.1 * f64::from(k), 0.5)).collect();
    near(&whites(body, true, 30, &places), &[1.0; 10]);
    let some = whites(body, true, 250, &places);
    assert!(
        some.iter().any(|&w| w > 0.9) && some.iter().any(|&w| w < 0.1),
        "{some:?}"
    );
    for leaving in [true, false] {
        near(&whites(body, leaving, 500, &places), &[0.0; 10]);
    }
    near(&whites(body, false, 990, &places), &[1.0; 10]);
}

#[test]
fn the_glitters_diamonds_turn_over_from_the_left_by_the_cells_draws() {
    let at = |ms, points: &[(f64, f64)]| whites(r#"<p14:glitter dir="l"/>"#, false, ms, points);
    let middles = |steps: &[(f64, f64)]| -> Vec<(f64, f64)> {
        steps.iter().map(|&(a, b)| (a / 60.0, b / 30.0)).collect()
    };
    near(
        &at(300, &middles(&[(5.0, 3.0), (10.0, 10.0)])),
        &[0.801, 0.0],
    );
    near(
        &at(
            500,
            &middles(&[
                (5.0, 3.0),
                (10.0, 10.0),
                (20.0, 14.0),
                (25.0, 15.0),
                (30.0, 16.0),
            ]),
        ),
        &[1.0, 0.779, 0.823, 0.691, 0.0],
    );
    near(
        &at(700, &middles(&[(40.0, 20.0), (45.0, 21.0)])),
        &[0.855, 1.0],
    );
}

#[test]
fn a_glitter_from_another_side_or_in_hexagons_is_reported() {
    for (body, approximated) in [
        ("<p14:glitter/>", false),
        (r#"<p14:glitter pattern="diamond" dir="l"/>"#, false),
        (r#"<p14:glitter pattern="hexagon"/>"#, true),
        (r#"<p14:glitter dir="u"/>"#, true),
    ] {
        assert_eq!(
            black_then_white(body).2.approximated(),
            approximated,
            "{body}"
        );
    }
    // From the right, the right side has turned over first.
    near(
        &whites(
            r#"<p14:glitter dir="r"/>"#,
            false,
            450,
            &[(1.0 / 60.0, 1.0 / 30.0), (59.0 / 60.0, 1.0 / 30.0)],
        ),
        &[0.0, 1.0],
    );
}

#[test]
fn the_vortexs_cells_swing_away_and_into_place_about_upright_lines() {
    let at = |leaving, ms, points: &[(f64, f64)]| {
        whites(r#"<p14:vortex dir="r"/>"#, leaving, ms, points)
    };
    // The outgoing slide's cells, darker the further they have turned.
    near(
        &at(
            true,
            250,
            &[(0.104, 0.767), (0.173, 0.594), (0.532, 0.473), (0.9, 0.5)],
        ),
        &[0.829, 0.83, 0.843, 1.0],
    );
    near(
        &at(
            true,
            320,
            &[
                (0.147, 0.581),
                (0.228, 0.371),
                (0.214, 0.237),
                (0.72, 0.871),
            ],
        ),
        &[0.566, 0.567, 0.59, 1.0],
    );
    // The incoming slide's come back about the same lines, the left ones last.
    near(
        &at(
            false,
            500,
            &[
                (0.728, 0.551),
                (0.399, 0.725),
                (0.649, 0.333),
                (0.941, 0.414),
            ],
        ),
        &[0.62, 0.683, 0.692, 0.838],
    );
    near(
        &at(
            false,
            680,
            &[(0.564, 0.098), (0.545, 0.414), (0.759, 0.781)],
        ),
        &[1.0; 3],
    );
    near(
        &at(false, 999, &[(0.0, 0.5), (0.5, 0.0), (0.99, 0.99)]),
        &[1.0; 3],
    );
}

#[test]
fn a_vortex_towards_another_side_is_reported() {
    for (body, approximated) in [
        (r#"<p14:vortex dir="r"/>"#, false),
        ("<p14:vortex/>", true),
        (r#"<p14:vortex dir="l"/>"#, true),
        (r#"<p14:vortex dir="d"/>"#, true),
    ] {
        assert_eq!(
            black_then_white(body).2.approximated(),
            approximated,
            "{body}"
        );
    }
}

#[test]
fn the_shreds_strips_draw_apart_before_a_camera_going_aside_and_fly_off() {
    let at = |leaving, ms, points: &[(f64, f64)]| {
        whites(
            r#"<p14:shred pattern="strip" dir="in"/>"#,
            leaving,
            ms,
            points,
        )
    };
    // The outgoing slide's: three places black shows at, then three on strips.
    near(
        &at(
            true,
            300,
            &[
                (0.7557, 0.7398),
                (0.8609, 0.7676),
                (0.4953, 0.2306),
                (0.1755, 0.8565),
                (0.912, 0.4843),
                (0.1234, 0.425),
            ],
        ),
        &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
    );
    near(
        &at(
            true,
            450,
            &[
                (0.4474, 0.8917),
                (0.538, 0.7806),
                (0.7693, 0.0898),
                (0.5318, 0.6472),
                (0.863, 0.6454),
                (0.3214, 0.6787),
            ],
        ),
        &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
    );
    near(
        &at(
            true,
            550,
            &[
                (0.612, 0.4213),
                (0.1286, 0.2583),
                (0.9047, 0.4065),
                (0.0516, 0.338),
                (0.5568, 0.6824),
                (0.9766, 0.625),
            ],
        ),
        &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
    );
    // The incoming one's come back from afar and close up.
    near(
        &at(
            false,
            650,
            &[
                (0.3734, 0.7139),
                (0.4276, 0.725),
                (0.1276, 0.3954),
                (0.3474, 0.8657),
                (0.0943, 0.4194),
                (0.8214, 0.8546),
            ],
        ),
        &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
    );
    near(
        &at(
            false,
            850,
            &[
                (0.1328, 0.7398),
                (0.0818, 0.3861),
                (0.538, 0.7194),
                (0.3214, 0.5546),
                (0.4839, 0.1435),
                (0.9682, 0.2824),
            ],
        ),
        &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
    );
    near(
        &at(false, 999, &[(0.01, 0.5), (0.5, 0.01), (0.98, 0.98)]),
        &[1.0; 3],
    );
}

#[test]
fn a_shred_other_than_into_strips_going_in_is_reported() {
    for (body, approximated) in [
        ("<p14:shred/>", false),
        (r#"<p14:shred pattern="strip" dir="in"/>"#, false),
        (r#"<p14:shred pattern="rectangle"/>"#, true),
        (r#"<p14:shred dir="out"/>"#, true),
    ] {
        assert_eq!(
            black_then_white(body).2.approximated(),
            approximated,
            "{body}"
        );
    }
}
