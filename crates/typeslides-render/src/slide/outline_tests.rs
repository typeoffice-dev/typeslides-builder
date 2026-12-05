//! Lines drawn where and how PowerPoint draws them: crisp outlines, a
//! connector's line moved whole, a picture's line outside it, a
//! rectangle's inset line and where a dash pattern starts
//! (`testing/powerpoint-probes/axis-edges`).

use typecore_draw::{EdgeMode, FillRule, Item, Path, PathEl, Point, Rect};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use super::*;
use crate::test_support::{Fixture, four_colour_png, rect_shape};

fn render(f: &Fixture) -> Rendered {
    render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide")
}

fn solid(hex: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{hex}"/></a:solidFill>"#)
}

/// A stroked path item of a drawing: its edges, its width, its path and
/// the rule of the clip of the group holding it, if any.
struct Line {
    edges: EdgeMode,
    width: f64,
    path: Path,
    clip: Option<FillRule>,
    frame: Option<Rect>,
}

/// Every stroked path item under `items`, in order.
fn lines_in(items: &[Item], clip: Option<FillRule>, out: &mut Vec<Line>) {
    for item in items {
        match item {
            Item::Path(p) => {
                if let Some(stroke) = &p.stroke {
                    out.push(Line {
                        edges: p.edges,
                        width: stroke.width(),
                        path: p.path.clone(),
                        clip,
                        frame: p.frame,
                    });
                }
            }
            Item::Group(g) => lines_in(&g.items, g.clip.as_ref().map(|c| c.rule).or(clip), out),
            _ => {}
        }
    }
}

/// The lines of the slide's last item, a shape's, a picture's or a
/// connector's group.
fn lines(f: &Fixture) -> Vec<Line> {
    let drawn = render(f);
    let Some(Item::Group(g)) = drawn.list.items.last() else {
        panic!("the shape's group");
    };
    let mut out = Vec::new();
    lines_in(&g.items, None, &mut out);
    out
}

/// The edges of every line of `slide`'s last item.
fn stroke_edges(slide: String) -> Vec<EdgeMode> {
    lines(&Fixture {
        slide,
        ..Fixture::default()
    })
    .iter()
    .map(|l| l.edges)
    .collect()
}

/// The corners of a path's bounds: its least and greatest x and y.
fn extent(path: &Path) -> (f64, f64, f64, f64) {
    let b = path.control_bounds();
    (b.x, b.y, b.x + b.width, b.y + b.height)
}

fn near(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
        .iter()
        .all(|(x, y)| (x - y).abs() < 1e-9)
}

/// A shape of 100 by 50 px at 10, 20 with `prst` geometry and a black line
/// a third of a pixel wide.
fn outlined(prst: &str) -> String {
    let line = format!(r#"<a:noFill/><a:ln w="3175">{}</a:ln>"#, solid("000000"));
    rect_shape(2, (10, 20, 100, 50), "", &line)
        .replace(r#"prst="rect""#, &format!(r#"prst="{prst}""#))
}

fn connector(prst: &str, (cx, cy): (i64, i64), rot: i64) -> String {
    let r = if rot == 0 {
        String::new()
    } else {
        format!(r#" rot="{}""#, rot * 60000)
    };
    format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name="c3"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm{r}><a:off x="95250" y="95250"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom><a:ln w="3175">{}</a:ln></p:spPr></p:cxnSp>"#,
        cx * 9525,
        cy * 9525,
        solid("000000")
    )
}

/// PowerPoint draws crisp every straight side along an axis of a shape that
/// lands axis-aligned, turned by a quarter too, whatever its geometry, and
/// anti-aliased a shape turned by 30 degrees; an inset line it places by a
/// rule of its own.
#[test]
fn an_outline_is_crisp_where_powerpoint_draws_it_crisp() {
    let rect = outlined("rect");
    let turned = |deg: i64| rect.replace("<a:xfrm>", &format!(r#"<a:xfrm rot="{}">"#, deg * 60000));
    assert_eq!(stroke_edges(turned(90)), [EdgeMode::Crisp]);
    assert_eq!(stroke_edges(turned(30)), [EdgeMode::Smooth]);
    for prst in [
        "roundRect",
        "ellipse",
        "triangle",
        "rtTriangle",
        "snip1Rect",
        "homePlate",
    ] {
        assert_eq!(stroke_edges(outlined(prst)), [EdgeMode::Crisp], "{prst}");
    }
    let inset = rect.replace(r#"<a:ln w="3175">"#, r#"<a:ln w="3175" algn="in">"#);
    assert_eq!(stroke_edges(inset.clone()), [EdgeMode::Inset]);
    let turned_inset = inset.replace("<a:xfrm>", &format!(r#"<a:xfrm rot="{}">"#, 30 * 60000));
    assert_eq!(stroke_edges(turned_inset), [EdgeMode::Smooth]);
}

/// PowerPoint fits a shape's geometry to its box with the box's edges on
/// the pixel grid, so the line carries the box: a side inside it, an
/// arrow's shaft or a cube's front face, lands where the fitted geometry
/// puts it (`remaining`).
#[test]
fn a_crisp_outline_carries_the_box_its_geometry_fits() {
    let drawn = lines(&Fixture {
        slide: outlined("rightArrow"),
        ..Fixture::default()
    });
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].edges, EdgeMode::Crisp);
    assert_eq!(drawn[0].frame, Some(Rect::new(0.0, 0.0, 100.0, 50.0)));
    // A layered preset's every line too, unfilled or filled (its shaded
    // faces drawn as layers).
    let filled = |prst: &str| {
        outlined(prst).replace("<a:noFill/><a:ln", &format!("{}<a:ln", solid("4472C4")))
    };
    for (prst, slide) in ["cube", "can", "bevel", "foldedCorner"]
        .into_iter()
        .flat_map(|prst| [(prst, outlined(prst)), (prst, filled(prst))])
    {
        let drawn = lines(&Fixture {
            slide,
            ..Fixture::default()
        });
        assert!(!drawn.is_empty(), "{prst}");
        for line in &drawn {
            assert_eq!(line.edges, EdgeMode::Crisp, "{prst}");
            assert_eq!(line.frame, Some(Rect::new(0.0, 0.0, 100.0, 50.0)), "{prst}");
        }
    }
}

/// A rectangle's dash pattern starts at its top-left corner and runs
/// clockwise, in PowerPoint 16.114's drawing and its PDF (`remaining`).
#[test]
fn a_dashed_rectangle_starts_at_its_top_left_corner() {
    let line = format!(
        r#"<a:noFill/><a:ln w="12700">{}<a:prstDash val="dash"/></a:ln>"#,
        solid("000000")
    );
    let drawn = lines(&Fixture {
        slide: rect_shape(2, (10, 20, 100, 50), "", &line),
        ..Fixture::default()
    });
    assert_eq!(drawn.len(), 1);
    let els = drawn[0].path.elements();
    assert_eq!(els[0], PathEl::MoveTo(Point::new(0.0, 0.0)));
    assert_eq!(els[1], PathEl::LineTo(Point::new(100.0, 0.0)));
}

#[test]
fn an_open_custom_path_is_crisp_side_by_side() {
    // An open path in a shape follows the outline rule on its segments (the
    // first and last read crisp), unlike a connector's.
    let open = r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="40" h="24" fill="none"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="20" y="0"/></a:lnTo><a:lnTo><a:pt x="20" y="24"/></a:lnTo><a:lnTo><a:pt x="40" y="24"/></a:lnTo></a:path></a:pathLst></a:custGeom>"#;
    let shape =
        outlined("rect").replace(r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#, open);
    assert_eq!(stroke_edges(shape), [EdgeMode::Crisp]);
}

/// PowerPoint moves a connector's line whole, the top-left corner of its
/// bounds onto a band's centre, straight or bent, and anti-aliases one
/// turned by 30 degrees.
#[test]
fn a_connector_line_is_anchored() {
    assert_eq!(
        stroke_edges(connector("line", (40, 0), 0)),
        [EdgeMode::Anchored]
    );
    assert_eq!(
        stroke_edges(connector("line", (0, 40), 0)),
        [EdgeMode::Anchored]
    );
    for prst in ["bentConnector2", "bentConnector3", "curvedConnector3"] {
        assert_eq!(
            stroke_edges(connector(prst, (40, 24), 0)),
            [EdgeMode::Anchored],
            "{prst}"
        );
        assert_eq!(
            stroke_edges(connector(prst, (40, 24), 30)),
            [EdgeMode::Smooth],
            "{prst} turned"
        );
    }
    // A line stopped under its arrowhead is moved whole too (`remaining`).
    let arrow = connector("straightConnector1", (40, 0), 0)
        .replace("</a:ln>", r#"<a:tailEnd type="triangle"/></a:ln>"#);
    assert_eq!(stroke_edges(arrow)[0], EdgeMode::Anchored);
}

fn with_picture(slide: String) -> Fixture {
    Fixture {
        slide,
        assets: vec![("media/four.png".into(), four_colour_png())],
        slide_rels: vec![Relationship {
            id: "rIdP".into(),
            kind: RelKind::Image,
            target: RelTarget::Asset("media/four.png".into()),
        }],
        ..Fixture::default()
    }
}

#[test]
fn a_picture_filled_shape_has_a_crisp_outline() {
    let rest = format!(
        r#"<a:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:ln w="12700">{}</a:ln>"#,
        solid("000000")
    );
    let drawn = lines(&with_picture(rect_shape(2, (10, 20, 100, 50), "", &rest)));
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].edges, EdgeMode::Crisp);
}

/// A picture with `geometry` (a `prstGeom` token), turned by `rot` degrees,
/// at 10, 20 and 100 by 50 px, with a black line 1 pt wide.
fn picture(geometry: &str, rot: i64) -> Fixture {
    let r = if rot == 0 {
        String::new()
    } else {
        format!(r#" rot="{}""#, rot * 60000)
    };
    with_picture(format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="p2"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm{r}><a:off x="95250" y="190500"/><a:ext cx="952500" cy="476250"/></a:xfrm><a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom><a:ln w="12700">{}</a:ln></p:spPr></p:pic>"#,
        solid("000000")
    ))
}

#[test]
fn a_picture_line_lies_outside_the_picture() {
    // A rectangle's line strokes the frame grown by half its width, as
    // PowerPoint's PDF does, drawn on the pixels as PowerPoint draws it.
    let w = 4.0 / 3.0;
    let drawn = lines(&picture("rect", 0));
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].edges, EdgeMode::Outside);
    assert_eq!(drawn[0].width, w);
    assert!(
        near(
            extent(&drawn[0].path),
            (-w / 2.0, -w / 2.0, 100.0 + w / 2.0, 50.0 + w / 2.0)
        ),
        "{:?}",
        extent(&drawn[0].path)
    );
    assert_eq!(drawn[0].clip, None);
    // Turned, it lies outside still and draws smooth.
    let turned = lines(&picture("rect", 30));
    assert_eq!(turned[0].edges, EdgeMode::Smooth);
    assert!(near(
        extent(&turned[0].path),
        (-w / 2.0, -w / 2.0, 100.0 + w / 2.0, 50.0 + w / 2.0)
    ));
    // Other geometry: its outline moved out by half the width, stroked at
    // the width and drawn as the rectangle's line is (`remaining`).
    for prst in ["roundRect", "ellipse", "triangle"] {
        let drawn = lines(&picture(prst, 0));
        assert_eq!(drawn.len(), 1, "{prst}");
        assert_eq!(drawn[0].edges, EdgeMode::Outside, "{prst}");
        assert_eq!(drawn[0].width, w, "{prst}");
        assert_eq!(drawn[0].clip, None, "{prst}");
        // The bounds of the curves' control points: a triangle's corners
        // are rounded, their curves reaching a little past the offset.
        let (x0, y0, x1, y1) = extent(&drawn[0].path);
        for (got, want) in [(x0, -w / 2.0), (x1, 100.0 + w / 2.0), (y1, 50.0 + w / 2.0)] {
            assert!(
                (got - want).abs() < 0.1,
                "{prst}: {:?}",
                extent(&drawn[0].path)
            );
        }
        assert!(y0 < -w / 2.0 + 0.1, "{prst}: {:?}", extent(&drawn[0].path));
    }
}

#[test]
fn a_rectangle_inset_line_is_drawn_where_powerpoint_pdf_draws_it() {
    // PowerPoint's PDF strokes the rectangle inset by half the width less
    // 3048 EMU at the stated width, uncut: a 1/3 px line reaches outside the
    // edge.
    for (emu, w) in [(3175, 1.0 / 3.0), (12700, 4.0 / 3.0)] {
        let line = format!(
            r#"<a:noFill/><a:ln w="{emu}" algn="in">{}</a:ln>"#,
            solid("000000")
        );
        let drawn = lines(&Fixture {
            slide: rect_shape(2, (10, 20, 100, 50), "", &line),
            ..Fixture::default()
        });
        assert_eq!(drawn.len(), 1);
        assert_eq!(drawn[0].width, w);
        assert_eq!(drawn[0].clip, None);
        let by = w / 2.0 - 3048.0 / 9525.0;
        assert!(
            near(extent(&drawn[0].path), (by, by, 100.0 - by, 50.0 - by)),
            "{emu}: {:?}",
            extent(&drawn[0].path)
        );
    }
    // Other geometry draws the line on itself moved in by half the width,
    // uncut (`outline_moved_tests`).
    let line = format!(
        r#"<a:noFill/><a:ln w="12700" algn="in">{}</a:ln>"#,
        solid("000000")
    );
    let drawn = lines(&Fixture {
        slide: rect_shape(2, (10, 20, 100, 50), "", &line)
            .replace(r#"prst="rect""#, r#"prst="ellipse""#),
        ..Fixture::default()
    });
    assert_eq!(drawn[0].width, 4.0 / 3.0);
    assert_eq!(drawn[0].clip, None);
    // The flattened ellipse reaches its extremes within a fiftieth.
    let (x0, y0, x1, y1) = extent(&drawn[0].path);
    let half = 2.0 / 3.0;
    for (got, want) in [
        (x0, half),
        (y0, half),
        (x1, 100.0 - half),
        (y1, 50.0 - half),
    ] {
        assert!((got - want).abs() < 0.02, "{got} not {want}");
    }
    // A compound line on a rectangle is drawn on the same path, uncut,
    // placed by its own rule (`outline_moved_tests`).
    let double = rect_shape(2, (10, 20, 100, 50), "", &line)
        .replace(r#"algn="in">"#, r#"algn="in" cmpd="dbl">"#);
    let drawn = lines(&Fixture {
        slide: double,
        ..Fixture::default()
    });
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].clip, None);
    assert_eq!(drawn[0].edges, EdgeMode::InsetCompound);
}

#[test]
fn a_rectangle_inset_line_leaves_the_fill_on_the_whole_rectangle() {
    let line = format!(
        r#"{}<a:ln w="12700" algn="in">{}</a:ln>"#,
        solid("FF0000"),
        solid("000000")
    );
    let drawn = render(&Fixture {
        slide: rect_shape(2, (10, 20, 100, 50), "", &line),
        ..Fixture::default()
    });
    let Some(Item::Group(g)) = drawn.list.items.last() else {
        panic!("the shape's group");
    };
    let fills: Vec<&Path> = g
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Path(p) if p.fill.is_some() => Some(&p.path),
            _ => None,
        })
        .collect();
    assert_eq!(fills.len(), 1);
    assert!(
        near(extent(fills[0]), (0.0, 0.0, 100.0, 50.0)),
        "{:?}",
        extent(fills[0])
    );
    let mut strokes = Vec::new();
    lines_in(&g.items, None, &mut strokes);
    let by = 2.0 / 3.0 - 3048.0 / 9525.0;
    assert_eq!(strokes.len(), 1);
    assert!(near(
        extent(&strokes[0].path),
        (by, by, 100.0 - by, 50.0 - by)
    ));
}
