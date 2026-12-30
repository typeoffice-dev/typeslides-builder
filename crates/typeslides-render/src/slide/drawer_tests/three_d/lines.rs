//! Connectors and shapes that are lines, with a 3-D scene and a 3-D format
//! (`testing/powerpoint-probes/three-d-kinds`, `lines` and `flats`).

use super::{
    AT, FRONT, Pixels, TURNED, connector, frame, group, line, raised, scene, shape, solid_fill,
};
use crate::grayscale::ColourMode;

/// The box of a level line.
const LEVEL: (i64, i64, i64, i64) = (300, 270, 200, 0);

fn deep() -> String {
    format!("{}{}", scene(TURNED), raised(40))
}

fn front() -> String {
    format!("{}{}", scene(FRONT), raised(0))
}

/// A connector of the preset `geometry` in the box `at` with `line` and `format`.
fn drawn(at: (i64, i64, i64, i64), geometry: &str, line: &str, format: &str) -> Pixels {
    Pixels::of(&connector(&format!(
        "{}{line}{format}",
        frame(at, "", geometry)
    )))
}

#[test]
fn a_connector_is_raised_as_a_shape_that_is_a_line() {
    let thick = line(12, "C00000", "");
    for (geometry, format) in [
        ("line", front()),
        ("line", deep()),
        ("bentConnector3", deep()),
        (
            "curvedConnector3",
            format!("{}{}", scene(FRONT), raised(20)),
        ),
    ] {
        let flat = drawn(AT, geometry, &thick, "");
        let own = drawn(AT, geometry, &thick, &format);
        let shape = Pixels::of(&shape(&format!(
            "{}{thick}{format}",
            frame(AT, "", geometry)
        )));
        assert_eq!(own.apart(&shape, 0), 0, "{geometry} {format}");
        assert!(own.apart(&flat, 8) > 500, "{geometry} {format}");
    }
}

#[test]
fn a_raised_line_ends_as_its_caps_do_and_shows_no_dash() {
    let raised = |rest: &str, attributes: &str| {
        let line = line(20, "C00000", rest).replace("<a:ln ", &format!("<a:ln {attributes} "));
        drawn(LEVEL, "line", &line, &front())
    };
    let flat = raised("", "");
    assert_eq!(flat.extent(), [300, 260, 499, 279]);
    assert_eq!(raised("", r#"cap="sq""#).extent(), [290, 260, 509, 279]);
    let round = raised("", r#"cap="rnd""#);
    assert_eq!(round.extent(), [290, 260, 509, 279]);
    assert!(round.is_paper(291, 261) && round.is_paper(508, 278));
    assert_eq!(raised(r#"<a:prstDash val="dash"/>"#, "").apart(&flat, 0), 0);
}

#[test]
fn a_raised_line_is_one_with_its_head() {
    let head = r#"<a:tailEnd type="triangle"/>"#;
    let raised = drawn(LEVEL, "line", &line(12, "C00000", head), &front());
    // The head is three lines long and wide.
    assert_eq!(raised.extent(), [300, 252, 499, 287]);
    // No bevel runs across the line where the head begins, and one runs along the head's sides.
    let (face, base) = (raised.at(440, 270), raised.at(464, 270));
    assert_eq!(face, base);
    assert_ne!(raised.at(465, 256), face);
}

#[test]
fn a_line_of_no_width_lies_flat_in_its_scene() {
    let thinnest = line(0, "4472C4", "");
    for camera in [FRONT, TURNED] {
        for geometry in ["line", "bentConnector3", "curvedConnector3"] {
            let [own, flat] = [raised(40), String::new()]
                .map(|format| drawn(AT, geometry, &thinnest, &(scene(camera) + &format)));
            let [x0, y0, x1, y1] = own.extent();
            assert!(x1 > x0 + 50 && y1 > y0 + 50, "{camera} {geometry}");
            assert_eq!(own.apart(&flat, 0), 0, "{camera} {geometry}");
        }
    }
}

#[test]
fn each_stripe_of_a_raised_compound_line_is_a_bar_of_its_own() {
    let double = line(20, "C00000", "").replace("<a:ln ", r#"<a:ln cmpd="dbl" "#);
    let open = drawn(LEVEL, "line", &double, &front());
    // Two stripes of a third of the line either side of a gap as wide.
    assert!(open.is_paper(400, 270) && !open.is_paper(400, 263) && !open.is_paper(400, 277));
    // Each is bevelled to its own middle: its upper edge is lighter than its lower one.
    let light = |y: usize| open.at(400, y).iter().map(|c| u32::from(*c)).sum::<u32>();
    assert!(light(261) > light(265) && light(274) > light(278), "bevels");
    // A closed shape's is one line.
    let closed = Pixels::of(&shape(&format!(
        "{}{}{double}{}",
        frame(AT, "", "rect"),
        solid_fill("4472C4"),
        front()
    )));
    assert!((292..308).all(|x| !closed.is_paper(x, 270)));
}

#[test]
fn a_scene_alone_turns_a_line_and_keeps_it_flat() {
    let dashed = line(12, "C00000", r#"<a:prstDash val="dash"/>"#);
    let turned = drawn(LEVEL, "line", &dashed, &scene(TURNED));
    let raised = drawn(LEVEL, "line", &dashed, &deep());
    let shown = |pixels: &Pixels| {
        pixels
            .bytes
            .chunks(4)
            .filter(|p| p[..3] != [255; 3])
            .count()
    };
    assert!(shown(&turned) > 1000 && shown(&turned) * 2 < shown(&raised));
    // Its dashes stay: the page shows along it.
    let middle = |x: usize| (200..340).any(|y| !turned.is_paper(x, y));
    let along: Vec<bool> = (310..490).map(middle).collect();
    assert!(along.windows(2).filter(|pair| pair[0] != pair[1]).count() >= 4);
    // A 3-D format without a scene raises nothing.
    let flat = drawn(LEVEL, "line", &dashed, "");
    assert_eq!(
        drawn(LEVEL, "line", &dashed, &raised_alone()).apart(&flat, 0),
        0
    );
}

/// A format no scene states a camera and lights for.
fn raised_alone() -> String {
    raised(40)
}

/// A half clear line is as clear on its face, its bevel and its sides, once.
#[test]
fn a_clear_line_is_one_layer_of_its_solid() {
    let clear = r#"<a:ln w="190500"><a:solidFill><a:srgbClr val="000000"><a:alpha val="50000"/></a:srgbClr></a:solidFill></a:ln>"#;
    let drawn = drawn(AT, "line", clear, &deep());
    let darkest = drawn
        .bytes
        .chunks(4)
        .map(|p| p[0].min(p[1]).min(p[2]))
        .min();
    assert!(darkest.is_some_and(|c| c >= 126), "{darkest:?}");
}

/// The camera of `isometricTopUp` turns what an element paints about the middle of it: of the
/// quarter an arc runs through, not of the box it is laid out in, and of a straight line as if it
/// reached half its width round the point it ends at.
#[test]
fn the_camera_looks_at_the_middle_of_what_is_painted() {
    let thick = line(40, "C00000", "");
    // The end of the line is the lower right corner of its box.
    for (geometry, past) in [("arc", None), ("line", Some((520.0, 360.0)))] {
        let flat = drawn(AT, geometry, &thick, "");
        let [x0, y0, x1, y1] = flat.extent().map(|v| v as f64);
        let (right, bottom) = past.unwrap_or((x1 + 1.0, y1 + 1.0));
        let (cx, cy) = ((x0 + right) / 2.0, (y0 + bottom) / 2.0);
        let shown = |(k, pixel): (usize, &[u8])| {
            (pixel[..3] != [255; 3]).then_some((k % flat.width, k / flat.width))
        };
        let places = flat.bytes.chunks(4).enumerate().filter_map(shown);
        let mut want = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for corner in places.flat_map(|(x, y)| [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]) {
            let (x, y) = (corner.0 as f64 - cx, corner.1 as f64 - cy);
            let (x, y) = (0.7084 * x + 0.7077 * y + cx, 0.4095 * y - 0.4086 * x + cy);
            want = [
                want[0].min(x),
                want[1].min(y),
                want[2].max(x),
                want[3].max(y),
            ];
        }
        let turned = drawn(AT, geometry, &thick, &scene("isometricTopUp"));
        let [x0, y0, x1, y1] = turned.extent();
        for (got, want) in [x0, y0, x1 + 1, y1 + 1].into_iter().zip(want) {
            assert!(
                (got as f64 - want).abs() < 1.9,
                "{geometry}: {got} for {want}"
            );
        }
    }
}

/// What a filled line bounds is raised half the line further out all round, and shows only what
/// the shape paints flat.
#[test]
fn a_filled_arc_is_raised_from_what_its_line_bounds() {
    let look = format!("{}{}", solid_fill("4472C4"), line(12, "C00000", ""));
    let arc = |format: &str| Pixels::of(&shape(&format!("{}{look}{format}", frame(AT, "", "arc"))));
    let raised = arc(&front());
    // A quarter from the middle of the top to the middle of the right side, about the middle of
    // the box. The chord closes it; what lies inside the chord is not raised.
    assert!(raised.is_paper(405, 262), "inside the chord");
    assert!(!raised.is_paper(470, 230), "the fill past the chord");
}

#[test]
fn a_level_and_an_upright_line_show_their_gradient() {
    let gradient = r#"<a:ln w="190500"><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="C00000"/></a:gs><a:gs pos="100000"><a:srgbClr val="4472C4"/></a:gs></a:gsLst><a:lin ang="0"/></a:gradFill></a:ln>"#;
    for format in [String::new(), front(), deep()] {
        let level = drawn(LEVEL, "line", gradient, &format);
        let upright = drawn((400, 200, 0, 140), "line", gradient, &format);
        for (name, pixels) in [("level", &level), ("upright", &upright)] {
            let coloured = |strongest: usize| {
                pixels
                    .bytes
                    .chunks(4)
                    .filter(|p| p[strongest] > 90 && p[2 - strongest] < p[strongest] / 2)
                    .count()
            };
            assert!(coloured(0) > 50 && coloured(2) > 50, "{name} {format}");
        }
    }
}

/// A connector bounds nothing its line could keep to the inside of.
#[test]
fn a_connector_whose_line_is_aligned_inside_is_drawn_about_its_path() {
    let centred = line(12, "C00000", "");
    let inside = centred.replace("<a:ln ", r#"<a:ln algn="in" "#);
    for (at, geometry) in [(AT, "line"), (LEVEL, "line"), (AT, "bentConnector3")] {
        for format in [String::new(), front()] {
            let want = drawn(at, geometry, &centred, &format);
            let got = drawn(at, geometry, &inside, &format);
            assert_eq!(got.apart(&want, 0), 0, "{geometry} {format}");
            assert_ne!(got.extent()[2], 0);
        }
    }
    // A shape that is a line has no inside either.
    let shape = Pixels::of(&shape(&format!("{}{inside}", frame(AT, "", "line"))));
    assert_ne!(shape.extent()[2], 0);
}

#[test]
fn a_connector_stands_in_its_groups_scene_as_a_shape_does() {
    let properties = format!(
        "{}{}{}",
        frame(AT, "", "line"),
        line(12, "C00000", ""),
        front()
    );
    let grouped = |child: &str| Pixels::of(&group(&scene("isometricTopUp"), child));
    let own = grouped(&connector(&properties));
    assert_eq!(own.apart(&grouped(&shape(&properties)), 0), 0);
    assert!(own.apart(&Pixels::of(&connector(&properties)), 8) > 500);
}

#[test]
fn a_print_in_grays_tones_a_line_in_its_scene() {
    let gray = |element: &str| Pixels::seen(element, None, ColourMode::Grayscale);
    let properties = |line: &str| format!("{}{line}{}", frame(AT, "", "line"), deep());
    let own = gray(&connector(&properties(&line(12, "C00000", ""))));
    assert!(own.apart(&gray(""), 8) > 500);
    assert!(
        own.bytes
            .chunks(4)
            .all(|p| p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1)
    );
    // One that states no line draws nothing in any tone.
    let none = "<a:ln><a:noFill/></a:ln>";
    assert_eq!(gray(&connector(&properties(none))).apart(&gray(""), 0), 0);
}
