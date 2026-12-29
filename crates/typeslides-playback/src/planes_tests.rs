//! The transitions that lay the slides on planes, at places worked out from their rules on a
//! slide of 16 by 9 before a camera 1.5 slide heights away (`crate::planes`).

use crate::tests::{
    black_then_white, black_then_white_across, deck, raster, rest, share_of_b, slide_xml,
};
use crate::{Frame, Transition, transition};

/// How white the points are at `ms` of a second, `a` black and `b` white or partly so.
fn whites(shown: &(Frame, Frame, Transition), ms: u32, points: &[(f64, f64)]) -> Vec<f64> {
    whites_across(16.0 / 9.0, shown, ms, points)
}

/// The same on slides `aspect` times as wide as high.
fn whites_across(
    aspect: f64,
    shown: &(Frame, Frame, Transition),
    ms: u32,
    points: &[(f64, f64)],
) -> Vec<f64> {
    let size = shown.0.list.bounds();
    assert!((size.width / size.height - aspect).abs() < 1e-3, "{size:?}");
    assert!(!shown.2.approximated());
    shares(shown, ms, points)
}

/// The same of a transition that may be reported as approximated, which its picture then says too.
pub(crate) fn shares(
    (a, b, t): &(Frame, Frame, Transition),
    ms: u32,
    points: &[(f64, f64)],
) -> Vec<f64> {
    let played = transition(a, b, t, ms).expect("composes");
    played.frame.list.validate().expect("a valid list");
    assert_eq!(
        played.approximated.is_empty(),
        !t.approximated(),
        "{:?}",
        played.approximated
    );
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
            .all(|(f, e)| (f - e).abs() < 0.03),
        "{found:?} drawn, {expected:?} expected"
    );
}

/// A black slide, then a black one with a white box over its middle half each way.
pub(crate) fn boxed(body: &str) -> (Frame, Frame, Transition) {
    let tree = r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="3048000" y="1714500"/><a:ext cx="6096000" cy="3429000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
    let d = deck(&[
        slide_xml("", "000000", "", ""),
        slide_xml(
            tree,
            "000000",
            &format!(r#"<p:transition spd="slow" p14:dur="1000">{body}</p:transition>"#),
            "",
        ),
    ]);
    let t = Transition::of(d.slides[1].slide.transition.as_deref(), &d.slides[1].key)
        .expect("a transition");
    (rest(&d, 0), rest(&d, 1), t)
}

#[test]
fn the_doors_open_towards_the_viewer_over_the_slide_coming_from_afar() {
    let doors = black_then_white(r#"<p14:doors dir="vert"/>"#);
    // Half way the incoming slide stands at two thirds of its size, a leaf at half its opacity
    // over it from 0.17 to 0.34 of the width.
    near(
        &whites(
            &doors,
            500,
            &[(0.5, 0.5), (0.25, 0.5), (0.75, 0.5), (0.1, 0.5), (0.5, 0.1)],
        ),
        &[1.0, 0.5, 0.5, 0.0, 0.0],
    );
    // It has reached its place, the leaves gone, at 0.707 of the length.
    near(
        &whites(&doors, 720, &[(0.01, 0.01), (0.99, 0.99)]),
        &[1.0, 1.0],
    );
}

#[test]
fn a_warp_passes_through_the_slide_before() {
    let warp = black_then_white(r#"<p14:warp dir="in"/>"#);
    near(
        &whites(&warp, 500, &[(0.5, 0.5), (0.2, 0.5), (0.1, 0.5)]),
        &[0.5, 0.5, 0.0],
    );
    // Three quarters on, 7 eighths of the way: an eighth of the slide before is left.
    near(
        &whites(&warp, 750, &[(0.5, 0.5), (0.03, 0.5)]),
        &[0.875, 0.0],
    );
}

#[test]
fn a_flythrough_moves_the_content_and_fades_the_backgrounds() {
    // The backgrounds cross-fade on a half cosine while the content comes from 1.8 slide heights
    // behind the slide, half way at 0.625 of its size.
    let whole = black_then_white(r#"<p14:flythrough dir="in"/>"#);
    near(
        &whites(&whole, 300, &[(0.02, 0.5), (0.5, 0.5)]),
        &[0.206, 0.206],
    );
    let content = boxed(r#"<p14:flythrough dir="in"/>"#);
    near(
        &whites(&content, 500, &[(0.5, 0.5), (0.64, 0.5), (0.67, 0.5)]),
        &[0.5, 0.5, 0.0],
    );
}

#[test]
fn a_window_brings_the_content_from_behind() {
    let content = boxed(r#"<p14:window dir="vert"/>"#);
    near(
        &whites(&content, 500, &[(0.5, 0.5), (0.64, 0.5), (0.67, 0.5)]),
        &[0.5, 0.5, 0.0],
    );
    // At its place from 0.707 of the length on, still fading in.
    near(
        &whites(&content, 800, &[(0.26, 0.26), (0.24, 0.24)]),
        &[0.8, 0.0],
    );
}

#[test]
fn a_prism_keeps_its_edge_in_the_slides_plane() {
    let prism = black_then_white(r#"<p14:prism dir="l"/>"#);
    // Half way the edge between the faces stands in the middle, full height, and the far side
    // of each face at 0.98 of the width and 0.59 of the height.
    near(
        &whites(
            &prism,
            500,
            &[
                (0.48, 0.5),
                (0.52, 0.02),
                (0.52, 0.98),
                (0.95, 0.5),
                (0.95, 0.1),
                (0.99, 0.5),
            ],
        ),
        &[0.0, 1.0, 1.0, 1.0, 0.0, 0.0],
    );
    let mirrored = black_then_white(r#"<p14:prism dir="r"/>"#);
    near(
        &whites(&mirrored, 500, &[(0.52, 0.5), (0.48, 0.02), (0.05, 0.5)]),
        &[0.0, 1.0, 1.0],
    );
}

#[test]
fn a_gallery_leans_back_moves_on_and_shines() {
    let gallery = black_then_white(r#"<p14:gallery dir="l"/>"#);
    // The slides stand still in the line of travel while the wall leans, and half way the
    // incoming one's near edge stands at 0.583 of the width.
    near(&whites(&gallery, 310, &[(0.5, 0.5)]), &[0.0]);
    near(
        &whites(&gallery, 500, &[(0.55, 0.5), (0.61, 0.5), (0.95, 0.5)]),
        &[0.0, 1.0, 1.0],
    );
    // The floor holds the slide's reflection, darker the deeper.
    let below = whites(&gallery, 500, &[(0.7, 0.96), (0.7, 0.99)]);
    assert!(
        0.3 < below[1] && below[1] < below[0] && below[0] < 0.95,
        "{below:?}"
    );
}

#[test]
fn a_conveyor_carries_the_content_over_the_fading_backgrounds() {
    let whole = black_then_white(r#"<p14:conveyor dir="l"/>"#);
    near(
        &whites(&whole, 400, &[(0.1, 0.1), (0.9, 0.9)]),
        &[0.345, 0.345],
    );
    let content = boxed(r#"<p14:conveyor dir="l"/>"#);
    // Before the belt moves the incoming content waits beyond the side.
    near(
        &whites(&content, 300, &[(0.98, 0.5), (0.5, 0.5)]),
        &[0.0, 0.0],
    );
    // Half way its box runs from 0.3 to 0.8 of the width right of the middle.
    let half = whites(&content, 500, &[(0.7, 0.5), (0.85, 0.5), (0.98, 0.5)]);
    near(&half, &[0.0, 1.0, 1.0]);
}

#[test]
fn level_doors_open_over_and_under_the_middle() {
    let doors = black_then_white(r#"<p14:doors dir="horz"/>"#);
    // Half way the upper leaf reaches down to 0.3 of the height, wider than the slide.
    near(
        &whites(
            &doors,
            500,
            &[(0.5, 0.5), (0.5, 0.25), (0.5, 0.75), (0.5, 0.1), (0.1, 0.5)],
        ),
        &[1.0, 0.5, 0.5, 0.0, 0.0],
    );
    // A direction that is not written is the level one.
    let plain = black_then_white("<p14:doors/>");
    near(&whites(&plain, 500, &[(0.5, 0.25)]), &[0.5]);
}

#[test]
fn a_flythrough_outwards_brings_the_content_from_before_the_slide() {
    let content = boxed(r#"<p14:flythrough dir="out"/>"#);
    // Half way it stands at 2.5 times its size, half opaque; three quarters on at 1.18.
    near(
        &whites(&content, 500, &[(0.02, 0.5), (0.5, 0.02)]),
        &[0.5, 0.5],
    );
    near(
        &whites(&content, 750, &[(0.22, 0.5), (0.195, 0.5)]),
        &[0.75, 0.0],
    );
}

#[test]
fn a_bouncing_flight_goes_past_its_place_and_back() {
    let plain = boxed(r#"<p14:flythrough dir="in"/>"#);
    let bounces = boxed(r#"<p14:flythrough dir="in" hasBounce="1"/>"#);
    let beside = [(0.2445, 0.5)];
    near(&whites(&plain, 830, &beside), &[0.0]);
    near(&whites(&bounces, 830, &beside), &[0.83]);
    // Back again it stands a little behind its place.
    near(&whites(&bounces, 940, &[(0.2505, 0.5)]), &[0.0]);
}

#[test]
fn a_prism_turns_up_with_the_height_as_its_face() {
    let prism = black_then_white(r#"<p14:prism dir="u"/>"#);
    let points = [(0.5, 0.47), (0.02, 0.53), (0.15, 0.95), (0.07, 0.95)];
    near(&whites(&prism, 500, &points), &[0.0, 1.0, 1.0, 0.0]);
    let down = black_then_white(r#"<p14:prism dir="d"/>"#);
    let points = points.map(|(x, y)| (x, 1.0 - y));
    near(&whites(&down, 500, &points), &[0.0, 1.0, 1.0, 0.0]);
}

#[test]
fn a_prism_of_content_turns_over_the_fading_backgrounds() {
    let whole = black_then_white(r#"<p14:prism dir="l" isContent="1"/>"#);
    near(
        &whites(&whole, 300, &[(0.02, 0.5), (0.5, 0.5)]),
        &[0.206, 0.206],
    );
}

#[test]
fn a_prisms_face_is_darker_the_further_it_leans() {
    // At 0.27 the incoming face leans 59.8 degrees, in the light cos + 0.3; from half way on, below
    // 45.6 degrees, it is lit whole.
    for (prism, face) in [
        (black_then_white(r#"<p14:prism dir="l"/>"#), (0.88, 0.5)),
        (black_then_white(r#"<p14:prism dir="u"/>"#), (0.5, 0.9)),
        (
            black_then_white(r#"<p14:prism dir="l" isInverted="1"/>"#),
            (0.87, 0.5),
        ),
        (boxed(r#"<p14:prism dir="l" isContent="1"/>"#), (0.88, 0.5)),
    ] {
        near(&whites(&prism, 270, &[face]), &[0.803]);
    }
    // What shows beside the content of a leaning face keeps its light: the background, 0.842 of
    // the incoming slide's.
    let clear = black_then_white(r#"<p14:prism dir="l" isContent="1"/>"#);
    near(
        &whites(&clear, 740, &[(0.12, 0.5), (0.5, 0.5)]),
        &[0.842; 2],
    );
}

#[test]
fn a_prism_seen_from_inside_leaves_a_gap_between_its_faces() {
    let prism = black_then_white(r#"<p14:prism dir="l" isInverted="1"/>"#);
    // Half way the faces stand 0.03 of the width apart, 0.56 of the height at the gap and
    // growing to the sides.
    let points = [
        (0.48, 0.5),
        (0.5, 0.5),
        (0.52, 0.5),
        (0.52, 0.25),
        (0.52, 0.2),
        (0.95, 0.15),
        (0.95, 0.08),
    ];
    near(
        &whites(&prism, 500, &points),
        &[0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0],
    );
}

#[test]
fn a_prism_seen_from_inside_goes_back_by_the_width_of_its_faces() {
    // On a slide of 3 by 4 the incoming face reaches 0.124 of the height at 0.54 of the width.
    let aspect = 0.75;
    let prism = black_then_white_across(
        aspect * 9.0 / 16.0,
        r#"<p14:prism dir="l" isInverted="1"/>"#,
    );
    near(
        &whites_across(aspect, &prism, 500, &[(0.54, 0.105), (0.54, 0.14)]),
        &[0.0, 1.0],
    );
    // Turning up or down it goes back by the same on slides of every width.
    let up = black_then_white_across(
        aspect * 9.0 / 16.0,
        r#"<p14:prism dir="u" isInverted="1"/>"#,
    );
    near(
        &whites_across(aspect, &up, 500, &[(0.14, 0.54), (0.105, 0.54)]),
        &[1.0, 0.0],
    );
}

#[test]
fn the_backgrounds_behind_a_pan_fade_on_the_morphs_curve() {
    // 0.345 of the way at a quarter of the time, 0.75 half way.
    let pan = black_then_white(r#"<p14:pan dir="l"/>"#);
    for (ms, shown) in [(250, 0.345), (500, 0.75)] {
        near(&whites(&pan, ms, &[(0.1, 0.1), (0.9, 0.9)]), &[shown; 2]);
    }
}

#[test]
fn a_pan_moves_the_content_on_the_morphs_curve_over_fading_backgrounds() {
    // The white box over the middle half comes from the right with the slide's width to go, three
    // quarters of it done half way: it stands from 0.5 to 1 there.
    near(
        &whites(
            &boxed(r#"<p14:pan dir="l"/>"#),
            500,
            &[(0.48, 0.5), (0.52, 0.5), (0.98, 0.5)],
        ),
        &[0.0, 1.0, 1.0],
    );
    near(
        &whites(
            &boxed(r#"<p14:pan dir="d"/>"#),
            500,
            &[(0.5, 0.02), (0.5, 0.48), (0.5, 0.52)],
        ),
        &[1.0, 1.0, 0.0],
    );
}

#[test]
fn a_reveal_shows_the_content_from_its_leading_side_over_the_second_half() {
    // At 0.7 the point x is (0.2 - 0.1 x) / 0.4 into its half cosine.
    let reveal = boxed(r#"<p14:reveal thruBlk="0" dir="l"/>"#);
    near(
        &whites(&reveal, 450, &[(0.5, 0.5), (0.3, 0.5)]),
        &[0.0, 0.0],
    );
    near(
        &whites(&reveal, 700, &[(0.3, 0.5), (0.5, 0.5), (0.7, 0.5)]),
        &[0.3833, 0.3087, 0.2388],
    );
    // The content stands 0.018 slide heights to the right and 0.036 nearer, 1.0246 times its size:
    // the box's left edge, at 0.25 at rest, at 0.2542.
    near(
        &whites(&reveal, 700, &[(0.251, 0.5), (0.258, 0.5)]),
        &[0.0, 0.3994],
    );
    // The other way it is the mirror.
    near(
        &whites(
            &boxed(r#"<p14:reveal thruBlk="0" dir="r"/>"#),
            700,
            &[(0.7, 0.5), (0.5, 0.5), (0.3, 0.5)],
        ),
        &[0.3833, 0.3087, 0.2388],
    );
}

#[test]
fn a_reveal_through_black_fades_the_whole_slide_and_moves_its_content() {
    // White backgrounds: the point x is (u - 0.11 x) / 0.443 into its half cosine at u while A
    // goes, and (1 - u - 0.11 x) / 0.443 while B comes. The backgrounds stay in their places.
    let whole = r#"<p14:reveal thruBlk="1" dir="l"/>"#;
    let (black, white, t) = black_then_white(whole);
    let across = [(0.02, 0.5), (0.5, 0.5), (0.98, 0.5)];
    near(
        &whites(&(white.clone(), black.clone(), t), 250, &across),
        &[0.4073, 0.5934, 0.7666],
    );
    near(
        &whites(&(black, white, t), 750, &across),
        &[0.4073, 0.5934, 0.7666],
    );
    // The box's left edge, at 0.25 at rest, stands 0.015 slide heights to the right and is
    // 1.0204 times as far from the middle.
    let reveal = boxed(whole);
    near(
        &whites(&reveal, 750, &[(0.25, 0.5), (0.258, 0.5)]),
        &[0.0, 0.4996],
    );
    // The other way it is the mirror.
    near(
        &whites(
            &black_then_white(r#"<p14:reveal thruBlk="1" dir="r"/>"#),
            750,
            &[(0.98, 0.5), (0.02, 0.5)],
        ),
        &[0.4073, 0.7666],
    );
}

#[test]
fn a_flip_turns_one_card_over_and_darkens_it() {
    let flip = black_then_white(r#"<p14:flip dir="r"/>"#);
    assert!(!flip.2.approximated());
    // Up to the edge-on point it shows the outgoing slide, past it the incoming one, whose left
    // side is still away and whose light is not all back.
    near(&whites(&flip, 400, &[(0.5, 0.5)]), &[0.0]);
    near(
        &whites(&flip, 550, &[(0.5, 0.5), (0.8, 0.5), (0.15, 0.5)]),
        &[0.899, 0.899, 0.0],
    );
    // The other way round it is the mirror of this.
    let mirrored = black_then_white(r#"<p14:flip dir="l"/>"#);
    near(
        &whites(&mirrored, 550, &[(0.5, 0.5), (0.2, 0.5), (0.85, 0.5)]),
        &[0.899, 0.899, 0.0],
    );
}

#[test]
fn a_switch_carries_the_slides_round_each_other() {
    let switch = black_then_white(r#"<p14:switch dir="r"/>"#);
    assert!(!switch.2.approximated());
    // Half way they stand side by side, the incoming slide on the left.
    near(
        &whites(&switch, 500, &[(0.25, 0.5), (0.75, 0.5)]),
        &[0.938, 0.0],
    );
    // Before 0.585 the outgoing slide covers it where they overlap, then it covers that one.
    near(&whites(&switch, 250, &[(0.6, 0.5)]), &[0.0]);
    near(&whites(&switch, 750, &[(0.6, 0.5)]), &[0.966]);
}

#[test]
fn a_ferris_carries_the_content_past_the_viewer_over_fading_backgrounds() {
    let ferris = boxed(r#"<p14:ferris dir="l"/>"#);
    assert!(!ferris.2.approximated());
    // At 0.7 of the length the incoming box stands up and to the left of its place.
    near(
        &shares(&ferris, 700, &[(0.38, 0.25), (0.5, 0.5)]),
        &[1.0, 0.0],
    );
    near(
        &shares(&ferris, 999, &[(0.5, 0.5), (0.2, 0.5)]),
        &[1.0, 0.0],
    );
    // The other way it is the mirror.
    let mirrored = boxed(r#"<p14:ferris dir="r"/>"#);
    near(
        &shares(&mirrored, 700, &[(0.62, 0.25), (0.5, 0.5)]),
        &[1.0, 0.0],
    );
}
