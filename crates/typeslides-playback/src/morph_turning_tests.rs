//! How a morph draws a pair of which one element is mirrored, and a pair of groups, by the rules
//! measured on PowerPoint 16.114's movies (`testing/powerpoint-probes/morph-content`, `parts.py`).

use typecore_draw::Item;
use typeslides_render::{RenderOptions, render_slide};

use crate::morph_tests::{at, morphed, shape};
use crate::paragraph_tests::{text_box, with_fonts};
use crate::tests::{deck, slide_xml};
use crate::{Frame, SlidePicture, SlideTimeline, transition_into};

const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];

/// The time of a morph of a second at which a quarter of the way is gone, and at which half is.
const QUARTER: u32 = 200;
const HALF: u32 = 333;

/// A white box of 200 by 140 pt about the slide's centre, where the camera stands, mirrored by the
/// attributes `flips`.
fn card(flips: &str) -> String {
    shape(2, "!!card", (380, 200, 200, 140), 0, "rect", "FFFFFF")
        .replace("<a:xfrm", &format!("<a:xfrm{flips}"))
}

/// The colour `(x, y)` points from the slide's centre.
fn off(pixels: &[u8], width: u32, x: f64, y: f64) -> [u8; 3] {
    at(pixels, width, 480.0 + x, 270.0 + y)
}

#[test]
fn a_shape_mirrored_on_one_slide_turns_over_in_perspective() {
    // An eighth of a turn: the side that comes nearer stands 77 pt off and reaches 77 pt up and down,
    // the other 65 pt off and 64 pt up and down.
    let (across, w, approximated) = morphed(&card(""), &card(r#" flipH="1""#), QUARTER);
    assert_eq!(approximated, vec![]);
    assert_eq!(off(&across, w, 73.0, 71.0), WHITE);
    assert_eq!(off(&across, w, 81.0, 0.0), BLACK);
    assert_eq!(off(&across, w, -61.0, 0.0), WHITE);
    assert_eq!(off(&across, w, -61.0, 71.0), BLACK);
    // The lower side comes nearer.
    let (down, w, _) = morphed(&card(""), &card(r#" flipV="1""#), QUARTER);
    assert_eq!(off(&down, w, 104.0, 50.0), WHITE);
    assert_eq!(off(&down, w, 104.0, -40.0), BLACK);
    // Half way the shape stands on its edge.
    let (edge, w, _) = morphed(&card(""), &card(r#" flipH="1""#), HALF);
    assert_eq!(off(&edge, w, 5.0, 0.0), BLACK);
    assert_eq!(off(&edge, w, -5.0, 0.0), BLACK);
}

#[test]
fn a_shape_mirrored_on_the_outgoing_slide_turns_back_the_way_it_came() {
    let (across, w, approximated) = morphed(&card(r#" flipH="1""#), &card(""), QUARTER);
    assert_eq!(approximated, vec![]);
    // The left side comes nearer now.
    assert_eq!(off(&across, w, -73.0, 71.0), WHITE);
    assert_eq!(off(&across, w, 61.0, 0.0), WHITE);
    assert_eq!(off(&across, w, 61.0, 71.0), BLACK);
    let (down, w, _) = morphed(&card(r#" flipV="1""#), &card(""), QUARTER);
    assert_eq!(off(&down, w, 104.0, -50.0), WHITE);
    assert_eq!(off(&down, w, 104.0, 40.0), BLACK);
}

#[test]
fn a_shape_mirrored_both_ways_turns_about_the_level_line_first() {
    let (pixels, w, approximated) = morphed(&card(""), &card(r#" flipH="1" flipV="1""#), QUARTER);
    assert_eq!(approximated, vec![]);
    // Its corners stand at (41, 57), (-101, 47), (-32, -44) and (111, -52).
    assert_eq!(off(&pixels, w, -85.0, 40.0), WHITE);
    assert_eq!(off(&pixels, w, 95.0, -46.0), WHITE);
    assert_eq!(off(&pixels, w, 75.0, 40.0), BLACK);
    assert_eq!(off(&pixels, w, -65.0, -30.0), BLACK);
}

/// A group in the place of [`card`], mirrored by `flips`, of two boxes 80 pt wide, each with its left
/// edge at a place in points and filled with a colour, named by it.
fn group(flips: &str, boxes: [(i64, &str); 2]) -> String {
    let e = 12_700;
    let [first, second] = boxes.map(|(x, rgb)| shape(10, rgb, (x, 200, 80, 140), 0, "rect", rgb));
    let second = second.replace(r#"id="10""#, r#"id="11""#);
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="!!group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm{flips}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="{x}" y="{y}"/><a:chExt cx="{w}" cy="{h}"/></a:xfrm></p:grpSpPr>{first}{second}</p:grpSp>"#,
        x = 380 * e,
        y = 200 * e,
        w = 200 * e,
        h = 140 * e,
    )
}

#[test]
fn a_mirrored_group_is_squeezed_flat() {
    let one = |flips| group(flips, [(380, "FFFFFF"), (500, "0000FF")]);
    let (pixels, w, approximated) = morphed(&one(""), &one(r#" flipH="1""#), QUARTER);
    assert_eq!(approximated, vec![]);
    // Half as wide a quarter of the way: the left box from 50 pt to 10 pt left of the middle.
    assert_eq!(off(&pixels, w, -53.0, 0.0), BLACK);
    assert_eq!(off(&pixels, w, -47.0, -67.0), WHITE);
    assert_eq!(off(&pixels, w, -13.0, 67.0), WHITE);
    assert_eq!(off(&pixels, w, -7.0, 0.0), BLACK);
    let (late, w, _) = morphed(&one(""), &one(r#" flipH="1""#), 1000);
    assert_eq!(off(&late, w, 60.0, 0.0), WHITE);
}

#[test]
fn a_pair_of_groups_is_mixed_in_its_place() {
    // The boxes change places; PowerPoint does not pair them by their names or their order.
    let (pixels, w, approximated) = morphed(
        &group("", [(380, "FF0000"), (500, "0000FF")]),
        &group("", [(500, "FF0000"), (380, "0000FF")]),
        HALF,
    );
    assert_eq!(approximated, vec![]);
    for x in [-60.0, 60.0] {
        let [r, g, b] = off(&pixels, w, x, 0.0);
        assert!(
            r.abs_diff(128) < 4 && g == 0 && b.abs_diff(127) < 4,
            "{r} {g} {b}"
        );
    }
    assert_eq!(off(&pixels, w, 0.0, 0.0), BLACK);
}

/// Whether letters of `items` are drawn outside of a warp.
fn flat_letters(items: &[Item]) -> bool {
    items.iter().any(|item| match item {
        Item::Glyphs(_) => true,
        Item::Group(g) => flat_letters(&g.items),
        Item::Path(_) | Item::Picture(_) | Item::Warp(_) => false,
    })
}

/// The box of [`text_box`] filled white, with `more` in its properties and `flips` on its transform.
fn lettered(geometry: &str, flips: &str, more: &str) -> String {
    text_box(2, &["Alpha"])
        .replace("<a:xfrm", &format!("<a:xfrm{flips}"))
        .replace(r#"prst="rect""#, &format!(r#"prst="{geometry}""#))
        .replace(
            "<a:noFill/></p:spPr>",
            &format!(
                r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst>{more}</a:effectLst></p:spPr>"#
            ),
        )
}

/// What a morph by object of `from` into `into` draws half way; `faces` has the faces of the shapes
/// drawn in groups of their own, as a slide whose effects reach one has them.
fn half_way(from: &str, into: &str, faces: bool) -> Vec<Item> {
    let d = deck(&[
        slide_xml(from, "000000", "", ""),
        slide_xml(
            into,
            "000000",
            r#"<p:transition spd="slow" p14:dur="1000"><p159:morph xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" option="byObject"/></p:transition>"#,
            "",
        ),
    ]);
    let timelines = [0, 1].map(|i| SlideTimeline::read(&d, i).expect("reads"));
    let played = with_fonts(|text| {
        let options = RenderOptions {
            text: Some(text),
            text_ranges: true,
            graphic_parts: faces,
            ..RenderOptions::default()
        };
        let rests = [0, 1].map(|i| Frame::at_rest(render_slide(&d, i, &options).expect("renders")));
        let side = |i: usize| SlidePicture {
            rest: &rests[i],
            timeline: &timelines[i],
        };
        transition_into(&d, 1, side(0), side(1), HALF).expect("composes")
    });
    played.frame.list.validate().expect("a valid list");
    played.frame.list.items
}

/// Whether `items` draw something under a filter outside of a warp.
fn flat_effect(items: &[Item]) -> bool {
    items.iter().any(|item| match item {
        Item::Group(g) => g.filter.is_some() || flat_effect(&g.items),
        Item::Glyphs(_) | Item::Path(_) | Item::Picture(_) | Item::Warp(_) => false,
    })
}

/// How many outlines `items` draw as they are, neither faded nor under a filter.
fn whole_outlines(items: &[Item]) -> usize {
    items
        .iter()
        .map(|item| match item {
            Item::Path(_) => 1,
            Item::Group(g) if g.opacity.get() >= 1.0 && g.filter.is_none() => {
                whole_outlines(&g.items)
            }
            Item::Group(_) | Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => 0,
        })
        .sum()
}

#[test]
fn the_text_of_a_mirrored_shape_stays_in_the_plane_and_its_shadow_turns() {
    let shadow = r#"<a:outerShdw blurRad="0" dist="254000" dir="2700000" algn="tl" rotWithShape="0"><a:srgbClr val="101080"/></a:outerShdw>"#;
    let items = half_way(
        &lettered("rect", "", shadow),
        &lettered("rect", r#" flipH="1""#, shadow),
        false,
    );
    assert!(flat_letters(&items));
    assert!(!flat_effect(&items));
}

#[test]
fn the_outline_of_a_lettered_shape_with_a_glow_moves_over_the_glow() {
    let glow = r#"<a:glow rad="254000"><a:srgbClr val="C02020"/></a:glow>"#;
    let (rectangle, ellipse) = (lettered("rect", "", glow), lettered("ellipse", "", glow));
    for faces in [false, true] {
        let items = half_way(&rectangle, &ellipse, faces);
        // The ground of the outgoing slide and the outline between the two.
        assert_eq!(whole_outlines(&items), 2, "{faces}");
    }
}
