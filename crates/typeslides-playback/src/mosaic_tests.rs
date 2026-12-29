//! The transitions that cut the slides into pieces, at places worked out from their rules on a
//! slide of 16 by 9 (`crate::mosaic`).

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
fn the_honeycombs_outgoing_slide_comes_nearer_and_goes_hexagon_by_hexagon() {
    let at = |ms, points: &[(f64, f64)]| whites("<p14:honeycomb/>", true, ms, points);
    // An eighth on, the wipe's band has taken part of the ground between the hexagons.
    near(
        &at(125, &[(0.1972, 0.3843), (0.442, 0.3624), (0.8091, 0.3294)]),
        &[0.117, 0.413, 0.883],
    );
    // A hexagon that stays, and three that are going over ground that is going.
    near(
        &at(
            150,
            &[
                (0.3887, 0.6521),
                (0.4468, 0.4998),
                (0.3188, 0.5164),
                (0.8307, 0.45),
            ],
        ),
        &[1.0, 0.65, 0.223, 0.854],
    );
    // It has passed the viewer.
    near(&at(400, &[(0.1, 0.1), (0.5, 0.5), (0.9, 0.9)]), &[0.0; 3]);
}

#[test]
fn the_honeycombs_incoming_slide_settles_and_its_ground_fills() {
    let at = |ms, points: &[(f64, f64)]| whites("<p14:honeycomb/>", false, ms, points);
    near(
        &at(
            500,
            &[
                (0.708, 0.583),
                (0.425, 0.473),
                (0.384, 0.289),
                (0.053, 0.453),
                (0.66, 0.615),
            ],
        ),
        &[1.0, 1.0, 0.747, 0.0, 0.0],
    );
    // Between the hexagons the wipe's band brings the ground back from the right.
    near(
        &at(850, &[(0.6689, 0.3901), (0.882, 0.6589), (0.441, 0.6175)]),
        &[0.067, 0.329, 0.0],
    );
    near(
        &at(900, &[(0.2238, 0.3628), (0.4458, 0.3721), (0.7788, 0.386)]),
        &[0.117, 0.413, 0.883],
    );
    near(&at(999, &[(0.0, 0.5), (0.5, 0.0), (0.99, 0.99)]), &[1.0; 3]);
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
fn a_glitter_starts_at_every_side_and_turns_about_upright_lines() {
    let lattice = |points: [(f64, f64); 4]| points.map(|(a, b)| (a / 60.0, b / 30.0));
    // The light on the turned faces of the movie's frames, in the middles of the diamonds.
    for (dir, points, light) in [
        (
            "r",
            [(49.0, 3.0), (29.0, 9.0), (44.0, 12.0), (54.0, 18.0)],
            [0.808, 0.537, 0.831, 0.996],
        ),
        (
            "u",
            [(29.0, 3.0), (54.0, 6.0), (19.0, 9.0), (49.0, 9.0)],
            [0.996, 0.867, 0.922, 0.992],
        ),
        (
            "d",
            [(14.0, 18.0), (24.0, 24.0), (34.0, 24.0), (9.0, 27.0)],
            [0.992, 0.722, 0.992, 0.996],
        ),
    ] {
        let body = format!(r#"<p14:glitter dir="{dir}"/>"#);
        near(&whites(&body, false, 471, &lattice(points)), &light);
        assert!(!black_then_white(&body).2.approximated(), "{body}");
    }
}

#[test]
fn a_glitters_hexagons_turn_over_by_the_cells_draws() {
    // The hexagon's place along its row and the row; every second row stands half a step in.
    let middles = |cells: &[(u32, u32)]| -> Vec<(f64, f64)> {
        cells
            .iter()
            .map(|&(along, row)| {
                let across = f64::from(along) + 0.5 * f64::from(row % 2);
                (across / 35.0, f64::from(row) / 32.0)
            })
            .collect()
    };
    let to_the_right = r#"<p14:glitter pattern="hexagon"/>"#;
    near(
        &whites(
            to_the_right,
            false,
            420,
            &middles(&[(5, 20), (12, 10), (8, 20), (17, 8)]),
        ),
        &[0.775, 0.951, 0.0, 0.0],
    );
    near(
        &whites(
            to_the_right,
            true,
            420,
            &middles(&[(8, 20), (14, 15), (15, 4), (12, 10)]),
        ),
        &[0.544, 0.999, 0.495, 0.0],
    );
    let downwards = r#"<p14:glitter pattern="hexagon" dir="u"/>"#;
    near(
        &whites(
            downwards,
            false,
            630,
            &middles(&[(12, 10), (14, 15), (10, 21), (20, 25)]),
        ),
        &[1.0, 0.664, 0.867, 0.0],
    );
    for body in [to_the_right, downwards] {
        assert!(!black_then_white(body).2.approximated(), "{body}");
    }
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
fn a_vortex_runs_to_every_side() {
    // Places of the movie's frames where a cell shows, then places where black does.
    for (dir, leaving, ms, points, light) in [
        (
            "l",
            true,
            347,
            [
                (0.335, 0.684),
                (0.147, 0.129),
                (0.254, 0.906),
                (0.66, 0.695),
            ],
            [0.992, 0.992],
        ),
        (
            "u",
            true,
            347,
            [
                (0.879, 0.251),
                (0.71, 0.206),
                (0.197, 0.929),
                (0.766, 0.851),
            ],
            [0.992, 0.996],
        ),
        (
            "d",
            false,
            618,
            [
                (0.654, 0.895),
                (0.091, 0.64),
                (0.904, 0.106),
                (0.279, 0.551),
            ],
            [0.984, 0.984],
        ),
    ] {
        let body = format!(r#"<p14:vortex dir="{dir}"/>"#);
        near(
            &whites(&body, leaving, ms, &points),
            &[light[0], light[1], 0.0, 0.0],
        );
        assert!(!black_then_white(&body).2.approximated(), "{body}");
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
fn a_shred_going_out_brings_the_strips_in_before_a_camera_to_the_right() {
    let out = r#"<p14:shred pattern="strip" dir="out"/>"#;
    near(
        &whites(
            out,
            false,
            750,
            &[
                (0.4992, 0.2356),
                (0.7914, 0.8449),
                (0.6299, 0.9042),
                (0.4216, 0.7014),
                (0.0753, 0.9208),
                (0.9076, 0.5819),
            ],
        ),
        &[1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
    );
    assert!(!black_then_white(out).2.approximated());
}

#[test]
fn a_shred_into_rectangles_draws_them_apart_by_the_cells_draws() {
    let into = r#"<p14:shred pattern="rectangle"/>"#;
    let out = r#"<p14:shred pattern="rectangle" dir="out"/>"#;
    // Places of the movies' frames where a rectangle shows, then places where black does.
    for (body, leaving, ms, points) in [
        (
            into,
            true,
            300,
            [
                (0.1576, 0.5699),
                (0.0935, 0.1968),
                (0.3617, 0.3875),
                (0.6997, 0.3153),
            ],
        ),
        (
            into,
            false,
            750,
            [
                (0.5773, 0.7014),
                (0.4732, 0.3134),
                (0.2643, 0.7245),
                (0.6174, 0.8542),
            ],
        ),
        (
            out,
            true,
            450,
            [
                (0.5935, 0.4431),
                (0.7773, 0.4338),
                (0.8518, 0.5042),
                (0.4315, 0.6023),
            ],
        ),
        (
            out,
            false,
            750,
            [
                (0.5659, 0.2903),
                (0.2383, 0.5458),
                (0.1023, 0.6782),
                (0.2607, 0.7977),
            ],
        ),
    ] {
        near(&whites(body, leaving, ms, &points), &[1.0, 1.0, 0.0, 0.0]);
        assert!(!black_then_white(body).2.approximated(), "{body}");
    }
}
