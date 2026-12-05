//! What a line drawn on the pixels takes with it: its arrowheads and the
//! mask splitting it into compound lines, a compound inset line's rule, a
//! line in a 3D scene, and a geometry that does not stretch with its box
//! (`testing/powerpoint-probes/axis-edges`, `remaining` and `residue`).

use typecore_draw::{Coverage, EdgeMode, Group, Item, LineJoin, PathItem, Rect};

use super::*;
use crate::test_support::{Fixture, rect_shape};

fn solid(hex: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{hex}"/></a:solidFill>"#)
}

/// The items of the slide's last item, a shape's or a connector's group.
fn shape_items(slide: String) -> Vec<Item> {
    let drawn = render_slide(
        &Fixture {
            slide,
            ..Fixture::default()
        }
        .deck(),
        0,
        &RenderOptions::default(),
    )
    .expect("a slide");
    let Some(Item::Group(g)) = drawn.list.items.last() else {
        panic!("the shape's group");
    };
    g.items.clone()
}

/// Every group under `items` that moves with a line, and every stroked
/// path item, depth first.
fn walk<'a>(items: &'a [Item], groups: &mut Vec<&'a Group>, lines: &mut Vec<&'a PathItem>) {
    for item in items {
        match item {
            Item::Path(p) if p.stroke.is_some() => lines.push(p),
            Item::Group(g) => {
                if g.snap.is_some() {
                    groups.push(g);
                }
                walk(&g.items, groups, lines);
            }
            _ => {}
        }
    }
}

fn line_xml(attrs: &str, inner: &str) -> String {
    format!(
        r#"<a:ln w="12700"{attrs}>{}{inner}</a:ln>"#,
        solid("000000")
    )
}

/// PowerPoint moves a connector's arrowheads with its line, and the mask
/// that stops the line under them (`remaining`: straight connectors with a
/// tail, 1183 and 904 differing pixels a row before).
#[test]
fn a_connectors_arrowheads_and_mask_move_with_its_line() {
    let connector = format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name="c3"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="95250" y="95250"/><a:ext cx="381000" cy="0"/></a:xfrm><a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom>{}</p:spPr></p:cxnSp>"#,
        line_xml("", r#"<a:tailEnd type="triangle"/>"#)
    );
    let items = shape_items(connector);
    let (mut groups, mut lines) = (Vec::new(), Vec::new());
    walk(&items, &mut groups, &mut lines);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].edges, EdgeMode::Anchored);
    // The line's own group, carrying the mask, and the head's.
    assert_eq!(groups.len(), 2, "{groups:?}");
    assert!(groups[0].mask.is_some());
    assert!(groups[1].mask.is_none());
    assert!(!groups[1].items.is_empty());
    for group in &groups {
        let snap = group.snap.as_deref().expect("a snap");
        assert_eq!(snap.edges, EdgeMode::Anchored);
        assert_eq!(snap.path, lines[0].path);
        assert_eq!(snap.width, 4.0 / 3.0);
    }
}

/// A compound line's bands lie where PowerPoint puts one line of its width,
/// its gaps with them (`remaining` and `residue`: compound connectors and
/// rectangles' lines).
#[test]
fn a_compound_line_and_its_mask_move_together() {
    let slide = rect_shape(
        2,
        (10, 20, 100, 50),
        "",
        &format!("<a:noFill/>{}", line_xml(r#" cmpd="dbl""#, "")),
    );
    let items = shape_items(slide);
    let (mut groups, mut lines) = (Vec::new(), Vec::new());
    walk(&items, &mut groups, &mut lines);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].edges, EdgeMode::Crisp);
    assert_eq!(groups.len(), 1);
    assert!(groups[0].mask.is_some());
    let snap = groups[0].snap.as_deref().expect("a snap");
    assert_eq!(snap.edges, EdgeMode::Crisp);
    assert_eq!(snap.frame, Some(Rect::new(0.0, 0.0, 100.0, 50.0)));
}

/// A compound inset line on a rectangle is drawn on the inset path a whole
/// pixel further in than one line, its gaps cut, its corners square
/// (`remaining`: compound inset lines, which drew no gap before).
#[test]
fn a_compound_inset_line_is_split_and_square_cornered() {
    let slide = rect_shape(
        2,
        (10, 20, 100, 50),
        "",
        &format!(
            "<a:noFill/>{}",
            line_xml(r#" algn="in" cmpd="thickThin""#, "")
        ),
    );
    let items = shape_items(slide);
    let (mut groups, mut lines) = (Vec::new(), Vec::new());
    walk(&items, &mut groups, &mut lines);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].edges, EdgeMode::InsetCompound);
    assert_eq!(
        lines[0].stroke.as_ref().map(|s| s.join),
        Some(LineJoin::Miter)
    );
    assert_eq!(groups.len(), 1);
    assert!(groups[0].mask.is_some());
    assert!(groups[0].clip.is_none());
    assert_eq!(
        groups[0].snap.as_deref().map(|s| s.edges),
        Some(EdgeMode::InsetCompound)
    );
}

/// PowerPoint renders a shape in a 3D scene on whole pixels of its own:
/// its line, inset or centred, lies about the edge (`residue`: lines on
/// unfilled rectangles with a 3D scene).
#[test]
fn a_line_in_a_3d_scene_is_drawn_about_its_edge() {
    let scene = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d/>"#;
    for attrs in [r#" algn="in""#, ""] {
        let slide = rect_shape(
            2,
            (10, 20, 100, 50),
            "",
            &format!("<a:noFill/>{}{scene}", line_xml(attrs, "")),
        );
        let items = shape_items(slide);
        let (mut groups, mut lines) = (Vec::new(), Vec::new());
        walk(&items, &mut groups, &mut lines);
        assert_eq!(lines.len(), 1, "{attrs}");
        assert_eq!(lines[0].stroke.as_ref().map(|s| s.width()), Some(4.0 / 3.0));
        // Drawn from the scene's raster, by area.
        assert_eq!(
            lines[0].stroke.as_ref().map(|s| s.coverage),
            Some(Coverage::Area)
        );
        let b = lines[0].path.control_bounds();
        if attrs.is_empty() {
            assert_eq!(lines[0].edges, EdgeMode::Scene);
            assert_eq!((b.x, b.y, b.width, b.height), (0.0, 0.0, 100.0, 50.0));
        } else {
            // On the path the PDF strokes an inset line on (`residue2`).
            assert_eq!(lines[0].edges, EdgeMode::SceneInset);
            let by = 2.0 / 3.0 - 3048.0 / 9525.0;
            assert!((b.x - by).abs() < 1e-9 && (b.width - (100.0 - 2.0 * by)).abs() < 1e-9);
        }
    }
}

/// PowerPoint covers a shape's and a picture's line by eight samples a
/// pixel, and a line it draws as a filled outline (split into compound
/// lines, stopped under its arrowheads) by area (`coverage`).
#[test]
fn a_shapes_line_is_covered_by_samples() {
    let coverage = |slide: String| {
        let items = shape_items(slide);
        let (mut groups, mut lines) = (Vec::new(), Vec::new());
        walk(&items, &mut groups, &mut lines);
        lines
            .iter()
            .filter_map(|l| l.stroke.as_ref().map(|s| s.coverage))
            .collect::<Vec<_>>()
    };
    let shape = |line: String| rect_shape(2, (10, 20, 100, 50), "", &format!("<a:noFill/>{line}"));
    assert_eq!(coverage(shape(line_xml("", ""))), [Coverage::Eighths]);
    let turned = shape(line_xml("", "")).replace("<a:xfrm>", r#"<a:xfrm rot="1800000">"#);
    assert_eq!(coverage(turned), [Coverage::Eighths]);
    assert_eq!(
        coverage(shape(line_xml(r#" cmpd="dbl""#, ""))),
        [Coverage::Area]
    );
    let connector = format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name="c3"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="95250" y="95250"/><a:ext cx="381000" cy="0"/></a:xfrm><a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom>{}</p:spPr></p:cxnSp>"#,
        line_xml("", r#"<a:tailEnd type="triangle"/>"#)
    );
    assert_eq!(coverage(connector)[0], Coverage::Area);
}

/// A geometry whose sides follow the box's shorter side carries itself laid
/// out a unit wider and taller, so the raster lays it out in the box it
/// moves; one that stretches with its box carries nothing (`remaining`: a
/// cube's front face and a bevel's inner sides).
#[test]
fn a_geometry_that_does_not_stretch_carries_its_growth() {
    let shape = |prst: &str| {
        rect_shape(
            2,
            (10, 20, 100, 50),
            "",
            &format!("<a:noFill/>{}", line_xml("", "")),
        )
        .replace(r#"prst="rect""#, &format!(r#"prst="{prst}""#))
    };
    for prst in ["cube", "bevel", "rightArrow"] {
        let items = shape_items(shape(prst));
        let (mut groups, mut lines) = (Vec::new(), Vec::new());
        walk(&items, &mut groups, &mut lines);
        assert!(!lines.is_empty(), "{prst}");
        for line in &lines {
            let growth = line.growth.as_deref().expect("a growth");
            assert_eq!(growth.wider.elements().len(), line.path.elements().len());
            assert_eq!(growth.taller.elements().len(), line.path.elements().len());
            let b = growth.wider.control_bounds();
            assert!((b.x + b.width - 101.0).abs() < 1e-9, "{prst}: {b:?}");
        }
    }
    for prst in ["triangle", "rtTriangle"] {
        let items = shape_items(shape(prst));
        let (mut groups, mut lines) = (Vec::new(), Vec::new());
        walk(&items, &mut groups, &mut lines);
        assert!(lines.iter().all(|l| l.growth.is_none()), "{prst}");
    }
}

/// An inset line on geometry other than a rectangle lies on the geometry
/// moved in by half its width, uncut: a single one on convex geometry
/// fitted by its own box as a rectangle's is, a single one on geometry with
/// a corner bending in and a compound one on any placed by the frame, a
/// compound one split by its mask (`residue3`: twelve presets).
#[test]
fn an_inset_line_on_other_geometry_lies_on_the_geometry_moved_in() {
    let shape = |prst: &str, attrs: &str| {
        rect_shape(
            2,
            (10, 20, 100, 50),
            "",
            &format!(
                "<a:noFill/>{}",
                line_xml(&format!(r#" algn="in"{attrs}"#), "")
            ),
        )
        .replace(r#"prst="rect""#, &format!(r#"prst="{prst}""#))
    };
    for (prst, attrs, edges, masked) in [
        ("triangle", "", EdgeMode::Inset, false),
        ("hexagon", "", EdgeMode::Inset, false),
        ("rightArrow", "", EdgeMode::InsetShape, false),
        ("star5", "", EdgeMode::InsetShape, false),
        ("ellipse", r#" cmpd="dbl""#, EdgeMode::InsetShape, true),
    ] {
        let items = shape_items(shape(prst, attrs));
        let (mut groups, mut lines) = (Vec::new(), Vec::new());
        walk(&items, &mut groups, &mut lines);
        assert_eq!(lines.len(), 1, "{prst}");
        assert_eq!(lines[0].edges, edges, "{prst}");
        assert_eq!(groups.iter().any(|g| g.mask.is_some()), masked, "{prst}");
        // Moved in by half the width: a triangle's base from 50 to 50 - 2/3.
        let b = lines[0].path.control_bounds();
        assert!(b.y + b.height < 50.0 - 0.6, "{prst}: {b:?}");
    }
}
