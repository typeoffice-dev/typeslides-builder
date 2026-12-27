//! Where the copy of a reflection stands and what its fade runs across, read off the pictures
//! PowerPoint 16.114 for Mac lays for them (`testing/powerpoint-probes/reflections`), in points.

use typecore_draw::{Affine, Item, Paint, Point};

use super::picture::{BLIP, STRETCH, fixture, pic_xml, plain_png, render};
use super::text::{Fonts, all, render_in};
use crate::slide::Rendered;
use crate::units::PX_PER_PT;

pub(super) const EMU_PER_PT: f64 = 12700.0;
pub(super) const RECT: &str = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
pub(super) const BLACK: &str = r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#;
pub(super) const EFFECT: &str = r#"<a:effectLst><a:reflection stA="80000" endPos="100000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/></a:effectLst>"#;

/// A path of the whole width of its shape's box, from `top` to `foot` hundredths of its height.
pub(super) fn band(top: u32, foot: u32) -> String {
    format!(
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100"><a:moveTo><a:pt x="0" y="{top}"/></a:moveTo><a:lnTo><a:pt x="100" y="{top}"/></a:lnTo><a:lnTo><a:pt x="100" y="{foot}"/></a:lnTo><a:lnTo><a:pt x="0" y="{foot}"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#
    )
}

pub(super) fn outline(points: f64) -> String {
    format!(
        r#"<a:ln w="{:.0}">{BLACK}<a:miter lim="800000"/></a:ln>"#,
        points * EMU_PER_PT
    )
}

/// A shape whose box is `of`, turned by `turn` degrees, `inner` stating its geometry, fill, line
/// and effects.
pub(super) fn shape(of: [f64; 4], turn: i64, inner: &str, text: &str) -> String {
    let [x, y, w, h] = of.map(|v| (v * EMU_PER_PT).round() as i64);
    let turn = turn * 60_000;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="S"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm rot="{turn}"><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>{inner}</p:spPr>{text}</p:sp>"#
    )
}

/// A text body without insets of a line for each of `sizes`, in points.
pub(super) fn words(anchor: &str, sizes: &[u32]) -> String {
    let lines: String = sizes
        .iter()
        .map(|size| {
            format!(
                r#"<a:p><a:r><a:rPr lang="en-US" sz="{}">{BLACK}</a:rPr><a:t>HHH</a:t></a:r></a:p>"#,
                size * 100
            )
        })
        .collect();
    format!(
        r#"<p:txBody><a:bodyPr lIns="0" tIns="0" rIns="0" bIns="0" anchor="{anchor}"/><a:lstStyle/>{lines}</p:txBody>"#
    )
}

/// Where the fades of the reflections of `drawn` begin and end down the slide, in points, in the
/// order they are drawn.
pub(super) fn fades(drawn: &Rendered) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for (at, item) in all(drawn) {
        let Item::Group(group) = item else { continue };
        let Some(mask) = group.mask.as_deref() else {
            continue;
        };
        let [Item::Group(laid)] = mask.items.as_slice() else {
            panic!("the fade laid on the copy");
        };
        let [Item::Path(path)] = laid.items.as_slice() else {
            panic!("one fade");
        };
        let Some(Paint::Linear(fade)) = path.fill.as_ref().map(|fill| &fill.paint) else {
            panic!("a straight fade");
        };
        let at = at.then(group.transform).then(laid.transform);
        let on_page = |p: Point| at.apply(p).y / PX_PER_PT;
        out.push((on_page(fade.start), on_page(fade.end)));
    }
    out
}

pub(super) fn assert_fades(drawn: &Rendered, expected: &[(f64, f64)], what: &str) {
    let ours = fades(drawn);
    assert!(
        ours.len() == expected.len()
            && ours
                .iter()
                .zip(expected)
                .all(|(a, b)| (a.0 - b.0).abs() < 0.3 && (a.1 - b.1).abs() < 0.3),
        "{what}: {ours:.2?}, not {expected:?}"
    );
}

/// The copy is turned over about the foot of the shape's path with the half of its line, and the
/// fade runs from there across the path and the lines of the words, 0.3 em over the first and
/// 0.6 em under the last.
#[test]
fn a_reflection_fades_across_the_outline_and_the_words() {
    let high = [60.0, 30.0, 600.0, 150.0];
    let low = [60.0, 30.0, 600.0, 100.0];
    let filled = format!("{RECT}{BLACK}{EFFECT}");
    let empty = format!("{RECT}{EFFECT}");
    let outlined = format!("{RECT}{BLACK}{}{EFFECT}", outline(24.0));
    let upper = format!("{}{BLACK}{EFFECT}", band(0, 50));
    let lower = format!("{}{BLACK}{EFFECT}", band(50, 100));
    let unpainted = format!("{}{EFFECT}", band(50, 100));
    let cases = [
        ("a filled box", high, &filled, String::new(), (180.0, 330.0)),
        (
            "words at the top",
            high,
            &empty,
            words("t", &[40]),
            (180.0, 342.0),
        ),
        (
            "words in the middle",
            high,
            &empty,
            words("ctr", &[40]),
            (180.0, 330.0),
        ),
        (
            "words at the foot",
            high,
            &empty,
            words("b", &[40]),
            (156.0, 330.0),
        ),
        (
            "three lines",
            high,
            &empty,
            words("t", &[40, 40, 40]),
            (162.0, 342.0),
        ),
        (
            "a small line over a large one",
            low,
            &empty,
            words("t", &[20, 40]),
            (130.0, 236.0),
        ),
        (
            "a large line over a small one",
            low,
            &empty,
            words("b", &[40, 20]),
            (118.0, 230.0),
        ),
        (
            "a line of 24 pt",
            high,
            &outlined,
            String::new(),
            (192.0, 366.0),
        ),
        (
            "a path in the upper half",
            high,
            &upper,
            String::new(),
            (105.0, 180.0),
        ),
        (
            "a path in the lower half",
            low,
            &lower,
            String::new(),
            (130.0, 180.0),
        ),
        (
            "words over an unpainted path",
            low,
            &unpainted,
            words("ctr", &[20]),
            (130.0, 198.0),
        ),
    ];
    let fonts = Fonts::new();
    for (what, of, inner, text, expected) in cases {
        assert_fades(
            &render_in(shape(of, 0, inner, &text), &fonts),
            &[expected],
            what,
        );
    }
}

/// A copy that does not turn with its shape is turned over about the foot of what the turned shape
/// covers on the page, its words with it.
#[test]
fn the_reflection_of_a_turned_shape_fades_down_the_page() {
    let away = EFFECT.replace(r#"dir="#, r#"dist="508000" dir="#);
    let inner = format!("{RECT}{away}");
    let of = [240.0, 40.0, 240.0, 80.0];
    let drawn = render_in(shape(of, 90, &inner, &words("t", &[40])), &Fonts::new());
    assert_fades(&drawn, &[(220.0, 504.0)], "words turned by a quarter");
}

/// `@algn` names a point of the path, not of the shape's box, and the fade begins at the end of
/// the copy that lies higher on the page.
#[test]
fn a_reflection_is_laid_about_a_point_of_the_path() {
    for (point, expected) in [
        ("tl", (55.0, 80.0)),
        ("ctr", (92.5, 117.5)),
        ("br", (130.0, 155.0)),
    ] {
        let half = EFFECT
            .replace("-100000", "-50000")
            .replace(r#"algn="bl""#, &format!(r#"algn="{point}""#));
        let inner = format!("{}{BLACK}{half}", band(50, 100));
        let of = [60.0, 30.0, 600.0, 100.0];
        assert_fades(
            &render_in(shape(of, 0, &inner, ""), &Fonts::new()),
            &[expected],
            point,
        );
    }
}

/// The fade begins half the distance before the copy, whatever way the copy goes, and as much
/// before it on the page for one that does not turn with its shape.
#[test]
fn a_distant_reflection_fades_from_the_line_it_is_turned_over_about() {
    let away = |degrees: u32| {
        let stated = format!(r#"dist="1016000" dir="{}""#, degrees * 60_000);
        EFFECT.replace(r#"dir="5400000""#, &stated)
    };
    let of = [260.0, 150.0, 200.0, 60.0];
    for (turn, degrees, expected) in [
        (0, 90, (250.0, 350.0)),
        (0, 0, (170.0, 270.0)),
        (0, 45, (226.6, 326.6)),
        (0, 270, (90.0, 190.0)),
        (20, 90, (282.4, 447.2)),
    ] {
        let inner = format!("{RECT}{BLACK}{}", away(degrees));
        assert_fades(
            &render_in(shape(of, turn, &inner, ""), &Fonts::new()),
            &[expected],
            &format!("turned by {turn}, along {degrees}"),
        );
    }
}

/// The highlight of a run, its letters and the line under them each lay their own shadow, in that
/// order, so that the letters' falls on the highlight and the line's on the letters.
#[test]
fn the_parts_of_a_run_cast_their_shadows_on_one_another() {
    let run = format!(
        r#"<a:rPr lang="en-US" sz="6000" u="sng">{BLACK}<a:effectLst><a:outerShdw dist="127000" dir="2700000"><a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst><a:highlight><a:srgbClr val="FFC000"/></a:highlight></a:rPr>"#
    );
    let text = format!(
        r#"<p:txBody><a:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"/><a:lstStyle/><a:p><a:r>{run}<a:t>HHH</a:t></a:r></a:p></p:txBody>"#
    );
    let drawn = render_in(
        shape([60.0, 30.0, 600.0, 150.0], 0, RECT, &text),
        &Fonts::new(),
    );
    // What is drawn of each part: its shadow, a filtered copy of it, then the part. The page
    // itself is the first box.
    let mut order = Vec::new();
    for (_, item) in all(&drawn) {
        match item {
            Item::Group(group) if group.filter.is_some() => order.push("shadow"),
            Item::Glyphs(_) => order.push("letters"),
            Item::Path(_) => order.push("box"),
            _ => {}
        }
    }
    assert_eq!(
        order,
        [
            "box", "shadow", "box", "box", "shadow", "letters", "letters", "shadow", "box", "box"
        ]
    );
}

/// The line of a picture lies outside it whole, and a line's own outline is the path it follows.
#[test]
fn the_reflections_of_a_picture_and_of_a_line_count_their_lines() {
    let connector = format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="2" name="L"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="762000" y="381000"/><a:ext cx="7620000" cy="1905000"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom>{}{EFFECT}</p:spPr></p:cxnSp>"#,
        outline(12.0)
    );
    let drawn = render_in(connector, &Fonts::new());
    assert_fades(&drawn, &[(186.0, 348.0)], "a line of 12 pt");
    let framed = format!("{RECT}{}{EFFECT}", outline(24.0));
    let picture = pic_xml((80, 40, 800, 200), BLIP, STRETCH, &framed);
    let drawn = render(&fixture(picture, plain_png()));
    assert_fades(&drawn, &[(204.0, 402.0)], "a picture with a line of 24 pt");
}

/// A shadow turned over stands under the foot of the path and of its line as a reflection does.
#[test]
fn a_scaled_shadow_is_laid_about_the_outline() {
    let shadow = r#"<a:effectLst><a:outerShdw sy="-100000" algn="bl" rotWithShape="0"><a:srgbClr val="808080"/></a:outerShdw></a:effectLst>"#;
    for (inner, foot) in [
        (format!("{}{BLACK}{shadow}", band(0, 50)), 80.0),
        (format!("{RECT}{BLACK}{}{shadow}", outline(24.0)), 142.0),
    ] {
        let drawn = render_in(
            shape([60.0, 30.0, 600.0, 100.0], 0, &inner, ""),
            &Fonts::new(),
        );
        let turned: Vec<Affine> = all(&drawn)
            .into_iter()
            .filter_map(|(at, item)| match item {
                Item::Group(group) if group.transform.matrix()[3] < 0.0 => {
                    Some(at.then(group.transform))
                }
                _ => None,
            })
            .collect();
        let [at] = turned.as_slice() else {
            panic!("one shadow turned over, not {}", turned.len());
        };
        // The point it is turned over about stays where it is: the foot, from the box's top.
        let own = (foot - 30.0) * PX_PER_PT;
        let there = at.apply(Point::new(0.0, own)).y / PX_PER_PT;
        assert!((there - foot).abs() < 1e-6, "{there} for {foot}");
    }
}
