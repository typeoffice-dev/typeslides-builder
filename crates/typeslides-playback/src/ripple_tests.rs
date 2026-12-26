//! The ripple at places worked out from its rule on a slide of 16 by 9 (`crate::ripple`).

use crate::tests::{deck, raster, rest, share_of_b, slide_xml};
use crate::{Transition, transition};

const BOX: &str = r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="3048000" y="1714500"/><a:ext cx="6096000" cy="3429000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;

/// How white the points are at `ms` of the second in which the ripple of `attrs` brings a slide of
/// the background `into` in after one of `from` that holds `tree`; a point as its place to the right
/// of the slide's middle and below it, in slide heights.
fn at(
    attrs: &str,
    [tree, from, into]: [&str; 3],
    ms: u32,
    points: impl Iterator<Item = (f64, f64)>,
) -> Vec<f64> {
    let ripple =
        format!(r#"<p:transition spd="slow" p14:dur="1000"><p14:ripple{attrs}/></p:transition>"#);
    let d = deck(&[
        slide_xml(tree, from, "", ""),
        slide_xml("", into, &ripple, ""),
    ]);
    let t = Transition::of(d.slides[1].slide.transition.as_deref(), &d.slides[1].key)
        .expect("a transition");
    let played = transition(&rest(&d, 0), &rest(&d, 1), &t, ms).expect("composes");
    played.frame.list.validate().expect("a valid list");
    assert!(played.approximated.is_empty(), "{:?}", played.approximated);
    let (pixels, w, h) = raster(&played);
    points
        .map(|(x, y)| {
            let x = f64::from(w) / 2.0 + x * f64::from(h);
            share_of_b(&pixels, w, x, f64::from(h) * (0.5 + y))
        })
        .collect()
}

/// [`at`] of the ripple from the middle, along the slide's middle line.
fn whites(tree: &str, from: &str, into: &str, ms: u32, points: &[f64]) -> Vec<f64> {
    at("", [tree, from, into], ms, points.iter().map(|r| (*r, 0.0)))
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

#[test]
fn a_ripples_rings_are_dark_where_the_sheet_falls_away_outwards() {
    // The front at 0.52 of the height: rings 1/12 and 5/12 behind it, light between them and before it.
    near(
        &whites("", "FFFFFF", "FFFFFF", 500, &[0.437, 0.27, 0.103, 0.7]),
        &[0.858, 1.0, 0.858, 1.0],
    );
    // The waves die down evenly.
    near(
        &whites("", "FFFFFF", "FFFFFF", 750, &[0.687, 0.353]),
        &[0.932, 0.932],
    );
}

#[test]
fn a_ripples_incoming_slide_spreads_behind_the_front() {
    near(
        &whites("", "000000", "FFFFFF", 500, &[0.27, 0.412, 0.56]),
        &[1.0, 0.44, 0.0],
    );
}

#[test]
fn what_stands_on_a_ripples_sheet_moves_with_it() {
    // The box's right edge rests at 0.444. The front has just passed it: the sheet stands lowest there,
    // and the edge has come in to 0.435.
    near(
        &whites(BOX, "000000", "000000", 444, &[0.440, 0.430]),
        &[0.0, 0.85],
    );
}

#[test]
fn a_ripple_to_a_corner_starts_across_from_it_and_is_twice_as_wide() {
    // Along the diagonal from the start: a ring 1/6 behind the front at 1.04 heights, then the
    // incoming slide's share over twice the spread.
    let (half_w, half_h) = (8.0 / 9.0, 0.5);
    let long = libm::hypot(half_w, half_h);
    for (dir, across, down) in [
        ("ld", 1.0, -1.0),
        ("lu", 1.0, 1.0),
        ("rd", -1.0, -1.0),
        ("ru", -1.0, 1.0),
    ] {
        let along = |r: f64| {
            let left = (long - r) / long;
            (across * half_w * left, down * half_h * left)
        };
        let attrs = format!(r#" dir="{dir}""#);
        near(
            &at(
                &attrs,
                ["", "FFFFFF", "FFFFFF"],
                500,
                [0.873, 0.54, 1.2].map(along).into_iter(),
            ),
            &[0.858, 1.0, 1.0],
        );
        near(
            &at(
                &attrs,
                ["", "000000", "FFFFFF"],
                500,
                [0.54, 0.824, 1.12].map(along).into_iter(),
            ),
            &[1.0, 0.42, 0.0],
        );
    }
}
