//! The front of a turned solid whose geometry draws more than one path (`a:path@extrusionOk`,
//! `@fill`, `@stroke`).

use super::{AT, Pixels, TURNED, frame, line, scene, shape, solid_fill};

/// A box filled by one path and lined by another, `lined`, in hundredths of its size.
fn lined_apart(lined: [(i64, i64); 4]) -> String {
    let path = |attributes: &str, [first, rest @ ..]: [(i64, i64); 4]| {
        let to = rest.map(|(x, y)| format!(r#"<a:lnTo><a:pt x="{x}" y="{y}"/></a:lnTo>"#));
        let (x, y) = first;
        format!(
            r#"<a:path w="100" h="100" {attributes}><a:moveTo><a:pt x="{x}" y="{y}"/></a:moveTo>{}<a:close/></a:path>"#,
            to.concat()
        )
    };
    let whole = path(r#"stroke="0""#, [(0, 0), (100, 0), (100, 100), (0, 100)]);
    let preset = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
    let custom = format!(
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>{whole}{}</a:pathLst></a:custGeom>"#,
        path(r#"fill="none""#, lined)
    );
    frame(AT, "", "rect").replace(preset, &custom)
}

/// How many of the pixels about the middle of the front, half as wide and as high as the shape, are
/// not in its orange, lighter or darker, for a shape of `geometry` and `line` with blue sides.
fn off_front(geometry: &str, line: &str) -> usize {
    let element = shape(&format!(
        r#"{geometry}{}{line}{}<a:sp3d extrusionH="190500"><a:extrusionClr><a:srgbClr val="4472C4"/></a:extrusionClr></a:sp3d>"#,
        solid_fill("ED7D31"),
        scene(TURNED),
    ));
    let pixels = Pixels::of(&element);
    let (x, y, w, h) = AT;
    let within = |at: i64, size: i64| (at + size * 2 / 5) as usize..(at + size * 3 / 5) as usize;
    let orange = |x: usize, y: usize| {
        let [r, g, b] = pixels.at(x, y).map(i32::from);
        r > g + 20 && g > b
    };
    within(y, h)
        .flat_map(|y| within(x, w).map(move |x| (x, y)))
        .filter(|&(x, y)| !orange(x, y))
        .count()
}

#[test]
fn a_solid_of_several_paths_keeps_its_front() {
    for preset in [
        "smileyFace",
        "flowChartMultidocument",
        "flowChartInternalStorage",
        "horizontalScroll",
        "verticalScroll",
        "ribbon2",
    ] {
        assert_eq!(off_front(&frame(AT, "", preset), ""), 0, "{preset}");
    }
}

#[test]
fn a_line_that_is_a_path_of_its_own_cuts_no_hole_into_the_solid() {
    let within = [(20, 20), (80, 20), (80, 80), (20, 80)];
    let around = [(0, 0), (100, 0), (100, 100), (0, 100)];
    for lined in [within, around] {
        let geometry = lined_apart(lined);
        assert_eq!(off_front(&geometry, ""), 0, "{lined:?}");
        assert_eq!(off_front(&geometry, &line(3, "00B050", "")), 0, "{lined:?}");
    }
}
