//! Placeholders whose chain states no geometry, and sketched outlines.

use typecore_draw::{FillRule, Filter, Item, Paint, PathEl, PathItem, Primitive};

use super::text::all;
use crate::slide::{RenderOptions, render_slide};
use crate::test_support::{Fixture, rect_shape};

/// A title placeholder at 10, 20 px, 300 by 50, stating `geometry` and a fill and a line.
fn title(geometry: &str, filled: bool) -> String {
    let e = 9525;
    let paint = if filled {
        r#"<a:solidFill><a:srgbClr val="FFC000"/></a:solidFill><a:ln w="38100"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#
    } else {
        ""
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>{geometry}{paint}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-GB"/><a:t>Title</a:t></a:r></a:p></p:txBody></p:sp>"#,
        10 * e,
        20 * e,
        300 * e,
        50 * e
    )
}

/// The paths the slide draws over its background.
fn slide_paths(f: &Fixture) -> usize {
    fn count(items: &[Item]) -> usize {
        items
            .iter()
            .map(|i| match i {
                Item::Path(_) => 1,
                Item::Group(g) => count(&g.items),
                _ => 0,
            })
            .sum()
    }
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    // The first item is the background; a master's and a layout's placeholders draw none.
    count(&drawn.list.items[1..])
}

/// PowerPoint 16.113.4 for Mac drew a filled, outlined title placeholder whose slide,
/// layout and master state no geometry as its words alone, and the same with the master's
/// title placeholder an ellipse under a layout holding no title
/// (`testing/powerpoint-probes/ppt-findings`, `placeholder-no-geometry`,
/// `placeholder-master-ellipse`); a layout's rectangle is inherited and drawn.
#[test]
fn a_placeholder_whose_chain_states_no_geometry_draws_no_body() {
    const RECT: &str = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
    const ELLIPSE: &str = r#"<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>"#;
    let none = Fixture {
        slide: title("", true),
        ..Fixture::default()
    };
    assert_eq!(slide_paths(&none), 0);
    let master_ellipse = Fixture {
        master: title(ELLIPSE, false),
        slide: title("", true),
        ..Fixture::default()
    };
    assert_eq!(slide_paths(&master_ellipse), 0);
    let layout_rect = Fixture {
        layout: title(RECT, false),
        slide: title("", true),
        ..Fixture::default()
    };
    assert_eq!(slide_paths(&layout_rect), 2);
}

/// A rectangle 300 by 150 px at 10, 20 px, filled and outlined 6 pt, its outline stating
/// `sketch` (the inside of `ask:lineSketchStyleProps`) when given.
fn sketched_rect(sketch: Option<&str>) -> String {
    sketched_shape(r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#, sketch)
}

/// [`sketched_rect`] with `geometry` in its own place.
fn sketched_shape(geometry: &str, sketch: Option<&str>) -> String {
    let e = 9525;
    let props = sketch.map_or(String::new(), |inner| {
        format!(
            r#"<a:extLst><a:ext uri="{{C807C97D-BFC1-408E-A445-0C87EB9F89A2}}"><ask:lineSketchStyleProps xmlns:ask="http://schemas.microsoft.com/office/drawing/2018/sketchyshapes" sd="1219033472">{inner}</ask:lineSketchStyleProps></a:ext></a:extLst>"#
        )
    });
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>{geometry}<a:solidFill><a:srgbClr val="FFC000"/></a:solidFill><a:ln w="76200"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>{props}</a:ln></p:spPr></p:sp>"#,
        10 * e,
        20 * e,
        300 * e,
        150 * e
    )
}

const TRIANGLE: &str = r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100"><a:moveTo><a:pt x="50" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#;

/// The slide's path items over its background, their transforms left out.
fn slide_path_items(f: &Fixture) -> Vec<PathItem> {
    fn collect(items: &[Item], out: &mut Vec<PathItem>) {
        for i in items {
            match i {
                Item::Path(p) => out.push(p.clone()),
                Item::Group(g) => collect(&g.items, out),
                _ => {}
            }
        }
    }
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    let mut out = Vec::new();
    collect(&drawn.list.items[1..], &mut out);
    out
}

/// Where each path item starts, in the shape's own pixels.
fn starts(items: &[PathItem]) -> Vec<(f64, f64)> {
    items
        .iter()
        .filter_map(|i| match i.path.elements().first() {
            Some(PathEl::MoveTo(p)) => {
                Some(((p.x * 100.0).round() / 100.0, (p.y * 100.0).round() / 100.0))
            }
            _ => None,
        })
        .collect()
}

/// PowerPoint 16.114 for Mac drew a rectangle whose outline is sketched freehand with a
/// triangle stored in the sketch as a filled, outlined triangle in the rectangle's box; with
/// no geometry stored it drew nothing; under `lineSketchNone` it drew the rectangle
/// (`testing/powerpoint-probes/unprobed-rows`, `sketch2` slides 2 to 4).
#[test]
fn a_sketched_outline_draws_the_shape_along_the_geometry_it_stores() {
    let freehand = r#"<ask:type><ask:lineSketchFreehand/></ask:type>"#;
    let none = r#"<ask:type><ask:lineSketchNone/></ask:type>"#;
    let plain = slide_path_items(&Fixture {
        slide: sketched_rect(None),
        ..Fixture::default()
    });
    assert!(!plain.is_empty());
    assert!(
        starts(&plain).iter().all(|&(x, y)| x < 1.0 && y < 1.0),
        "{:?}",
        starts(&plain)
    );

    let triangle = slide_path_items(&Fixture {
        slide: sketched_rect(Some(&format!("{TRIANGLE}{freehand}"))),
        ..Fixture::default()
    });
    assert_eq!(triangle.len(), plain.len());
    assert!(triangle.iter().any(|i| i.fill.is_some()));
    assert!(triangle.iter().any(|i| i.stroke.is_some()));
    assert!(
        starts(&triangle)
            .iter()
            .all(|&(x, y)| (x - 150.0).abs() < 0.01 && y.abs() < 0.01),
        "{:?}",
        starts(&triangle)
    );

    let empty = slide_path_items(&Fixture {
        slide: sketched_rect(Some(freehand)),
        ..Fixture::default()
    });
    assert!(empty.is_empty());

    let unsketched = slide_path_items(&Fixture {
        slide: sketched_rect(Some(&format!("{TRIANGLE}{none}"))),
        ..Fixture::default()
    });
    assert_eq!(starts(&unsketched), starts(&plain));
}

/// A custom geometry of the two paths PowerPoint writes for a sketched outline, in a 100 by 100
/// box: the outline alone (`fill="none"`) from (10, 0), and the fill alone (`stroke="0"`) from
/// (20, 0).
const SKETCHED: &str = r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/><a:pathLst><a:path w="100" h="100" fill="none" extrusionOk="0"><a:moveTo><a:pt x="10" y="0"/></a:moveTo><a:cubicBezTo><a:pt x="40" y="-5"/><a:pt x="70" y="5"/><a:pt x="100" y="0"/></a:cubicBezTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo><a:close/></a:path><a:path w="100" h="100" stroke="0" extrusionOk="0"><a:moveTo><a:pt x="20" y="0"/></a:moveTo><a:cubicBezTo><a:pt x="50" y="5"/><a:pt x="80" y="-5"/><a:pt x="100" y="0"/></a:cubicBezTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#;

/// PowerPoint 16.114 for Mac draws a sketched shape whose own geometry is custom along the path
/// it generates from the geometry the sketch stores, whatever paths the custom geometry holds:
/// the outline path alone and the fill path alone drew the same as the path it wrote, the fill
/// first, both from the rectangle's corner; with nothing stored it drew the custom geometry as
/// it is (`testing/powerpoint-probes/sketched-outlines`, `sk-draw` slides 1, 3, 4, 6, 7 and 11).
#[test]
fn a_sketched_custom_geometry_draws_the_path_generated_from_the_stored_geometry() {
    let scribble = r#"<ask:type><ask:lineSketchScribble/></ask:type>"#;
    let rect = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
    let stored = |own: &str| {
        slide_path_items(&Fixture {
            slide: sketched_shape(own, Some(&format!("{rect}{scribble}"))),
            ..Fixture::default()
        })
    };
    let over_sketched = stored(SKETCHED);
    let over_triangle = stored(TRIANGLE);
    assert_eq!(over_sketched, over_triangle);
    let fill_only: Vec<_> = over_sketched
        .iter()
        .filter(|i| i.fill.is_some() && i.stroke.is_none())
        .cloned()
        .collect();
    let stroke_only: Vec<_> = over_sketched
        .iter()
        .filter(|i| i.stroke.is_some() && i.fill.is_none())
        .cloned()
        .collect();
    assert_eq!(
        (fill_only.len(), stroke_only.len()),
        (1, 1),
        "{over_sketched:?}"
    );
    assert_eq!(starts(&fill_only), [(0.0, 0.0)]);
    assert_eq!(starts(&stroke_only), [(0.0, 0.0)]);
    assert_ne!(fill_only[0].path, stroke_only[0].path);

    let nothing_stored = slide_path_items(&Fixture {
        slide: sketched_shape(SKETCHED, Some(scribble)),
        ..Fixture::default()
    });
    assert_eq!(starts(&nothing_stored), [(60.0, 0.0), (30.0, 0.0)]);
}

/// Every flood colour the filters of the slide paint, as `RRGGBB`.
fn slide_floods(f: &Fixture) -> Vec<String> {
    fn collect(items: &[Item], out: &mut Vec<String>) {
        for i in items {
            if let Item::Group(g) = i {
                if let Some(filter) = &g.filter {
                    for p in filter.primitives() {
                        if let Primitive::Flood { color } = p {
                            let c = color.rgb;
                            out.push(format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b));
                        }
                    }
                }
                collect(&g.items, out);
            }
        }
    }
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    let mut out = Vec::new();
    collect(&drawn.list.items, &mut out);
    out
}

/// PowerPoint 16.114 for Mac drew a group's red outer shadow, cast from both of its shapes,
/// beside the own blue one of a shape, and the red one alone under the other
/// (`testing/powerpoint-probes/unprobed-rows`, `effects` slide 14).
#[test]
fn a_shape_takes_its_groups_effects_and_its_own() {
    let e = 9525;
    let shadow = |rgb: &str, dir: i64| {
        format!(
            r#"<a:effectLst><a:outerShdw dist="190500" dir="{dir}" algn="tl" rotWithShape="0"><a:srgbClr val="{rgb}"/></a:outerShdw></a:effectLst>"#
        )
    };
    let rect = |id: u32, x: i64, own: &str| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="S{id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="00C000"/></a:solidFill>{own}</p:spPr></p:sp>"#,
            x * e,
            100 * e,
            100 * e,
            100 * e
        )
    };
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="G"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{w}"/><a:chOff x="0" y="0"/><a:chExt cx="{w}" cy="{w}"/></a:xfrm>{}</p:grpSpPr>{}{}</p:grpSp>"#,
        shadow("FF0000", 0),
        rect(3, 100, &shadow("0000FF", 5_400_000)),
        rect(4, 300, ""),
        w = 500 * e,
    );
    let floods = slide_floods(&Fixture {
        slide: group,
        ..Fixture::default()
    });
    assert_eq!(
        floods.iter().filter(|c| *c == "FF0000").count(),
        1,
        "{floods:?}"
    );
    assert_eq!(
        floods.iter().filter(|c| *c == "0000FF").count(),
        1,
        "{floods:?}"
    );
}

/// A 100 by 100 px shape at 10, 20 px whose custom geometry holds `commands` in one path, with
/// a fill and a line.
fn custom_shape(commands: &str) -> String {
    let e = 9525;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Free"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100">{commands}</a:path></a:pathLst></a:custGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="12700"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln></p:spPr></p:sp>"#,
        10 * e,
        20 * e,
        100 * e,
        100 * e
    )
}

fn undrawn_of(slide: String) -> Vec<(String, &'static str)> {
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
    drawn.undrawn.into_iter().map(|u| (u.key, u.what)).collect()
}

const SQUARE: &str = r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="0"/></a:lnTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo>"#;

/// PowerPoint 16.114 for Mac drew neither the fill nor the line of a custom geometry with a
/// command after a close that is not a move, or a first command that is not a move
/// (`testing/powerpoint-probes/path-validity`): a layout's full-slide rectangle written with
/// two closes left the picture behind it showing.
#[test]
fn a_custom_geometry_with_a_command_outside_an_open_subpath_draws_no_body() {
    let paths = |commands: String| {
        slide_paths(&Fixture {
            slide: custom_shape(&commands),
            ..Fixture::default()
        })
    };
    assert_eq!(paths(format!("{SQUARE}<a:close/>")), 2);
    assert_eq!(paths(format!("{SQUARE}<a:close/><a:close/>")), 0);
    assert_eq!(
        paths(format!(
            r#"{SQUARE}<a:close/><a:lnTo><a:pt x="5" y="5"/></a:lnTo>"#
        )),
        0
    );
    assert_eq!(
        paths(
            r#"<a:lnTo><a:pt x="100" y="0"/></a:lnTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:close/>"#
                .to_owned()
        ),
        0
    );
    assert_eq!(paths(String::new()), 0);
}

/// PowerPoint 16.114 for Mac filled a custom geometry's paths even-odd: a subpath inside another
/// is a hole whichever way it runs, and a star's centre is empty
/// (`testing/powerpoint-probes/path-validity`).
#[test]
fn a_custom_geometry_fills_even_odd() {
    let inner = r#"<a:moveTo><a:pt x="25" y="25"/></a:moveTo><a:lnTo><a:pt x="75" y="25"/></a:lnTo><a:lnTo><a:pt x="75" y="75"/></a:lnTo><a:lnTo><a:pt x="25" y="75"/></a:lnTo><a:close/>"#;
    let items = slide_path_items(&Fixture {
        slide: custom_shape(&format!("{SQUARE}<a:close/>{inner}")),
        ..Fixture::default()
    });
    let filled: Vec<FillRule> = items
        .iter()
        .filter_map(|i| i.fill.as_ref().map(|f| f.rule))
        .collect();
    assert_eq!(filled, [FillRule::EvenOdd]);

    // A path of one subpath keeps the non-zero rule: both paint the same pixels where its outline
    // does not cross itself.
    let simple = slide_path_items(&Fixture {
        slide: custom_shape(&format!("{SQUARE}<a:close/>")),
        ..Fixture::default()
    });
    assert!(
        simple
            .iter()
            .filter_map(|i| i.fill.as_ref())
            .all(|f| f.rule == FillRule::NonZero)
    );
}

/// A shape PowerPoint draws as nothing is reported as drawn as nothing, by its key, and one it
/// draws is not (`testing/powerpoint-probes/path-validity`).
#[test]
fn a_custom_geometry_drawn_as_nothing_is_reported() {
    let undrawn = undrawn_of(custom_shape(&format!("{SQUARE}<a:close/><a:close/>")));
    assert_eq!(
        undrawn,
        [(
            String::from("slide/0"),
            typecore_render::geometry::UNDRAWN_GEOMETRY
        )]
    );
    assert!(undrawn_of(custom_shape(&format!("{SQUARE}<a:close/>"))).is_empty());
}

/// PowerPoint 16.114 drew a picture whose custom geometry had a path command outside an open
/// subpath as nothing, and one whose geometry was valid as the picture cut to it
/// (`testing/powerpoint-probes/path-validity`, `kind-pic-double-close`, `kind-pic-valid`).
#[test]
fn a_picture_with_such_a_geometry_draws_nothing() {
    use crate::slide::drawer_tests::picture::{BLIP, STRETCH, fixture, pic_xml, plain_png, render};
    let geometry = |commands: &str| {
        format!(
            r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100">{commands}</a:path></a:pathLst></a:custGeom>"#
        )
    };
    let drawn = |commands: &str| {
        render(&fixture(
            pic_xml((10, 20, 96, 48), BLIP, STRETCH, &geometry(commands)),
            plain_png(),
        ))
    };
    let valid = drawn(&format!("{SQUARE}<a:close/>"));
    assert_eq!(crate::test_support::pictures(&valid.list.items).len(), 1);
    assert!(valid.undrawn.is_empty());
    let invalid = drawn(&format!("{SQUARE}<a:close/><a:close/>"));
    assert!(crate::test_support::pictures(&invalid.list.items).is_empty());
    assert_eq!(invalid.undrawn.len(), 1);
}

/// A gradient of an overlay whose path follows the shape is laid along the outline it covers, and draws
/// the first of two stops at one place (PowerPoint 16.114, `testing/powerpoint-probes/overlay-blends`,
/// `overlay-runs`).
#[test]
fn an_overlays_path_along_the_shape_follows_its_outline() {
    let stop = |at: u32, hex: &str| format!(r#"<a:gs pos="{at}"><a:srgbClr val="{hex}"/></a:gs>"#);
    let stops = [
        stop(0, "FF0000"),
        stop(50_000, "00FF00"),
        stop(50_000, "0000FF"),
        stop(100_000, "FFFF00"),
    ]
    .concat();
    let path =
        r#"<a:path path="shape"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>"#;
    let rest = format!(
        r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst><a:fillOverlay blend="mult"><a:gradFill><a:gsLst>{stops}</a:gsLst>{path}</a:gradFill></a:fillOverlay></a:effectLst>"#
    );
    let ellipse =
        rect_shape(2, (40, 40, 200, 100), "", &rest).replace(r#"prst="rect""#, r#"prst="ellipse""#);
    let f = Fixture {
        slide: ellipse,
        ..Fixture::default()
    };
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    let images = all(&drawn).into_iter().filter_map(|(_, item)| match item {
        Item::Group(g) => g.filter.as_deref(),
        _ => None,
    });
    let images = images.flat_map(Filter::primitives);
    let painted = images.filter_map(|primitive| match primitive {
        Primitive::Image { items } => match items.as_slice() {
            [Item::Path(path)] => path.fill.as_ref(),
            _ => None,
        },
        _ => None,
    });
    let painted: Vec<_> = painted.collect();
    let [fill] = painted.as_slice() else {
        panic!("one image, not {painted:?}");
    };
    let Paint::Pattern(rings) = &fill.paint else {
        panic!("rings, not {:?}", fill.paint);
    };
    assert_eq!(rings.items.len(), 64);
    // The last ring but one of the outer half: beyond the two stops, blended from the first of them.
    let Item::Group(ring) = &rings.items[16] else {
        panic!("a ring");
    };
    let [Item::Path(outline)] = ring.items.as_slice() else {
        panic!("an outline");
    };
    assert!(
        outline
            .path
            .elements()
            .iter()
            .any(|e| matches!(e, PathEl::CubicTo(..)))
    );
    let Some(Paint::Solid(colour)) = outline.fill.as_ref().map(|f| &f.paint) else {
        panic!("a colour");
    };
    assert_eq!(colour.rgb.b, 0, "{colour:?}");
}
