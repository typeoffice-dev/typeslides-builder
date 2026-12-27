//! How wide a morph draws a line while its box grows, and what an effect casts while its outline
//! changes, by the rules measured on PowerPoint 16.114's movies (`testing/powerpoint-probes/morph-content`,
//! `lines.py`, `casts.py` and `flat.py`).

use crate::morph_picture_tests::{BLACK, BLUE, WHITE, near};
use crate::morph_tests::{at, morphed, shape};

const RED: [u8; 3] = [255, 0, 0];

/// The time of a morph of a second at which half the way is gone.
const HALF: u32 = 333;

/// A white box of `size` points about the slide's centre.
fn centred((w, h): (i64, i64), prst: &str) -> String {
    shape(
        2,
        "!!box",
        (480 - w / 2, 270 - h / 2, w, h),
        0,
        prst,
        "FFFFFF",
    )
}

/// The box of [`centred`] with a red line `width` points wide, dashed as `dash` says.
fn lined(size: (i64, i64), width: i64, dash: &str) -> String {
    centred(size, "rect").replace(
        "<a:ln><a:noFill/></a:ln>",
        &format!(
            r#"<a:ln w="{}"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>{dash}<a:miter lim="800000"/></a:ln>"#,
            width * 12_700
        ),
    )
}

/// The colours half way at places in points from the slide's centre.
fn half_way(from: &str, into: &str, places: &[(f64, f64)]) -> Vec<[u8; 3]> {
    let (pixels, w, approximated) = morphed(from, into, HALF);
    assert_eq!(approximated, vec![]);
    places
        .iter()
        .map(|(x, y)| at(&pixels, w, 480.0 + x, 270.0 + y))
        .collect()
}

fn assert_near(found: &[[u8; 3]], expected: &[[u8; 3]]) {
    assert!(
        found.len() == expected.len() && found.iter().zip(expected).all(|(a, b)| near(*a, *b)),
        "{found:?} for {expected:?}"
    );
}

#[test]
fn the_line_of_a_growing_box_keeps_its_share_of_the_box() {
    // The box is 200 by 120 pt; its upright edges are 12.5 pt wide, its level ones 9 pt.
    let found = half_way(
        &lined((80, 160), 8, ""),
        &lined((320, 80), 8, ""),
        &[
            (92.0, 0.0),
            (95.0, 0.0),
            (105.0, 0.0),
            (108.0, 0.0),
            (0.0, 54.0),
            (0.0, 57.0),
            (0.0, 63.0),
            (0.0, 66.0),
        ],
    );
    assert_near(&found, &[WHITE, RED, RED, BLACK, WHITE, RED, RED, BLACK]);
}

#[test]
fn a_line_only_the_larger_box_has_comes_out_of_the_fill() {
    // The box is 160 by 100 pt and its line half of a twentieth of that, 4 pt.
    let found = half_way(
        &centred((80, 50), "rect"),
        &lined((240, 150), 12, ""),
        &[(76.0, 0.0), (79.0, 0.0), (81.0, 0.0), (83.5, 0.0)],
    );
    let between = [255, 128, 128];
    assert_near(&found, &[WHITE, between, between, BLACK]);
}

#[test]
fn the_dashes_of_both_lines_grow_with_the_box_and_cross_over() {
    // The outer half of the upper edge, from the box's left end on. The dashes of 32 pt and the gaps of
    // 24 pt are twice as long on the outgoing side and two thirds as long on the incoming one.
    let dash = r#"<a:prstDash val="dash"/>"#;
    let y = -60.0 - 2.7;
    let found = half_way(
        &lined((120, 60), 8, dash),
        &lined((360, 180), 8, dash),
        &[10.0, 30.0, 70.0, 90.0].map(|s| (s - 120.0, y)),
    );
    assert_near(&found, &[RED, [128, 0, 0], BLACK, [128, 0, 0]]);
}

#[test]
fn the_line_of_a_box_lower_than_it_goes_from_width_to_width() {
    // The box is 52 pt high.
    let found = half_way(
        &lined((200, 4), 8, ""),
        &lined((200, 100), 8, ""),
        &[(0.0, 20.0), (0.0, 24.0), (0.0, 28.0), (0.0, 32.0)],
    );
    assert_near(&found, &[WHITE, RED, RED, BLACK]);
}

#[test]
fn the_dashed_line_of_a_box_without_a_fill_goes_until_nothing_of_it_is_left() {
    let dashed = lined((120, 60), 8, r#"<a:prstDash val="dash"/>"#).replacen(
        r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#,
        "<a:noFill/>",
        1,
    );
    assert!(dashed.contains("<a:noFill/>"));
    let filled = centred((360, 180), "rect");
    for (from, into, end) in [(&dashed, &filled, 1000), (&filled, &dashed, 0)] {
        let (pixels, w, approximated) = morphed(from, into, end);
        assert_eq!(approximated, vec![]);
        assert_eq!(at(&pixels, w, 480.0, 270.0), WHITE, "the filled box alone");
    }
}

#[test]
fn a_level_line_leans_about_its_middle() {
    let line =
        |size: (i64, i64)| lined(size, 8, "").replacen(r#"prst="rect""#, r#"prst="line""#, 1);
    // From corner to corner of a box of 200 by 60 pt, and of one of 100 by 60.
    let leaning = [
        (-80.0, -24.0),
        (0.0, 0.0),
        (80.0, 24.0),
        (-80.0, 0.0),
        (80.0, 0.0),
    ];
    let turning = [
        (-40.0, -24.0),
        (0.0, 0.0),
        (40.0, 24.0),
        (-40.0, 0.0),
        (80.0, 48.0),
    ];
    let shown = [RED, RED, RED, BLACK, BLACK];
    let (level, upright) = (line((200, 0)), line((0, 120)));
    let slanted = line((200, 120));
    assert_near(&half_way(&level, &slanted, &leaning), &shown);
    assert_near(&half_way(&slanted, &level, &leaning), &shown);
    assert_near(&half_way(&level, &upright, &turning), &shown);
}

#[test]
fn a_line_whose_middle_moves_reaches_past_its_box() {
    let line = |left: i64, width: i64| {
        let shape = shape(2, "!!box", (left, 210, width, 120), 0, "line", "FFFFFF");
        shape.replace(
            "<a:ln><a:noFill/></a:ln>",
            r#"<a:ln w="101600"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>"#,
        )
    };
    let (upright, slanted) = (line(480, 0), line(480, 200));
    // Its middle goes 100 pt to the right. Half way the box is 100 pt wide, and the line 48 pt more:
    // twice a quarter of the way less half its own width.
    let places = [
        (0.6, 50.0 + 74.0 * 0.6),
        (-0.6, 50.0 - 74.0 * 0.6),
        (0.6, 50.0 + 50.0 * 0.6 - 4.0),
        (-0.6, 50.0 - 50.0 * 0.6 + 4.0),
    ]
    .map(|(down, x)| (x, 60.0 * down));
    let shown = [RED, RED, BLACK, BLACK];
    assert_near(&half_way(&upright, &slanted, &places), &shown);
    assert_near(&half_way(&slanted, &upright, &places), &shown);
}

/// The box of 160 by 120 pt with the effect `effect`.
fn casting(prst: &str, effect: &str) -> String {
    centred((160, 120), prst).replace(
        "</p:spPr>",
        &format!("<a:effectLst>{effect}</a:effectLst></p:spPr>"),
    )
}

/// The place `share` of the way from the middle to the lower right corner of that box. The outline half
/// way between the rectangle and the ellipse reaches to 0.7 of it.
fn corner(share: f64) -> (f64, f64) {
    (80.0 * share, 60.0 * share)
}

#[test]
fn a_shadow_follows_the_outline_between_a_rectangle_and_an_ellipse() {
    let shadow = r#"<a:outerShdw blurRad="0" dist="2540000" dir="0" algn="ctr" rotWithShape="0"><a:srgbClr val="0000FF"/></a:outerShdw>"#;
    let cast = |share| {
        let (x, y) = corner(share);
        (x + 200.0, y)
    };
    let found = half_way(
        &casting("rect", shadow),
        &casting("ellipse", shadow),
        &[corner(0.6), corner(0.85), cast(0.6), cast(0.85)],
    );
    assert_near(&found, &[WHITE, BLACK, BLUE, BLACK]);
}

#[test]
fn an_inner_shadow_lies_in_the_outline_between_a_rectangle_and_an_ellipse() {
    let shadow =
        r#"<a:innerShdw blurRad="0" dist="127000" dir="0"><a:srgbClr val="0000FF"/></a:innerShdw>"#;
    let found = half_way(
        &casting("rect", shadow),
        &casting("ellipse", shadow),
        &[(0.0, 0.0), corner(0.6), corner(0.85)],
    );
    assert_near(&found, &[WHITE, WHITE, BLACK]);
}
