//! 3-D shapes drawn on a slide: lit faces, extrusions, bevels and wireframes.

use crate::slide::{RenderOptions, Rendered, render_slide};
use crate::test_support::{Fixture, rect_shape};
use typecore_draw::{
    Affine, DisplayList, EdgeMode, Item, LineJoin, Paint, PathEl, PathItem, Primitive, Rect,
};
use typecore_render::effects::items_bbox;
use typecore_render::test_support::drawn::colour;

use super::{Pixels, frame, shape, solid_fill};

const GREY: &str = r#"<a:solidFill><a:srgbClr val="808080"/></a:solidFill>"#;

fn render(rest: &str) -> Rendered {
    let fixture = Fixture {
        slide: rect_shape(2, (100, 100, 200, 120), "", &format!("{GREY}{rest}")),
        ..Fixture::default()
    };
    render_slide(&fixture.deck(), 0, &RenderOptions::default()).expect("a slide")
}

/// Every item of `list`, groups opened, parents before their children.
fn every(list: &DisplayList) -> Vec<&Item> {
    fn walk<'a>(items: &'a [Item], out: &mut Vec<&'a Item>) {
        for item in items {
            out.push(item);
            if let Item::Group(g) = item {
                walk(&g.items, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&list.items, &mut out);
    out
}

fn has_lit_face(list: &DisplayList) -> bool {
    every(list).iter().any(|i| match i {
        Item::Group(g) => g.filter.as_ref().is_some_and(|f| {
            f.primitives()
                .iter()
                .any(|p| matches!(p, Primitive::ComponentTransfer { .. }))
        }),
        _ => false,
    })
}

fn has_gradient(list: &DisplayList) -> bool {
    every(list).iter().any(|i| match i {
        Item::Path(p) => matches!(p.fill.as_ref().map(|f| &f.paint), Some(Paint::Linear(_))),
        _ => false,
    })
}

#[test]
fn scene_3d_lights_the_shape() {
    let without = render("");
    let scene = |dir: &str, sp3d: &str| {
        render(&format!(
            r#"<a:scene3d><a:camera prst="isometricTopUp"/><a:lightRig rig="sunset" dir="{dir}"/></a:scene3d>{sp3d}"#
        ))
    };
    // A scene on its own lights the face: PowerPoint drew #808080 as
    // #8A8A8A under a scene with no a:sp3d.
    let face = scene("tl", "");
    assert_ne!(face.list, without.list);
    assert!(has_lit_face(&face.list));
    // Give it a bevel and the rig's direction reaches the drawing.
    let bevel = r#"<a:sp3d><a:bevelT/></a:sp3d>"#;
    let lit = scene("tl", bevel);
    assert!(has_gradient(&lit.list));
    assert_ne!(
        lit.list,
        scene("b", bevel).list,
        "the rig's direction turns the light"
    );
}

#[test]
fn a_face_seen_from_a_steep_perspective_is_drawn_with_its_sheen() {
    let shaded = |camera: &str| {
        render(&format!(
            r#"<a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="flat" dir="t"/></a:scene3d>"#
        ))
    };
    // PowerPoint shaded such a face across itself; the gradient is painted
    // over the shape.
    assert!(has_gradient(
        &shaded("perspectiveContrastingLeftFacing").list
    ));
    assert!(!has_gradient(&shaded("orthographicFront").list));
}

#[test]
fn shape_3d_without_a_scene_draws_the_flat_shape() {
    // PowerPoint drew a bevel and a depth with no a:scene3d as the plain
    // shape.
    let with = render(r#"<a:sp3d extrusionH="76200" prstMaterial="metal"><a:bevelT/></a:sp3d>"#);
    let without = render("");
    assert!(!without.list.items.is_empty());
    assert_eq!(with, without);
}

#[test]
fn an_extrusion_seen_from_an_angle_draws_its_sides() {
    let drawn = render(
        r#"<a:scene3d><a:camera prst="obliqueTopLeft"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="457200"/>"#,
    );
    let rounded = every(&drawn.list).iter().any(|i| match i {
        Item::Path(p) => p.stroke.as_ref().is_some_and(|s| s.join == LineJoin::Round),
        _ => false,
    });
    assert!(rounded, "{:?}", drawn.list.items);
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
}

#[test]
fn a_scene_naming_a_camera_rotation_turns_the_face() {
    let drawn = render(
        r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="600000" lon="1200000" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d><a:bevelT/></a:sp3d>"#,
    );
    let Item::Group(shape) = &drawn.list.items[1] else {
        panic!("the shape's group: {:?}", drawn.list.items);
    };
    let turned = shape.items.iter().any(|i| match i {
        Item::Group(g) => g.transform != Affine::IDENTITY,
        _ => false,
    });
    assert!(turned, "{:?}", shape.items);
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
}

#[test]
fn a_rectangle_the_camera_turns_keeps_smooth_edges() {
    // An axis-aligned rectangle's fill is drawn crisp; turned by the
    // camera it no longer lands on the pixel grid.
    let crisp = |rest: &str| {
        let mut list = render(rest).list;
        // The shape alone: the slide's background is a crisp rectangle too.
        list.items.remove(0);
        every(&list)
            .iter()
            .any(|i| matches!(i, Item::Path(p) if p.edges == EdgeMode::Crisp && p.fill.is_some()))
    };
    let scene = |rot: &str| {
        format!(
            r#"<a:scene3d><a:camera prst="orthographicFront">{rot}</a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#
        )
    };
    assert!(crisp(&scene("")));
    assert!(!crisp(&scene(r#"<a:rot lat="0" lon="2400000" rev="0"/>"#)));
}

#[test]
fn a_legacy_camera_is_drawn_as_measured() {
    for camera in ["legacyObliqueTopLeft", "legacyPerspectiveBottomRight"] {
        let drawn = render(&format!(
            r#"<a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="76200"/>"#
        ));
        assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
        assert!(
            drawn.approximated.is_empty(),
            "{camera}: {:?}",
            drawn.approximated
        );
        assert!(has_lit_face(&drawn.list));
    }
}

/// `cube`, `can`, `bevel` and `foldedCorner` are drawn without their extrusion and bevel
/// under a scene, as PowerPoint 16.113.4 for Mac drew them, while `rect` keeps both
/// (`testing/powerpoint-probes/vrt-variants`, `three-d-presets`).
#[test]
fn presets_shading_their_own_sides_take_no_extrusion_or_bevel() {
    let scene = r#"<a:scene3d><a:camera prst="isometricTopUp"><a:rot lat="1200000" lon="19800000" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
    let sp3d =
        r#"<a:sp3d extrusionH="228600"><a:bevelT w="76200" h="76200" prst="circle"/></a:sp3d>"#;
    let drawn = |preset: &str, rest: &str| {
        let shape = rect_shape(2, (100, 100, 200, 120), "", &format!("{GREY}{scene}{rest}"))
            .replace(r#"prst="rect""#, &format!(r#"prst="{preset}""#));
        let fixture = Fixture {
            slide: shape,
            ..Fixture::default()
        };
        render_slide(&fixture.deck(), 0, &RenderOptions::default())
            .expect("a slide")
            .list
    };
    for preset in ["cube", "can", "bevel", "foldedCorner"] {
        assert_eq!(drawn(preset, sp3d), drawn(preset, ""), "{preset}");
    }
    assert_ne!(drawn("rect", sp3d), drawn("rect", ""));
    assert_ne!(drawn("roundRect", sp3d), drawn("roundRect", ""));
}

/// PowerPoint 16.114 drew the #4472C4 `cube` of the feature document (`effects/cube-camera`) in
/// these colours: its top a fifth white and its right side a fifth black, each lit as it shows.
#[test]
fn the_paths_a_preset_shades_are_lit_in_the_colour_they_show() {
    let scene = r#"<a:scene3d><a:camera prst="isometricTopUp"><a:rot lat="1200000" lon="19800000" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
    let place = frame((240, 186, 480, 288), "", "cube");
    let seen = Pixels::of(&shape(&format!("{place}{}{scene}", solid_fill("4472C4"))));
    for ((x, y), want) in [
        ((390, 230), [114, 153, 221]),
        ((440, 330), [76, 123, 209]),
        ((640, 230), [61, 100, 168]),
    ] {
        let got = seen.at(x, y);
        let near = got
            .iter()
            .zip(want)
            .all(|(got, want)| got.abs_diff(want) <= 2);
        assert!(near, "({x}, {y}): {got:?} for {want:?}");
    }
}

/// `legacyWireframe`: PowerPoint drew a #4472C4 rectangle with a red line,
/// a 0.25 in extrusion and a bevel through `obliqueTopRight` as black lines
/// one pixel of its 300 ppi image wide: the face's outline, the back's, and
/// the four edges between them, and nothing of the fill, line or sides.
#[test]
fn a_wireframe_draws_the_edges_of_its_solid_alone() {
    let drawn = render(
        r#"<a:ln w="76200"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln><a:scene3d><a:camera prst="obliqueTopRight"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d prstMaterial="legacyWireframe" extrusionH="228600"><a:bevelT/></a:sp3d>"#,
    );
    assert!(drawn.not_drawn.is_empty() && drawn.approximated.is_empty());
    let paths: Vec<&PathItem> = every(&drawn.list)
        .into_iter()
        .filter_map(|i| match i {
            // The slide's own background is the first path.
            Item::Path(p) => Some(p),
            _ => None,
        })
        .skip(1)
        .collect();
    assert_eq!(paths.len(), 1, "{paths:?}");
    assert!(paths[0].fill.is_none());
    let stroke = paths[0].stroke.as_ref().expect("a wire");
    assert_eq!(stroke.paint, Paint::Solid(colour("000000")));
    assert!((stroke.width() - 0.32).abs() < 1e-9);
    let moves = paths[0]
        .path
        .elements()
        .iter()
        .filter(|e| matches!(e, PathEl::MoveTo(_)))
        .count();
    assert_eq!(moves, 2 + 4, "two outlines and four edges");
    assert!(!has_lit_face(&drawn.list));
}

/// The edges a `legacyWireframe` draws between its face and its back.
fn wire_edges(preset: &str, size: i64, sp3d: &str, camera: &str) -> Vec<(f64, f64, f64, f64)> {
    let scene = format!(
        r#"<a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#
    );
    let shape = rect_shape(2, (10, 10, size, size), "", &format!("{GREY}{scene}{sp3d}"))
        .replace(r#"prst="rect""#, &format!(r#"prst="{preset}""#));
    let fixture = Fixture {
        slide: shape,
        ..Fixture::default()
    };
    let drawn = render_slide(&fixture.deck(), 0, &RenderOptions::default()).expect("a slide");
    let wire = every(&drawn.list)
        .into_iter()
        .find_map(|i| match i {
            Item::Path(p) if p.fill.is_none() && p.stroke.is_some() => Some(p.path.clone()),
            _ => None,
        })
        .expect("a wire");
    // The two outlines are closed; every edge is a move and one line.
    let els = wire.elements();
    els.windows(3)
        .filter_map(|w| match w {
            [PathEl::MoveTo(a), PathEl::LineTo(b), next]
                if !matches!(next, PathEl::LineTo(_) | PathEl::Close) =>
            {
                Some((a.x, a.y, b.x, b.y))
            }
            _ => None,
        })
        .chain(match els {
            [.., PathEl::MoveTo(a), PathEl::LineTo(b)] => Some((a.x, a.y, b.x, b.y)),
            _ => None,
        })
        .collect()
}

/// PowerPoint drew an edge from every point of its own flattening of a
/// curve: 80, 136 and 192 edges along the side of a disc 1, 3 and 6 in
/// across extruded 0.25 in under `obliqueTopRight` (probe
/// `three-d-scenes`, deck `wire3`), as many as a chord 0.03 pt from the
/// curve gives; the renderer's own flattening drew 40, 65 and 110.
#[test]
fn a_wireframe_draws_an_edge_at_every_point_powerpoint_flattens_a_curve_to() {
    let extruded = r#"<a:sp3d prstMaterial="legacyWireframe" extrusionH="228600"/>"#;
    for (inches, seen) in [(1, 80), (3, 136), (6, 192)] {
        let n = wire_edges("ellipse", 96 * inches, extruded, "obliqueTopRight").len();
        let off = n.abs_diff(seen);
        assert!(
            off * 100 <= seen * 3,
            "{inches} in: {n} edges where PowerPoint drew {seen}"
        );
    }
    // A rounded rectangle's straight sides add no edge between their ends.
    let corners = wire_edges("roundRect", 192, extruded, "obliqueTopRight");
    assert!(corners.iter().all(|e| {
        let on_side = |v: f64| (v - 10.0).abs() > 30.0 && (v - 202.0).abs() > 30.0;
        !(on_side(e.0) && on_side(e.1))
    }));
}

/// A bevel with no extrusion: PowerPoint drew its wireframe as a box as
/// deep as the bevel is high, with no line where the bevel meets the face
/// (deck `wire3`: a 0.28 in bevel under `isometricTopUp` drew edges 68 px
/// long at 300 ppi, 0.8157 of the height down the slide).
#[test]
fn a_bevel_alone_is_wired_as_deep_as_it_is_high() {
    let bevel =
        r#"<a:sp3d prstMaterial="legacyWireframe"><a:bevelT w="254000" h="254000"/></a:sp3d>"#;
    let edges = wire_edges("rect", 192, bevel, "isometricTopUp");
    assert_eq!(edges.len(), 4, "{edges:?}");
    let height = 254_000.0 / 9525.0;
    for (x0, y0, x1, y1) in edges {
        assert!((x1 - x0).abs() < 0.05, "an edge runs down the slide");
        assert!(((y1 - y0).abs() - 0.8157 * height).abs() < 0.3, "{y0} {y1}");
    }
}

#[test]
fn a_clear_shape_is_drawn_translucent_with_its_extrusion_colour() {
    // A `clear` shape's picture lets the slide show through, and its
    // extrusion is drawn in `a:extrusionClr`.
    let drawn = render(
        r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="2400000" lon="0" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d prstMaterial="clear" extrusionH="914400"><a:extrusionClr><a:srgbClr val="FF0000"/></a:extrusionClr></a:sp3d>"#,
    );
    let red_sides = every(&drawn.list)
        .iter()
        .filter(|i| match i {
            Item::Path(p) => matches!(
                p.fill.as_ref().map(|f| &f.paint),
                Some(Paint::Solid(c)) if c.rgb.r > 150 && c.rgb.g < 60 && c.alpha < 1.0
            ),
            _ => false,
        })
        .count();
    assert!(red_sides > 0);
}

#[test]
fn a_domed_disc_keeps_every_bevel_strip_inside_it() {
    // A 3 in disc domed by a circle bevel as wide as its radius, as a
    // chart's 3D bubble is drawn: the flattened ellipse ends within
    // rounding of its start, and that edge of no length once inset its
    // strips 576 px across the face, a flat sector over the dome's
    // highlight that PowerPoint does not draw. Its strips turn by about 2
    // degrees each, where the outline's own flattening (65 strips) drew
    // them as facets PowerPoint does not.
    let sp = r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="c"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="3200400" y="2057400"/><a:ext cx="2743200" cy="2743200"/></a:xfrm><a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill><a:ln><a:noFill/></a:ln><a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d prstMaterial="warmMatte"><a:bevelT w="1371600" h="1371600"/></a:sp3d></p:spPr></p:sp>"#;
    let fixture = Fixture {
        slide: sp.to_string(),
        ..Fixture::default()
    };
    let r = render_slide(&fixture.deck(), 0, &RenderOptions::default()).expect("a slide");
    let mut strips = 0;
    for i in every(&r.list) {
        if let Item::Path(p) = i
            && matches!(p.fill.as_ref().map(|f| &f.paint), Some(Paint::Linear(_)))
        {
            strips += 1;
            for e in p.path.elements() {
                if let PathEl::MoveTo(q) | PathEl::LineTo(q) = e {
                    let r = libm::hypot(q.x - 144.0, q.y - 144.0);
                    assert!(r <= 144.5, "({}, {}) {r}", q.x, q.y);
                }
            }
        }
    }
    assert!(strips >= 170, "{strips}");
}

/// Whether `item` paints a face: a lit group (its filter a component
/// transfer) or its colour across it (one path filled with a gradient).
fn paints_face(item: &Item) -> bool {
    match item {
        Item::Group(inner) => inner.filter.as_ref().is_some_and(|f| {
            f.primitives()
                .iter()
                .any(|p| matches!(p, Primitive::ComponentTransfer { .. }))
        }),
        Item::Path(p) => matches!(p.fill.as_ref().map(|f| &f.paint), Some(Paint::Linear(_))),
        _ => false,
    }
}

#[test]
fn a_projected_translucent_face_stops_at_its_bevel() {
    // A bevel lies over the slide, not over the face, under a perspective
    // camera and from behind as straight on: the face drawn as its
    // projected outline is the outline inset by the bevel, so a
    // translucent band is not covered twice.
    let cases = [
        (
            r#"<a:camera prst="perspectiveFront"><a:rot lat="1200000" lon="1800000" rev="0"/></a:camera>"#,
            r#"<a:bevelT w="254000" h="254000"/>"#,
        ),
        (
            r#"<a:camera prst="orthographicFront"><a:rot lat="0" lon="10800000" rev="0"/></a:camera>"#,
            r#"<a:bevelB w="254000" h="254000"/>"#,
        ),
    ];
    for (camera, bevel) in cases {
        let xml = format!(
            r#"<a:scene3d>{camera}<a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d prstMaterial="clear">{bevel}</a:sp3d>"#
        );
        let clear = render(&xml);
        // The bevel is 20 pt wide (26.7 px) on a 200 by 120 px face: the
        // lit face lies well inside the drawing's box.
        let all = items_bbox(&clear.list.items).expect("a drawing");
        let faces: Vec<Rect> = every(&clear.list)
            .iter()
            .filter_map(|i| match i {
                Item::Group(g) if paints_face(i) => items_bbox(&g.items),
                _ => None,
            })
            .collect();
        assert!(!faces.is_empty(), "{camera}");
        for face in faces {
            assert!(
                face.width < all.width - 30.0 && face.height < all.height - 30.0,
                "{camera}: {face:?} in {all:?}"
            );
        }
    }
}

#[test]
fn a_translucent_face_under_perspective_is_its_colour_across_it_alone() {
    // A translucent face is one surface over the slide: under a
    // perspective camera its colour across it is drawn in place of its
    // fill, each stop at the face's opacity there, where an opaque face
    // keeps its lit fill under it.
    let xml = |rig: &str, material: &str| {
        format!(
            r#"<a:scene3d><a:camera prst="perspectiveContrastingLeftFacing"/><a:lightRig rig="{rig}" dir="t"/></a:scene3d><a:sp3d prstMaterial="{material}"/>"#
        )
    };
    let sheens = |list: &DisplayList| -> Vec<Vec<f64>> {
        every(list)
            .iter()
            .filter_map(|i| match i {
                Item::Path(p) => match p.fill.as_ref().map(|f| &f.paint) {
                    Some(Paint::Linear(l)) => {
                        Some(l.stops.as_slice().iter().map(|s| s.color.alpha).collect())
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect()
    };
    let clear = render(&xml("threePt", "translucentPowder"));
    let stops = sheens(&clear.list);
    assert_eq!(stops.len(), 1, "{stops:?}");
    assert!(stops[0].iter().all(|a| *a < 0.71), "{stops:?}");
    assert!(!has_lit_face(&clear.list));
    let matte = render(&xml("flat", "warmMatte"));
    let stops = sheens(&matte.list);
    assert_eq!(stops.len(), 1, "{stops:?}");
    assert!(stops[0].iter().all(|a| (*a - 1.0).abs() < 1e-9));
    assert!(has_lit_face(&matte.list));
}
