//! What edit mode draws and hit tests: frames turned and flipped, outlines, connection sites
//! and adjust handles on the slide.

use typecore_draw::Point;

use std::collections::BTreeMap;

use typecore_font::text_model::VerticalAnchor;
use typecore_model::element::{ElementKind, FrameContent, Locks};
use typecore_render::boxes::{
    edit::ElementGeometry, edit::Glue, edit::HitPart, edit::HitRule, edit::hits, edit::pick,
};
use typeslides_model::element::presentation;
use typeslides_model::schema::p;

use crate::slide::drawer_tests::picture::{BLIP, RECT, STRETCH, fixture, pic_xml, plain_png};
use crate::slide::{RenderOptions, Rendered, render_slide};
use crate::table::tests::{frame_at, tbl, tc, words};
use crate::test_support::{Fixture, rect_shape};

const FILL: &str =
    r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln><a:noFill/></a:ln>"#;
const LINE: &str =
    r#"<a:noFill/><a:ln w="38100"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#;
const E: i64 = 9525;

const RULE: HitRule = HitRule {
    tolerance: 2.0,
    unfilled_inside: false,
    templates: false,
};

fn drawn(fixture: Fixture) -> Rendered {
    render_slide(
        &fixture.deck(),
        0,
        &RenderOptions {
            edit_geometry: true,
            ..RenderOptions::default()
        },
    )
    .expect("a slide")
}

fn slide(shapes: String) -> Rendered {
    drawn(Fixture {
        slide: shapes,
        ..Fixture::default()
    })
}

/// A shape of preset `prst` at `(x, y, w, h)` px, `xfrm` holding its `a:xfrm` attributes and
/// `rest` its fill and line.
fn shape(id: u32, at: (i64, i64, i64, i64), prst: &str, xfrm: &str, rest: &str) -> String {
    rect_shape(id, at, "", rest)
        .replace("<a:xfrm>", &format!("<a:xfrm {xfrm}>"))
        .replace(r#"prst="rect""#, &format!(r#"prst="{prst}""#))
}

fn close(a: Point, b: (f64, f64)) -> bool {
    (a.x - b.0).abs() < 1e-6 && (a.y - b.1).abs() < 1e-6
}

fn only(r: &Rendered) -> &ElementGeometry {
    assert_eq!(r.elements.len(), 1, "{:?}", r.elements);
    &r.elements[0]
}

#[test]
fn nothing_is_recorded_unless_asked() {
    let r = render_slide(
        &Fixture {
            slide: rect_shape(2, (10, 10, 20, 20), "", FILL),
            ..Fixture::default()
        }
        .deck(),
        0,
        &RenderOptions::default(),
    )
    .unwrap();
    assert!(r.elements.is_empty());
}

#[test]
fn a_turned_and_flipped_frame_has_its_corners_and_handle_where_it_is_drawn() {
    let r = slide(shape(
        2,
        (100, 50, 200, 100),
        "rect",
        r#"rot="5400000" flipH="1""#,
        FILL,
    ));
    let e = only(&r);
    assert_eq!((e.key.as_str(), e.top.as_str()), ("slide/0", "slide/0"));
    assert_eq!(e.kind, ElementKind::Shape);
    assert!(e.own_part && e.frame.flip_h && !e.frame.flip_v);
    assert_eq!(e.frame.rotation, 90.0);
    // A quarter turn clockwise about the centre (200, 100): the top left corner goes to the
    // top right of the turned box.
    let corners = e.corners();
    for (c, want) in
        corners
            .iter()
            .zip([(250.0, 0.0), (250.0, 200.0), (150.0, 200.0), (150.0, 0.0)])
    {
        assert!(close(*c, want), "{corners:?}");
    }
    assert!(close(e.centre(), (200.0, 100.0)));
    // The top edge's middle, and the handle 20 px beyond it away from the centre.
    let (top, handle) = e.rotation_handle(20.0);
    assert!(
        close(top, (250.0, 100.0)) && close(handle, (270.0, 100.0)),
        "{top:?} {handle:?}"
    );
}

/// The rotation handle of a 200 x 100 px shape at (100, 50) with `xfrm` attributes, 20 px
/// beyond its edge.
fn handle_of(xfrm: &str) -> (Point, Point) {
    let r = slide(shape(2, (100, 50, 200, 100), "rect", xfrm, FILL));
    only(&r).rotation_handle(20.0)
}

#[test]
fn a_vertical_flip_turns_the_rotation_handle_to_the_bottom_edge() {
    // The centre is (200, 100); the box stands where it is and its top is drawn at the bottom.
    let (edge, handle) = handle_of(r#"flipV="1""#);
    assert!(
        close(edge, (200.0, 150.0)) && close(handle, (200.0, 170.0)),
        "{edge:?} {handle:?}"
    );
    // Both flips turn the top to the bottom too.
    let (edge, handle) = handle_of(r#"flipH="1" flipV="1""#);
    assert!(
        close(edge, (200.0, 150.0)) && close(handle, (200.0, 170.0)),
        "{edge:?} {handle:?}"
    );
}

#[test]
fn a_horizontal_flip_leaves_the_rotation_handle_on_the_top_edge() {
    let (edge, handle) = handle_of(r#"flipH="1""#);
    assert!(
        close(edge, (200.0, 50.0)) && close(handle, (200.0, 30.0)),
        "{edge:?} {handle:?}"
    );
}

#[test]
fn a_turned_flip_carries_the_rotation_handle_to_where_the_top_is_drawn() {
    // A quarter turn clockwise: the top edge faces right, the bottom edge faces left.
    let (edge, handle) = handle_of(r#"rot="5400000""#);
    assert!(close(edge, (250.0, 100.0)) && close(handle, (270.0, 100.0)));
    let (edge, handle) = handle_of(r#"rot="5400000" flipV="1""#);
    assert!(
        close(edge, (150.0, 100.0)) && close(handle, (130.0, 100.0)),
        "{edge:?} {handle:?}"
    );
    let (edge, handle) = handle_of(r#"rot="5400000" flipH="1" flipV="1""#);
    assert!(
        close(edge, (150.0, 100.0)) && close(handle, (130.0, 100.0)),
        "{edge:?} {handle:?}"
    );
    let (edge, handle) = handle_of(r#"rot="5400000" flipH="1""#);
    assert!(close(edge, (250.0, 100.0)) && close(handle, (270.0, 100.0)));

    // 30 degrees: the top edge faces (sin 30, -cos 30) from the centre, 50 px away, and the
    // bottom edge the opposite way.
    let (s, c) = (0.5_f64, 3.0_f64.sqrt() / 2.0);
    let (edge, handle) = handle_of(r#"rot="1800000""#);
    assert!(
        close(edge, (200.0 + 50.0 * s, 100.0 - 50.0 * c))
            && close(handle, (200.0 + 70.0 * s, 100.0 - 70.0 * c)),
        "{edge:?} {handle:?}"
    );
    let (edge, handle) = handle_of(r#"rot="1800000" flipV="1""#);
    assert!(
        close(edge, (200.0 - 50.0 * s, 100.0 + 50.0 * c))
            && close(handle, (200.0 - 70.0 * s, 100.0 + 70.0 * c)),
        "{edge:?} {handle:?}"
    );
    let (edge, _) = handle_of(r#"rot="1800000" flipH="1""#);
    assert!(
        close(edge, (200.0 + 50.0 * s, 100.0 - 50.0 * c)),
        "{edge:?}"
    );
}

#[test]
fn a_box_with_no_height_has_its_rotation_handle_on_the_side_its_top_faces() {
    let flat = |xfrm: &str| {
        let r = slide(shape(2, (100, 50, 200, 0), "rect", xfrm, FILL));
        only(&r).rotation_handle(20.0)
    };
    let (edge, handle) = flat("");
    assert!(close(edge, (200.0, 50.0)) && close(handle, (200.0, 30.0)));
    let (edge, handle) = flat(r#"flipV="1""#);
    assert!(
        close(edge, (200.0, 50.0)) && close(handle, (200.0, 70.0)),
        "{edge:?} {handle:?}"
    );
    let (_, handle) = flat(r#"rot="5400000" flipV="1""#);
    assert!(close(handle, (180.0, 50.0)), "{handle:?}");
}

#[test]
fn a_flip_inside_a_flipped_group_turns_the_rotation_handle_back() {
    let group = |member_xfrm: &str| {
        let member = shape(3, (10, 10, 20, 20), "rect", member_xfrm, FILL);
        slide(format!(
            r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm flipV="1"><a:off x="{o}" y="{o}"/><a:ext cx="{x}" cy="{x}"/><a:chOff x="0" y="0"/><a:chExt cx="{x}" cy="{x}"/></a:xfrm></p:grpSpPr>{member}</p:grpSp>"#,
            o = 100 * E,
            x = 100 * E
        ))
    };
    // The group's box is (100, 100) to (200, 200); the member's is (10, 10) to (30, 30) in it,
    // which a vertical flip of the group puts at (110, 170) to (130, 190), centre (120, 180).
    let r = group("");
    let m = r.elements.iter().find(|e| e.key == "slide/0.0").unwrap();
    let (edge, handle) = m.rotation_handle(20.0);
    assert!(
        close(edge, (120.0, 190.0)) && close(handle, (120.0, 210.0)),
        "{edge:?} {handle:?}"
    );
    let r = group(r#"flipV="1""#);
    let m = r.elements.iter().find(|e| e.key == "slide/0.0").unwrap();
    let (edge, handle) = m.rotation_handle(20.0);
    assert!(
        close(edge, (120.0, 170.0)) && close(handle, (120.0, 150.0)),
        "{edge:?} {handle:?}"
    );
}

#[test]
fn a_group_member_is_framed_through_the_groups_scale_under_the_group() {
    let member = rect_shape(3, (10, 10, 20, 20), "", FILL);
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{o}" y="{o}"/><a:ext cx="{x}" cy="{x}"/><a:chOff x="0" y="0"/><a:chExt cx="{c}" cy="{c}"/></a:xfrm></p:grpSpPr>{member}</p:grpSp>"#,
        o = 100 * E,
        x = 200 * E,
        c = 100 * E
    );
    let r = slide(group);
    let [g, m] = r.elements.as_slice() else {
        panic!("{:?}", r.elements);
    };
    assert_eq!((g.kind, g.key.as_str()), (ElementKind::Group, "slide/0"));
    assert_eq!((m.key.as_str(), m.top.as_str()), ("slide/0.0", "slide/0"));
    // Twice the size from the group's corner.
    for (c, want) in m.corners().iter().zip([
        (120.0, 120.0),
        (160.0, 120.0),
        (160.0, 160.0),
        (120.0, 160.0),
    ]) {
        assert!(close(*c, want), "{:?}", m.corners());
    }
    // A press lands on the member, never on the group itself.
    let hit = pick(&r.elements, 140.0, 140.0, &RULE).unwrap();
    assert_eq!(hit.element.key, "slide/0.0");
    assert_eq!(pick(&r.elements, 110.0, 110.0, &RULE), None);
}

#[test]
fn a_press_is_tested_against_the_outline_not_the_box() {
    let r = slide(
        shape(2, (100, 100, 200, 100), "ellipse", "", FILL)
            + &shape(3, (400, 100, 100, 100), "triangle", "", FILL),
    );
    // The ellipse's box corner is outside the ellipse; its centre is inside.
    assert_eq!(pick(&r.elements, 105.0, 105.0, &RULE), None);
    let centre = pick(&r.elements, 200.0, 150.0, &RULE).unwrap();
    assert_eq!(
        (centre.element.key.as_str(), centre.part),
        ("slide/0", HitPart::Fill)
    );
    // Beside the triangle's apex (450, 100), inside its box.
    assert_eq!(pick(&r.elements, 410.0, 110.0, &RULE), None);
    assert_eq!(
        pick(&r.elements, 450.0, 190.0, &RULE).map(|h| h.element.key.as_str()),
        Some("slide/1")
    );
}

#[test]
fn a_line_is_hit_within_its_half_width_and_the_tolerance_and_its_unfilled_inside_by_rule() {
    // A 3 pt (4 px) line round an unfilled 100 px square.
    let r = slide(shape(2, (100, 100, 100, 100), "rect", "", LINE));
    let e = only(&r);
    assert!(!e.fills && (e.line_width - 4.0).abs() < 1e-9);
    // 2 px for the half width and 2 for the tolerance.
    assert_eq!(e.hit(Point::new(196.5, 150.0), &RULE), Some(HitPart::Line));
    assert_eq!(e.hit(Point::new(204.0, 150.0), &RULE), Some(HitPart::Line));
    assert_eq!(e.hit(Point::new(204.5, 150.0), &RULE), None);
    // The inside paints nothing: no hit, unless the rule counts it.
    assert_eq!(e.hit(Point::new(150.0, 150.0), &RULE), None);
    let inside = HitRule {
        unfilled_inside: true,
        ..RULE
    };
    assert_eq!(
        e.hit(Point::new(150.0, 150.0), &inside),
        Some(HitPart::Inside)
    );
}

#[test]
fn overlapping_shapes_are_hit_topmost_first_and_words_hit_their_text_area() {
    let words = r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>x</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let text_box = shape(
        4,
        (300, 300, 100, 50),
        "rect",
        "",
        "<a:noFill/><a:ln><a:noFill/></a:ln>",
    )
    .replace("</p:sp>", words);
    let r = slide(
        shape(2, (100, 100, 200, 200), "rect", "", FILL)
            + &shape(3, (150, 150, 200, 200), "rect", "", FILL)
            + &text_box,
    );
    let found: Vec<&str> = hits(&r.elements, 200.0, 200.0, &RULE)
        .iter()
        .map(|h| h.element.key.as_str())
        .collect();
    assert_eq!(found, ["slide/1", "slide/0"]);
    // The text box paints nothing, and its words' rectangle takes the press over the square
    // under it.
    let on_words = pick(&r.elements, 320.0, 320.0, &RULE).unwrap();
    assert_eq!(
        (on_words.element.key.as_str(), on_words.part),
        ("slide/2", HitPart::Text)
    );
}

#[test]
fn a_masters_shape_is_drawn_but_not_hit_unless_asked() {
    let r = drawn(Fixture {
        master: rect_shape(5, (0, 0, 50, 50), "", FILL),
        ..Fixture::default()
    });
    let e = only(&r);
    assert!(!e.own_part);
    assert_eq!(pick(&r.elements, 10.0, 10.0, &RULE), None);
    let templates = HitRule {
        templates: true,
        ..RULE
    };
    assert!(pick(&r.elements, 10.0, 10.0, &templates).is_some());
}

#[test]
fn a_table_is_hit_anywhere_in_the_box_it_is_drawn_in() {
    let table = tbl(
        ">",
        &[100, 100],
        &[(40, vec![tc("", &words("", "a")), tc("", &words("", "b"))])],
    );
    // The frame states 1 by 1 px; the table's columns and rows take 200 by 40.
    let r = slide(frame_at((50, 60), &table));
    let e = only(&r);
    assert_eq!(e.kind, ElementKind::Frame);
    assert_eq!((e.frame.width, e.frame.height), (200.0, 40.0));
    assert_eq!(e.holds, Some(FrameContent::Table));
    assert_eq!(
        pick(&r.elements, 249.0, 99.0, &RULE).map(|h| h.part),
        Some(HitPart::Fill)
    );
    assert_eq!(pick(&r.elements, 251.0, 99.0, &RULE), None);
    // It has no geometry of its own, and a connector is glued to it where a rectangle has its
    // sites.
    let sites = e.connection_sites();
    assert_eq!(sites.len(), 4);
    assert!(close(sites[2].at, (150.0, 100.0)), "{sites:?}");
}

#[test]
fn a_frame_is_told_apart_by_what_it_holds_and_no_other_element_holds_anything() {
    const C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
    const CX: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
    const DGM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
    let holds = |content: &str| {
        let deck = Fixture {
            slide: frame_at((50, 60), content),
            ..Fixture::default()
        }
        .deck();
        let tree = deck.slides[0].slide.c_sld.as_deref();
        let frame = tree.and_then(|c| c.sp_tree.as_deref()).map(|t| &t.choice);
        match frame.map(Vec::as_slice) {
            Some([p::GroupShapeChoiceChoice::GraphicFrame(f)]) => {
                FrameContent::of(presentation::frame_view(f).graphic)
            }
            other => panic!("one graphic frame: {other:?}"),
        }
    };
    for (content, held) in [
        (
            tbl(">", &[100], &[(40, vec![tc("", &words("", "a"))])]),
            FrameContent::Table,
        ),
        (
            format!(r#"<c:chart xmlns:c="{C}" r:id="rId5"/>"#),
            FrameContent::Chart,
        ),
        (
            format!(r#"<cx:chart xmlns:cx="{CX}" r:id="rId9"/>"#),
            FrameContent::ExtendedChart,
        ),
        (
            format!(
                r#"<dgm:relIds xmlns:dgm="{DGM}" r:dm="rId5" r:lo="rId6" r:qs="rId7" r:cs="rId8"/>"#
            ),
            FrameContent::Diagram,
        ),
        (String::new(), FrameContent::Other),
    ] {
        assert_eq!(holds(&content), held, "{content}");
    }
    assert_eq!(FrameContent::of(None), FrameContent::Other);
    let r = slide(rect_shape(2, (10, 10, 50, 50), "", FILL));
    assert_eq!(only(&r).holds, None);
}

#[test]
fn connection_sites_turn_and_mirror_with_the_shape() {
    // rect's sites: top middle (3cd4, up), left middle (cd2), bottom middle (cd4), right (0).
    let r = slide(shape(
        2,
        (100, 50, 200, 100),
        "rect",
        r#"rot="5400000""#,
        FILL,
    ));
    let sites = only(&r).connection_sites();
    assert_eq!(sites.len(), 4);
    // Turned a quarter, the top middle (200, 50) stands at (250, 100) and faces right.
    assert!(close(sites[0].at, (250.0, 100.0)), "{sites:?}");
    assert!((sites[0].angle - 0.0).abs() < 1e-6 || (sites[0].angle - 360.0).abs() < 1e-6);
    // The right middle (300, 100) stands at (200, 200) and faces down.
    assert!(close(sites[3].at, (200.0, 200.0)) && (sites[3].angle - 90.0).abs() < 1e-6);

    // Flipped across, an unturned shape's left site faces right where its right one was.
    let flipped = slide(shape(2, (100, 50, 200, 100), "rect", r#"flipH="1""#, FILL));
    let sites = only(&flipped).connection_sites();
    assert!(
        close(sites[1].at, (300.0, 100.0)) && sites[1].angle.abs() < 1e-6,
        "{sites:?}"
    );
}

#[test]
fn a_site_lies_on_the_drawn_outline_and_faces_out_of_it() {
    // An ellipse turned 30 degrees, its eight sites.
    let r = slide(shape(
        2,
        (100, 100, 300, 120),
        "ellipse",
        r#"rot="1800000""#,
        FILL,
    ));
    let e = only(&r);
    let sites = e.connection_sites();
    assert_eq!(sites.len(), 8);
    for site in &sites {
        let (s, c) = libm::sincos(site.angle.to_radians());
        let near = |d: f64| Point::new(site.at.x + c * d, site.at.y + s * d);
        assert_eq!(e.hit(near(-1.0), &RULE), Some(HitPart::Fill), "{site:?}");
        assert_eq!(e.hit(near(3.0), &RULE), None, "{site:?}");
    }
}

#[test]
fn a_connector_names_the_shapes_it_is_glued_to_by_the_ids_their_records_carry() {
    let r = slide(
        [
            &shape(2, (100, 50, 200, 100), "rect", r#"rot="5400000""#, FILL),
            r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name="c"/><p:cNvCxnSpPr>"#,
            r#"<a:endCxn id="2" idx="3"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr>"#,
            &format!(
                r#"<a:xfrm><a:off x="0" y="0"/><a:ext cx="{0}" cy="{0}"/>"#,
                200 * E
            ),
            r#"</a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom>"#,
            r#"<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
            r#"</p:spPr></p:cxnSp>"#,
        ]
        .concat(),
    );
    let [shape, connector] = &r.elements[..] else {
        panic!("{:?}", r.elements);
    };
    assert_eq!((shape.id, shape.glue), (Some(2), [None, None]));
    let glue = Glue { shape: 2, site: 3 };
    assert_eq!(
        (connector.id, connector.glue),
        (Some(3), [None, Some(glue)])
    );
    // The end stands at the site, which follows the shape to any frame.
    let end = shape.site_in(glue.site, &shape.frame).unwrap();
    assert!(close(end, (200.0, 200.0)), "{end:?}");
    let mut moved = shape.frame;
    moved.x += 30.0;
    moved.width = 100.0;
    let end = shape.site_in(glue.site, &moved).unwrap();
    assert!(close(end, (180.0, 150.0)), "{end:?}");
    assert_eq!(shape.site_in(4, &shape.frame), None);
    // Nothing is glued to a connector, whatever sites its preset lists.
    assert!(connector.connection_sites().is_empty());
}

#[test]
fn adjust_handles_stand_on_the_slide_and_a_drag_sets_the_value_turned_or_not() {
    let r = slide(shape(2, (100, 50, 200, 100), "roundRect", "", FILL));
    let e = only(&r);
    let handles = e.adjust_handles();
    assert_eq!(handles.len(), 1);
    // x1 = ss * adj / 100000 = 100 * 16667 / 100000 px from the left, on the top edge.
    assert!(close(handles[0].at, (116.667, 50.0)), "{:?}", handles[0].at);
    let moved = e.adjust_to(0, Point::new(120.0, 50.0)).unwrap();
    assert_eq!(moved.get("adj"), Some(&20000.0));

    let turned = slide(shape(
        2,
        (100, 50, 200, 100),
        "roundRect",
        r#"rot="5400000""#,
        FILL,
    ));
    let t = only(&turned);
    let at = t.adjust_handles()[0].at;
    // The unturned handle's point turned a quarter about (200, 100).
    assert!(close(at, (250.0, 16.667)), "{at:?}");
    // Dragged 3.333 px further along the turned top edge: the same value as above.
    let moved = t.adjust_to(0, Point::new(250.0, 20.0)).unwrap();
    assert_eq!(moved.get("adj"), Some(&20000.0));
}

#[test]
fn a_placeholder_taking_its_frame_from_the_slide_layout_says_so() {
    let ph = r#"<p:ph type="title"/>"#;
    let bare = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="t"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>x</a:t></a:r></a:p></p:txBody></p:sp>"#
    );
    let r = drawn(Fixture {
        layout: rect_shape(5, (40, 30, 300, 60), ph, FILL),
        slide: bare + &rect_shape(3, (10, 10, 20, 20), "", FILL),
        ..Fixture::default()
    });
    let [title, own] = r.elements.as_slice() else {
        panic!("{:?}", r.elements);
    };
    assert!(title.own_part && title.frame_inherited);
    assert_eq!((title.frame.x, title.frame.width), (40.0, 300.0));
    assert!(!own.frame_inherited);
}

#[test]
fn every_locking_type_states_its_flags_and_an_element_stating_none_is_unlocked() {
    let locked = rect_shape(2, (10, 10, 20, 20), "", FILL).replace(
        "<p:cNvSpPr/>",
        r#"<p:cNvSpPr><a:spLocks noRot="1" noAdjustHandles="1" noResize="1" noMove="0" noSelect="1" noChangeAspect="1" noTextEdit="1"/></p:cNvSpPr>"#,
    );
    let connector = format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name="c"/><p:cNvCxnSpPr><a:cxnSpLocks noMove="1" noChangeArrowheads="1"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{x}" cy="{x}"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom>{LINE}</p:spPr></p:cxnSp>"#,
        x = 50 * E
    );
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="4" name="g"/><p:cNvGrpSpPr><a:grpSpLocks noUngrp="1" noRot="1"/></p:cNvGrpSpPr><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{x}" cy="{x}"/><a:chOff x="0" y="0"/><a:chExt cx="{x}" cy="{x}"/></a:xfrm></p:grpSpPr>{member}</p:grpSp>"#,
        x = 100 * E,
        member = rect_shape(5, (60, 60, 10, 10), "", FILL)
    );
    let table = tbl(">", &[100], &[(40, vec![tc("", &words("", "a"))])]).to_string();
    let frame = frame_at((300, 300), &table).replace(
        "<p:cNvGraphicFramePr/>",
        r#"<p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1" noDrilldown="1"/></p:cNvGraphicFramePr>"#,
    );
    let r = slide(locked + &connector + &group + &frame + &rect_shape(6, (0, 0, 5, 5), "", FILL));
    let by = |key: &str| r.elements.iter().find(|e| e.key == key).unwrap().locks;
    assert_eq!(
        by("slide/0"),
        Locks {
            no_rot: true,
            no_adjust_handles: true,
            no_resize: true,
            no_select: true,
            no_change_aspect: true,
            no_text_edit: true,
            ..Locks::default()
        }
    );
    assert_eq!(
        by("slide/1"),
        Locks {
            no_move: true,
            no_change_arrowheads: true,
            ..Locks::default()
        }
    );
    assert_eq!(
        by("slide/2"),
        Locks {
            no_ungrp: true,
            no_rot: true,
            ..Locks::default()
        }
    );
    // A member states its own locks, not its group's.
    assert_eq!(by("slide/2.0"), Locks::default());
    assert_eq!(
        by("slide/3"),
        Locks {
            no_grp: true,
            no_drilldown: true,
            ..Locks::default()
        }
    );
    assert_eq!(by("slide/4"), Locks::default());
}

#[test]
fn an_element_holding_content_the_schema_does_not_declare_is_preserved() {
    let kept = rect_shape(2, (10, 10, 20, 20), "", FILL).replace(
        "</p:spPr>",
        r#"</p:spPr><x:unknown xmlns:x="urn:example:unknown"/>"#,
    );
    let r = slide(kept + &rect_shape(3, (40, 10, 20, 20), "", FILL));
    let [kept, plain] = r.elements.as_slice() else {
        panic!("{:?}", r.elements);
    };
    assert!(kept.preserved);
    assert!(!plain.preserved);
}

#[test]
fn an_element_read_from_the_fallback_of_alternate_content_kept_as_written_is_preserved() {
    let alternate = format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:x="urn:example:unknown" Requires="x">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
        rect_shape(2, (10, 10, 20, 20), "", FILL),
        rect_shape(2, (10, 10, 20, 20), "", FILL),
    );
    let r = slide(alternate + &rect_shape(3, (40, 10, 20, 20), "", FILL));
    let [kept, plain] = r.elements.as_slice() else {
        panic!("{:?}", r.elements);
    };
    assert!(kept.preserved);
    assert!(!plain.preserved);
}

#[test]
fn the_outline_follows_new_adjust_values_and_its_own_values_give_its_outline() {
    let r = slide(shape(2, (100, 50, 200, 100), "roundRect", "", FILL));
    let e = only(&r);
    assert_eq!(e.outline_with(&e.adjust), e.outline());
    // The nearest outline point to the box's top left corner: the default radius rounds the
    // corner away; a zero radius draws the corner.
    let nearest = |parts: &[typecore_render::boxes::edit::OutlinePart]| {
        parts
            .iter()
            .flat_map(|p| p.points.iter())
            .map(|p| libm::hypot(p.x - 100.0, p.y - 50.0))
            .fold(f64::INFINITY, f64::min)
    };
    assert!(nearest(e.outline()) > 4.0, "{}", nearest(e.outline()));
    let square = BTreeMap::from([("adj".to_owned(), 0.0)]);
    assert!(nearest(&e.outline_with(&square)) < 1e-6);
    // The record itself keeps the values the slide states.
    assert!(nearest(e.outline()) > 4.0);
}

#[test]
fn a_table_frame_answers_its_cells_merges_spanning_and_turned_with_it() {
    let table = tbl(
        ">",
        &[100, 60],
        &[
            (
                40,
                vec![
                    tc(r#"gridSpan="2""#, &words("", "a")),
                    tc(r#"hMerge="1""#, &words("", "")),
                ],
            ),
            (
                30,
                vec![
                    tc("", &words("", "b")),
                    tc(
                        "",
                        &format!(r#"{}<a:tcPr marL="19050" anchor="ctr"/>"#, words("", "c")),
                    ),
                ],
            ),
        ],
    );
    let frame = |rot: &str| {
        frame_at((50, 60), &table)
            .replace(
                &format!(r#"<a:ext cx="{E}" cy="{E}"/>"#),
                &format!(r#"<a:ext cx="{}" cy="{}"/>"#, 160 * E, 70 * E),
            )
            .replace("<p:xfrm>", &format!("<p:xfrm {rot}>"))
    };
    let r = slide(frame(""));
    let e = only(&r);
    let cells: Vec<_> = e
        .cells
        .iter()
        .map(|c| {
            (
                c.row,
                c.column,
                c.rows,
                c.columns,
                c.rect.x,
                c.rect.y,
                c.rect.width,
                c.rect.height,
            )
        })
        .collect();
    assert_eq!(
        cells,
        vec![
            (0, 0, 1, 2, 0.0, 0.0, 160.0, 40.0),
            (1, 0, 1, 1, 0.0, 40.0, 100.0, 30.0),
            (1, 1, 1, 1, 100.0, 40.0, 60.0, 30.0),
        ]
    );
    // The margin before the words and where they stand: 0.1 in and the top where none is stated.
    let tenths = |px: f64| (px * 10.0).round() / 10.0;
    let words = e.cells.iter().map(|c| (tenths(c.margin), c.anchor));
    let words: Vec<_> = words.collect();
    let (top, middle) = (VerticalAnchor::T, VerticalAnchor::Ctr);
    assert_eq!(words, vec![(9.6, top), (9.6, top), (2.0, middle)]);
    let at = |x, y| e.cell_at(Point::new(x, y)).map(|c| (c.row, c.column));
    // The merged cell covers both columns of the first row.
    assert_eq!(at(200.0, 70.0), Some((0, 0)));
    assert_eq!(at(120.0, 120.0), Some((1, 0)));
    assert_eq!(at(170.0, 120.0), Some((1, 1)));
    assert_eq!(at(220.0, 120.0), None);
    assert!(close(e.cell_corners(&e.cells[2])[2], (210.0, 130.0)));

    // Turned a half turn about its centre (130, 95), the last cell stands at the top left.
    let turned = slide(frame(r#"rot="10800000""#));
    let t = only(&turned);
    assert_eq!(
        t.cell_at(Point::new(60.0, 65.0)).map(|c| (c.row, c.column)),
        Some((1, 1))
    );
    // Nothing but a table frame has cells.
    let plain = slide(rect_shape(2, (10, 10, 20, 20), "", FILL));
    assert!(only(&plain).cells.is_empty());
}

/// A side stating `a:noFill` draws no line and one stating nothing is drawn black, so a side is
/// unlined only where the cells on both sides of it state none.
#[test]
fn a_tables_sides_without_a_line_are_those_both_cells_state_none_on() {
    let none = |sides: &[&str]| {
        let lines: String = sides
            .iter()
            .map(|side| format!("<a:{side}><a:noFill/></a:{side}>"))
            .collect();
        tc("", &format!("{}<a:tcPr>{lines}</a:tcPr>", words("", "a")))
    };
    let unlined = |first: &[&str], second: &[&str]| -> Vec<[(f64, f64); 2]> {
        let table = tbl(">", &[100, 60], &[(40, vec![none(first), none(second)])]);
        let framed = frame_at((50, 60), &table).replace(
            &format!(r#"<a:ext cx="{E}" cy="{E}"/>"#),
            &format!(r#"<a:ext cx="{}" cy="{}"/>"#, 160 * E, 40 * E),
        );
        let r = slide(framed);
        let all = only(&r).unlined().into_iter();
        all.map(|s| s.map(|p| (p.x, p.y))).collect()
    };
    assert!(unlined(&[], &[]).is_empty());
    assert!(unlined(&["lnR"], &[]).is_empty(), "the second draws it");
    assert_eq!(
        unlined(&["lnR", "lnB"], &["lnL"]),
        [
            [(150.0, 60.0), (150.0, 100.0)],
            [(50.0, 100.0), (150.0, 100.0)],
        ]
    );
}

#[test]
fn a_cell_whose_span_reaches_past_its_table_is_recorded_up_to_the_end_of_it() {
    let most = r#"rowSpan="2147483647" gridSpan="2147483647""#;
    let table = tbl(
        ">",
        &[100, 60],
        &[
            (40, vec![tc("", &words("", "a")), tc(most, &words("", "b"))]),
            (30, vec![tc("", &words("", "c")), tc("", &words("", "d"))]),
        ],
    );
    let r = slide(frame_at((50, 60), &table));
    let cells = only(&r).cells.iter();
    let spans: Vec<_> = cells
        .map(|c| ((c.row, c.column), (c.rows, c.columns)))
        .collect();
    assert_eq!(
        spans,
        vec![
            ((0, 0), (1, 1)),
            ((0, 1), (2, 1)),
            ((1, 0), (1, 1)),
            ((1, 1), (1, 1)),
        ]
    );
}

#[test]
fn a_picture_states_its_locks() {
    let pic = pic_xml((10, 10, 40, 20), BLIP, STRETCH, RECT).replace(
        "<p:cNvPicPr/>",
        r#"<p:cNvPicPr><a:picLocks noChangeAspect="1" noCrop="1" noRot="1"/></p:cNvPicPr>"#,
    );
    let r = drawn(fixture(pic, plain_png()));
    let e = only(&r);
    assert_eq!(e.kind, ElementKind::Picture);
    assert_eq!(
        e.locks,
        Locks {
            no_change_aspect: true,
            no_crop: true,
            no_rot: true,
            ..Locks::default()
        }
    );
}

/// PowerPoint 16.114 selected a shape whose custom geometry it draws as nothing by its words and
/// by nothing else: a click inside or on the line it would have had selected nothing, where a
/// valid unpainted shape was selected on its edge (`testing/powerpoint-probes/path-validity`,
/// `hit.py`). The shape stays among the slide's elements.
#[test]
fn a_shape_drawn_as_nothing_is_hit_by_its_words_alone() {
    let square = r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="0"/></a:lnTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo><a:close/>"#;
    let shape = |commands: &str, text: bool| {
        let body = if text {
            r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Words</a:t></a:r></a:p></p:txBody>"#
        } else {
            ""
        };
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Free"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100">{commands}</a:path></a:pathLst></a:custGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="38100"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr>{body}</p:sp>"#,
            100 * E,
            100 * E,
            200 * E,
            100 * E
        )
    };
    let valid = slide(shape(square, false));
    assert_eq!(
        pick(&valid.elements, 200.0, 150.0, &RULE).map(|h| h.part),
        Some(HitPart::Fill)
    );
    assert_eq!(
        pick(&valid.elements, 100.0, 150.0, &RULE).map(|h| h.part),
        Some(HitPart::Line)
    );

    let undrawn_square = format!("{square}<a:close/>");
    let nothing = slide(shape(&undrawn_square, false));
    assert_eq!(nothing.elements.len(), 1);
    assert!(pick(&nothing.elements, 200.0, 150.0, &RULE).is_none());
    assert!(pick(&nothing.elements, 100.0, 150.0, &RULE).is_none());

    let words = slide(shape(&undrawn_square, true));
    let hit = pick(&words.elements, 105.0, 105.0, &RULE).expect("the words");
    assert_eq!(hit.part, HitPart::Text);
    assert!(pick(&words.elements, 20.0, 20.0, &RULE).is_none());
}
