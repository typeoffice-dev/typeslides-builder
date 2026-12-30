//! Where a 3D shape lands: `a:camera@zoom`, `a:sp3d@z`, a flipped frame and
//! a group's own scene, measured in PowerPoint 16.114
//! (`testing/powerpoint-probes/three-d-placement`).

use std::slice;

use typecore_draw::{Affine, Item, Rect, Surface};

use crate::slide::drawer_tests::text::Fonts;
use crate::slide::{RenderOptions, render_slide};
use crate::test_support::Fixture;
use typecore_render::effects::items_bbox;

const IN: i64 = 914_400;

fn scene(camera: &str, zoom: Option<u32>) -> String {
    let zoom = zoom.map_or(String::new(), |z| format!(r#" zoom="{z}""#));
    format!(
        r#"<a:scene3d><a:camera prst="{camera}"{zoom}/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#
    )
}

fn sp3d(z: Option<i64>, depth: i64) -> String {
    let z = z.map_or(String::new(), |z| format!(r#" z="{z}""#));
    format!(
        r#"<a:sp3d{z} extrusionH="{depth}"><a:extrusionClr><a:srgbClr val="C00000"/></a:extrusionClr></a:sp3d>"#
    )
}

/// A #808080 rectangle `(x, y, w, h)` inches carrying `three_d`, with the
/// frame attributes `xfrm`.
fn rect(id: u32, (x, y, w, h): (f64, f64, f64, f64), xfrm: &str, three_d: &str) -> String {
    let e = |v: f64| (v * IN as f64).round() as i64;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="s{id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm{xfrm}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="808080"/></a:solidFill><a:ln><a:noFill/></a:ln>{three_d}</p:spPr></p:sp>"#,
        e(x),
        e(y),
        e(w),
        e(h)
    )
}

fn drawn(shapes: &str) -> Rect {
    let fixture = Fixture {
        slide: shapes.to_string(),
        ..Fixture::default()
    };
    let rendered = render_slide(&fixture.deck(), 0, &RenderOptions::default()).expect("a slide");
    // The slide's background covers the page; the shapes are what else is drawn.
    rendered
        .list
        .items
        .iter()
        .filter_map(|item| items_bbox(slice::from_ref(item)))
        .filter(|b| !(b.x <= 0.0 && b.y <= 0.0 && b.width >= 960.0))
        .reduce(Rect::union)
        .expect("something drawn")
}

fn near(got: Rect, want: (f64, f64, f64, f64), tolerance: f64) -> bool {
    (got.x - want.0).abs() <= tolerance
        && (got.y - want.1).abs() <= tolerance
        && (got.x + got.width - want.2).abs() <= tolerance
        && (got.y + got.height - want.3).abs() <= tolerance
}

const BOX: (f64, f64, f64, f64) = (3.5, 2.75, 3.0, 2.0);

#[test]
fn a_zoom_scales_the_picture_about_the_shape_centre() {
    // isometricTopUp on the 3 by 2 inch rectangle extruded half an inch:
    // PowerPoint drew it over x 310 to 649 and y 262 to 496 px at 100 %,
    // 394 to 565 and 311 to 428 at 50 %, 140 to 819 and 165 to 633 at 200 %
    // (pixel spans of its 96 dpi picture, so the edges stand up to a pixel
    // inside these).
    let shape = |zoom| {
        rect(
            2,
            BOX,
            "",
            &(scene("isometricTopUp", zoom) + &sp3d(None, IN / 2)),
        )
    };
    let got = drawn(&shape(None));
    assert!(near(got, (310.0, 262.0, 650.0, 497.0), 1.5), "{got:?}");
    assert!(near(
        drawn(&shape(Some(50_000))),
        (394.0, 311.0, 566.0, 429.0),
        1.5
    ));
    assert!(near(
        drawn(&shape(Some(200_000))),
        (140.0, 165.0, 820.0, 634.0),
        1.5
    ));
}

#[test]
fn a_shapes_z_lifts_it_toward_the_viewer_before_the_camera() {
    // A z of one inch: unmoved under orthographicFront, 78 px up under
    // isometricTopUp (y 184 to 418), larger under perspectiveFront
    // (325 to 634 by 257 to 462).
    let shape = |camera| rect(2, BOX, "", &(scene(camera, None) + &sp3d(Some(IN), IN / 2)));
    let got = drawn(&shape("orthographicFront"));
    assert!(near(got, (336.0, 264.0, 624.0, 456.0), 1.0), "{got:?}");
    let got = drawn(&shape("isometricTopUp"));
    assert!(near(got, (310.0, 184.0, 650.0, 419.0), 1.5), "{got:?}");
    let got = drawn(&shape("perspectiveFront"));
    assert!(near(got, (325.0, 257.0, 635.0, 463.0), 1.5), "{got:?}");
}

#[test]
fn a_flipped_shape_shows_the_unflipped_ones_sides() {
    // PowerPoint drew the flipped rectangle under isometricTopUp pixel for
    // pixel as the unflipped one: its face is flipped before the camera.
    for flip in [r#" flipH="1""#, r#" flipV="1""#] {
        let shape = rect(
            2,
            BOX,
            flip,
            &(scene("isometricTopUp", None) + &sp3d(None, IN / 2)),
        );
        let got = drawn(&shape);
        assert!(
            near(got, (310.0, 262.0, 650.0, 497.0), 1.5),
            "{flip} {got:?}"
        );
    }
    // A right triangle flipped across: the camera sees the mirrored
    // triangle, whose picture is not the unflipped one's.
    let triangle = |flip: &str| {
        drawn(
            &rect(
                2,
                BOX,
                flip,
                &(scene("isometricTopUp", None) + &sp3d(None, IN / 2)),
            )
            .replace(r#"prst="rect""#, r#"prst="rtTriangle""#),
        )
    };
    let (plain, flipped) = (triangle(""), triangle(r#" flipH="1""#));
    assert_ne!(plain, flipped);
}

/// Two rectangles extruded in a group 6 by 3 inches at (2, 2) stating
/// `group_scene`, the left one stating `left_scene` of its own.
fn group(group_scene: &str, left_scene: &str, xfrm: &str) -> String {
    let e = |v: i64| v * IN;
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="10" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm{xfrm}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/><a:chOff x="{}" y="{}"/><a:chExt cx="{}" cy="{}"/></a:xfrm>{group_scene}</p:grpSpPr>{}{}</p:grpSp>"#,
        e(2),
        e(2),
        e(6),
        e(3),
        e(2),
        e(2),
        e(6),
        e(3),
        rect(
            2,
            (2.0, 2.5, 2.5, 2.0),
            "",
            &format!("{left_scene}{}", sp3d(None, IN / 2))
        ),
        rect(3, (5.5, 2.5, 2.5, 2.0), "", &sp3d(None, IN / 4)),
    )
}

#[test]
fn a_groups_scene_turns_its_shapes_about_the_groups_centre() {
    // isometricTopUp on the group: PowerPoint drew both rectangles turned
    // about the group's centre, the left one lower and the right one higher:
    // the pair over x 208 to 751 and y 180 to 531 px, the left one's own
    // orthographicFront scene left unused.
    let iso = scene("isometricTopUp", None);
    for left in [String::new(), scene("orthographicFront", None)] {
        let got = drawn(&group(&iso, &left, ""));
        assert!(near(got, (208.0, 180.0, 752.0, 532.0), 1.5), "{got:?}");
    }
}

#[test]
fn a_groups_zoom_spreads_its_shapes_from_the_groups_centre() {
    // perspectiveFront at 150 % on the group: PowerPoint drew the pair
    // half as wide again about the group's centre, x 48 to 912.
    let got = drawn(&group(&scene("perspectiveFront", Some(150_000)), "", ""));
    assert!(
        (got.x - 48.0).abs() <= 3.0 && (got.x + got.width - 912.0).abs() <= 3.0,
        "{got:?}"
    );
}

/// A shape 7 by 3 inches at (1.5, 2.25) filled with `fill` carrying
/// `three_d`, holding "Abg" at 80 pt aligned `algn` under the body
/// properties `body`.
fn text_shape(fill: &str, three_d: &str, algn: &str, body: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="t"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1371600" y="2057400"/><a:ext cx="6400800" cy="2743200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}<a:ln><a:noFill/></a:ln>{three_d}</p:spPr><p:txBody><a:bodyPr wrap="none" anchor="ctr">{body}</a:bodyPr><a:lstStyle/><a:p><a:pPr algn="{algn}"/><a:r><a:rPr lang="en-US" sz="8000" b="1"><a:solidFill><a:srgbClr val="2F5597"/></a:solidFill><a:latin typeface="Arial"/></a:rPr><a:t>Abg</a:t></a:r></a:p></p:txBody></p:sp>"#
    )
}

/// What `shape` draws besides the background, in DejaVu Sans as Arial, and
/// whether a lit face is among it.
fn drawn_text(shape: &str) -> (Rect, bool) {
    let fonts = Fonts::new();
    let fixture = Fixture {
        slide: shape.to_string(),
        ..Fixture::default()
    };
    let rendered = render_slide(&fixture.deck(), 0, &fonts.options()).expect("a slide");
    let items: Vec<&Item> = rendered
        .list
        .items
        .iter()
        .filter(|item| {
            items_bbox(slice::from_ref(*item))
                .is_some_and(|b| !(b.x <= 0.0 && b.y <= 0.0 && b.width >= 960.0))
        })
        .collect();
    let bbox = items
        .iter()
        .filter_map(|item| items_bbox(slice::from_ref(*item)))
        .reduce(Rect::union)
        .expect("something drawn");
    (bbox, items.iter().any(|item| lit(item)))
}

fn lit(item: &Item) -> bool {
    match item {
        Item::Group(g) => g.filter.is_some() || g.items.iter().any(lit),
        Item::Warp(warp) => matches!(warp.surface(), Surface::Solid(_)),
        Item::Path(_) | Item::Glyphs(_) | Item::Picture(_) => false,
    }
}

fn centre(b: Rect) -> (f64, f64) {
    (b.x + b.width / 2.0, b.y + b.height / 2.0)
}

const NO_FILL: &str = "<a:noFill/>";

fn body_scene(camera: &str, sp3d: &str) -> String {
    format!("{}{sp3d}", scene(camera, None))
}

#[test]
fn a_bodys_scene_turns_its_words_about_their_ink() {
    // Words aligned left in a wide body: turned about the body's centre
    // they would move far right of where they stand; PowerPoint turned an
    // extruded word about the middle of its ink, which stays put.
    let plain = drawn_text(&text_shape(NO_FILL, "", "l", ""));
    let solid = drawn_text(&text_shape(
        NO_FILL,
        "",
        "l",
        &body_scene("isometricTopUp", &sp3d(None, IN / 4)),
    ));
    assert!(solid.1, "the words are lit as solids");
    let (px, _) = centre(plain.0);
    let (sx, _) = centre(solid.0);
    assert!((px - sx).abs() <= 12.0, "{plain:?} {solid:?}");
}

#[test]
fn a_bodys_z_moves_nothing() {
    let at = |z| {
        drawn_text(&text_shape(
            NO_FILL,
            "",
            "ctr",
            &body_scene("isometricTopUp", &sp3d(z, IN / 8)),
        ))
        .0
    };
    let (a, b) = (at(None), at(Some(IN / 2)));
    assert!(
        near(b, (a.x, a.y, a.x + a.width, a.y + a.height), 0.01),
        "{a:?} {b:?}"
    );
}

#[test]
fn a_shapes_own_scene_leaves_its_bodys_scene_unused() {
    // A filled shape in an orthographicFront scene of its own: PowerPoint
    // drew the words flat on its face, the body's isometric scene unused.
    let fill = r#"<a:solidFill><a:srgbClr val="D9D9D9"/></a:solidFill>"#;
    let own = format!("{}{}", scene("orthographicFront", None), sp3d(None, IN / 4));
    let with = drawn_text(&text_shape(
        fill,
        &own,
        "ctr",
        &body_scene("isometricTopUp", &sp3d(None, IN / 4)),
    ));
    let without = drawn_text(&text_shape(fill, &own, "ctr", ""));
    assert_eq!(with.0, without.0);
}

#[test]
fn flat_words_are_drawn_where_a_flat_shape_draws_them() {
    // a:flatTx on an isometric shape: PowerPoint drew the words upright
    // where they stand on a shape without a scene, whatever its z.
    let fill = r#"<a:solidFill><a:srgbClr val="D9D9D9"/></a:solidFill>"#;
    let words_of = |three_d: &str, body: &str| {
        let fonts = Fonts::new();
        let fixture = Fixture {
            slide: text_shape(fill, three_d, "ctr", body),
            ..Fixture::default()
        };
        let rendered = render_slide(&fixture.deck(), 0, &fonts.options()).expect("a slide");
        glyph_boxes(&rendered.list.items, Affine::IDENTITY)
    };
    let flat_scene = format!("{}{}", scene("isometricTopUp", None), sp3d(None, IN / 2));
    let plain = words_of("", "");
    for z in [0, IN, -IN] {
        let flat = words_of(&flat_scene, &format!(r#"<a:flatTx z="{z}"/>"#));
        assert_eq!(flat, plain, "z {z}");
    }
}

/// The boxes of every glyph run under `items`, on the page.
fn glyph_boxes(items: &[Item], at: Affine) -> Vec<Rect> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Group(g) => out.extend(glyph_boxes(&g.items, at.then(g.transform))),
            Item::Glyphs(_) => {
                if let Some(b) = items_bbox(slice::from_ref(item)) {
                    out.push(at.covering(b));
                }
            }
            _ => {}
        }
    }
    out
}

const SHADOW: &str = r#"<a:effectLst><a:outerShdw blurRad="0" dist="381000" dir="2700000" algn="ctr" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw></a:effectLst>"#;

/// The box of the shadow `shape` casts: what is drawn under the group a
/// shadow copy is laid in, the copy being the first item of the shape.
fn shadow_box(shape: &str) -> Option<Rect> {
    let fixture = Fixture {
        slide: shape.to_string(),
        ..Fixture::default()
    };
    let rendered = render_slide(&fixture.deck(), 0, &RenderOptions::default()).expect("a slide");
    let shape = rendered.list.items.last()?;
    let Item::Group(g) = shape else { return None };
    match g.items.first()? {
        first @ Item::Group(copy) if copy.filter.is_none() => {
            items_bbox(slice::from_ref(first)).map(|b| g.transform.covering(b))
        }
        _ => None,
    }
}

fn backdrop(anchor: (i64, i64, i64), norm: (i64, i64, i64), up: (i64, i64, i64)) -> String {
    format!(
        r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/><a:backdrop><a:anchor x="{}" y="{}" z="{}"/><a:norm dx="{}" dy="{}" dz="{}"/><a:up dx="{}" dy="{}" dz="{}"/></a:backdrop></a:scene3d>"#,
        anchor.0, anchor.1, anchor.2, norm.0, norm.1, norm.2, up.0, up.1, up.2
    )
}

#[test]
fn a_backdrop_lays_the_shadow_on_its_plane() {
    // The 3 by 2 inch rectangle (336 to 624 by 264 to 456 px) with a shadow
    // 40 px away at 45 degrees. PowerPoint drew the shadow over 365 to 651
    // by 293 to 483 px on the default plane; 96 px further across for an
    // anchor one inch across; turned a quarter about the rectangle's
    // top-left corner for an `up` along `x` (365 to 555 by -52 to 234,
    // its top past the slide); and none for a plane facing away.
    let shadowed = |scene: String| {
        let s = rect(2, BOX, "", &(scene + &sp3d(None, IN / 2)));
        shadow_box(&s.replace("<a:scene3d>", &format!("{SHADOW}<a:scene3d>")))
    };
    let unit = 76_200;
    let plain = shadowed(backdrop((0, 0, 0), (0, 0, unit), (0, unit, 0))).expect("a shadow");
    assert!(near(plain, (364.3, 292.3, 652.3, 484.3), 1.5), "{plain:?}");
    let across = shadowed(backdrop((IN, 0, 0), (0, 0, unit), (0, unit, 0))).expect("a shadow");
    assert!(
        near(across, (460.3, 292.3, 748.3, 484.3), 1.5),
        "{across:?}"
    );
    let turned = shadowed(backdrop((0, 0, 0), (0, 0, unit), (unit, 0, 0))).expect("a shadow");
    assert!(
        near(turned, (364.3, -52.3, 556.3, 235.7), 1.5),
        "{turned:?}"
    );
    assert_eq!(
        shadowed(backdrop((0, 0, 0), (0, 0, -unit), (0, unit, 0))),
        None
    );
}
