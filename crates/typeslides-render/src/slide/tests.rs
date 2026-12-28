//! Slides drawn end to end from decks written as XML.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, DisplayList, EdgeMode, Item, Jump, Link, Paint};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use super::*;
use crate::test_support::{Fixture, four_colour_png, rect_shape};

fn colour(hex: &str) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), 1.0)
}

fn render(f: &Fixture) -> Rendered {
    render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide")
}

fn solid(hex: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{hex}"/></a:solidFill>"#)
}

fn bg(fill: &str) -> String {
    format!("<p:bg><p:bgPr>{fill}<a:effectLst/></p:bgPr></p:bg>")
}

/// The fill colour of a path item.
fn fill_colour(item: &Item) -> Option<ResolvedColor> {
    match item {
        Item::Path(p) => match p.fill.as_ref().map(|f| &f.paint) {
            Some(Paint::Solid(c)) => Some(*c),
            _ => None,
        },
        _ => None,
    }
}

/// The keys of the top-level groups.
fn keys(list: &DisplayList) -> Vec<String> {
    list.items
        .iter()
        .filter_map(|i| match i {
            Item::Group(g) => g.key.as_ref().map(|k| k.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_empty_slide_is_white_at_the_slides_size() {
    let drawn = render(&Fixture::default());
    assert_eq!(drawn.list.bounds().width, 960.0);
    assert_eq!(drawn.list.bounds().height, 540.0);
    assert_eq!(drawn.list.items.len(), 1);
    assert_eq!(fill_colour(&drawn.list.items[0]), Some(colour("FFFFFF")));
    assert!(drawn.not_drawn.is_empty());
}

#[test]
fn a_solid_background_is_one_crisp_rectangle() {
    let drawn = render(&Fixture {
        slide_bg: bg(&solid("FF0000")),
        ..Fixture::default()
    });
    assert_eq!(drawn.list.items.len(), 1);
    assert_eq!(fill_colour(&drawn.list.items[0]), Some(colour("FF0000")));
    let Item::Path(p) = &drawn.list.items[0] else {
        panic!("a rectangle");
    };
    assert_eq!(p.edges, EdgeMode::Crisp);
}

#[test]
fn a_background_with_no_fill_is_white() {
    let drawn = render(&Fixture {
        slide_bg: bg("<a:noFill/>"),
        ..Fixture::default()
    });
    assert_eq!(fill_colour(&drawn.list.items[0]), Some(colour("FFFFFF")));
}

#[test]
fn a_translucent_background_lies_over_white() {
    let drawn = render(&Fixture {
        slide_bg: bg(
            r#"<a:solidFill><a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr></a:solidFill>"#,
        ),
        ..Fixture::default()
    });
    assert_eq!(drawn.list.items.len(), 2);
    assert_eq!(fill_colour(&drawn.list.items[0]), Some(colour("FFFFFF")));
    assert_eq!(
        fill_colour(&drawn.list.items[1]).map(|c| c.alpha),
        Some(0.5)
    );
}

#[test]
fn the_layouts_background_is_inherited() {
    let drawn = render(&Fixture {
        layout_bg: bg(&solid("00FF00")),
        master_bg: bg(&solid("0000FF")),
        ..Fixture::default()
    });
    assert_eq!(fill_colour(&drawn.list.items[0]), Some(colour("00FF00")));
}

/// A background stating an effect container draws nothing, the master's included
/// (`testing/powerpoint-probes/not-drawn`, `same-background-dag`).
#[test]
fn a_background_stating_an_effect_container_draws_nothing() {
    for dag in [
        "<a:effectDag/>",
        r#"<a:effectDag><a:cont type="sib"><a:outerShdw dist="101600" dir="2700000"><a:srgbClr val="FF0000"/></a:outerShdw></a:cont></a:effectDag>"#,
    ] {
        let drawn = render(&Fixture {
            slide_bg: format!("<p:bg><p:bgPr>{}{dag}</p:bgPr></p:bg>", solid("E0F0FF")),
            master_bg: bg(&solid("FFFF00")),
            ..Fixture::default()
        });
        assert_eq!(drawn.list.items.len(), 1, "{dag}");
        assert_eq!(
            fill_colour(&drawn.list.items[0]),
            Some(colour("FFFFFF")),
            "{dag}"
        );
    }
}

fn three_parts() -> Fixture {
    Fixture {
        master: rect_shape(2, (0, 0, 10, 10), "", &solid("111111")),
        layout: rect_shape(2, (0, 0, 10, 10), "", &solid("222222")),
        slide: rect_shape(2, (0, 0, 10, 10), "", &solid("333333")),
        ..Fixture::default()
    }
}

#[test]
fn the_masters_and_the_layouts_shapes_lie_under_the_slides() {
    let drawn = render(&three_parts());
    assert_eq!(keys(&drawn.list), ["master/0", "layout/0", "slide/0"]);
}

#[test]
fn a_layout_hiding_the_master_keeps_its_own_shapes() {
    let drawn = render(&Fixture {
        layout_attrs: r#"showMasterSp="0""#.into(),
        ..three_parts()
    });
    assert_eq!(keys(&drawn.list), ["layout/0", "slide/0"]);
}

#[test]
fn a_slide_hiding_the_master_hides_the_layouts_shapes_too() {
    let drawn = render(&Fixture {
        slide_attrs: r#"showMasterSp="0""#.into(),
        ..three_parts()
    });
    assert_eq!(keys(&drawn.list), ["slide/0"]);
}

#[test]
fn a_layouts_placeholders_are_templates_and_not_drawn() {
    let drawn = render(&Fixture {
        layout: rect_shape(
            2,
            (0, 0, 10, 10),
            r#"<p:ph type="title"/>"#,
            &solid("222222"),
        ) + &rect_shape(3, (0, 0, 10, 10), "", &solid("222222")),
        slide: rect_shape(
            2,
            (0, 0, 10, 10),
            r#"<p:ph type="title"/>"#,
            &solid("333333"),
        ),
        ..Fixture::default()
    });
    assert_eq!(keys(&drawn.list), ["layout/1", "slide/0"]);
}

#[test]
fn a_hidden_shape_is_not_drawn() {
    let hidden = rect_shape(2, (0, 0, 10, 10), "", &solid("333333"))
        .replace(r#"name="s2"/>"#, r#"name="s2" hidden="1"/>"#);
    let drawn = render(&Fixture {
        slide: hidden,
        ..Fixture::default()
    });
    assert!(keys(&drawn.list).is_empty());
}

#[test]
fn a_crisp_rectangle_draws_its_outline_apart_and_crisp() {
    let line = format!(
        r#"{}<a:ln w="12700">{}</a:ln>"#,
        solid("FF0000"),
        solid("0000FF")
    );
    let drawn = render(&Fixture {
        slide: rect_shape(2, (10, 20, 100, 50), "", &line),
        ..Fixture::default()
    });
    let Item::Group(g) = &drawn.list.items[1] else {
        panic!("the shape's group");
    };
    assert_eq!(g.transform, Affine::translate(10.0, 20.0));
    assert_eq!(g.items.len(), 2);
    let (Item::Path(fill), Item::Path(stroke)) = (&g.items[0], &g.items[1]) else {
        panic!("a fill and a stroke");
    };
    assert_eq!(fill.edges, EdgeMode::Crisp);
    assert!(fill.stroke.is_none());
    assert_eq!(stroke.edges, EdgeMode::Crisp);
    assert!(stroke.fill.is_none());
    assert_eq!(stroke.stroke.as_ref().map(|s| s.width()), Some(4.0 / 3.0));
}

/// A shape stating no geometry draws neither its fill nor its line, as PowerPoint 16.113.4
/// for Mac drew it (`testing/powerpoint-probes/vrt-variants`, `no-geometry`); the same shape
/// with a rectangle draws both.
#[test]
fn a_shape_stating_no_geometry_draws_no_body() {
    let line = format!(
        r#"{}<a:ln w="12700">{}</a:ln>"#,
        solid("FF0000"),
        solid("0000FF")
    );
    let paths = |slide: String| {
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
        let drawn = render(&Fixture {
            slide,
            ..Fixture::default()
        });
        count(&drawn.list.items[1..])
    };
    let shape = rect_shape(2, (10, 20, 100, 50), "", &line);
    assert_eq!(paths(shape.clone()), 2);
    let bare = shape.replace(r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#, "");
    assert_eq!(paths(bare), 0);
}

#[test]
fn a_turned_rectangle_keeps_smooth_edges() {
    let shape = rect_shape(2, (10, 20, 100, 50), "", &solid("FF0000"))
        .replace("<a:xfrm>", r#"<a:xfrm rot="1800000">"#);
    let drawn = render(&Fixture {
        slide: shape,
        ..Fixture::default()
    });
    let Item::Group(g) = &drawn.list.items[1] else {
        panic!("the shape's group");
    };
    let Item::Path(p) = &g.items[0] else {
        panic!("a path");
    };
    assert_eq!(p.edges, EdgeMode::Smooth);
}

#[test]
fn a_shape_takes_its_fill_from_its_style_reference() {
    let styled = rect_shape(2, (0, 0, 10, 10), "", "").replace(
        "</p:spPr>",
        r#"</p:spPr><p:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent2"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></p:style>"#,
    );
    let drawn = render(&Fixture {
        slide: styled,
        fmt_scheme: Some(
            r#"<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln/><a:ln/><a:ln/></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>"#.into(),
        ),
        ..Fixture::default()
    });
    let Item::Group(g) = &drawn.list.items[1] else {
        panic!("the shape's group");
    };
    assert_eq!(fill_colour(&g.items[0]), Some(colour("ED7D31")));
}

/// A style reference's index is any number a deck states: one past the fill styles, or at either
/// end of the 64-bit range, draws no fill and does not overflow the arithmetic that picks the
/// style.
#[test]
fn a_style_reference_index_at_the_edge_of_the_range_names_no_fill() {
    const FORMATS: &str = r#"<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln/></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>"#;
    for idx in [
        "-9223372036854775808",
        "-1",
        "1000",
        "1002",
        "4294967295",
        "9223372036854775807",
    ] {
        let styled = rect_shape(2, (0, 0, 10, 10), "", "").replace(
            "</p:spPr>",
            &format!(
                r#"</p:spPr><p:style><a:lnRef idx="{idx}"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="{idx}"><a:schemeClr val="accent2"/></a:fillRef><a:effectRef idx="{idx}"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></p:style>"#
            ),
        );
        let drawn = render(&Fixture {
            slide: styled,
            fmt_scheme: Some(FORMATS.into()),
            ..Fixture::default()
        });
        let Item::Group(g) = &drawn.list.items[1] else {
            panic!("{idx}: the shape's group");
        };
        assert_eq!(g.items.first().and_then(fill_colour), None, "{idx}");
    }
}

#[test]
fn a_shape_showing_the_background_paints_what_the_background_painted() {
    let shape = rect_shape(2, (0, 0, 10, 10), "", "").replace("<p:sp>", r#"<p:sp useBgFill="1">"#);
    let drawn = render(&Fixture {
        slide: shape,
        slide_bg: bg(&solid("ABCDEF")),
        ..Fixture::default()
    });
    let Item::Group(g) = &drawn.list.items[1] else {
        panic!("the shape's group");
    };
    assert_eq!(fill_colour(&g.items[0]), Some(colour("ABCDEF")));
}

/// A group's outer shadow is cast once from all of its shapes together, under all of them, as
/// PowerPoint 16.114 draws it (`testing/powerpoint-probes/reflections`).
#[test]
fn a_groups_shadow_is_cast_once_from_all_of_its_shapes() {
    let e = 9525;
    let shadow = r#"<a:effectLst><a:outerShdw blurRad="0" dist="101600" dir="2700000" algn="tl"><a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst>"#;
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="5" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{s}" cy="{s}"/><a:chOff x="0" y="0"/><a:chExt cx="{s}" cy="{s}"/></a:xfrm>{shadow}</p:grpSpPr>{}{}</p:grpSp>"#,
        rect_shape(6, (0, 0, 40, 40), "", &solid("4472C4")),
        rect_shape(7, (60, 60, 40, 40), "", &solid("4472C4")),
        s = 100 * e,
    );
    let drawn = render(&Fixture {
        slide: group,
        ..Fixture::default()
    });
    let Item::Group(g) = &drawn.list.items[1] else {
        panic!("the group");
    };
    let shadowed = g
        .items
        .iter()
        .filter(|child| match child {
            Item::Group(c) => c
                .items
                .iter()
                .any(|i| matches!(i, Item::Group(copy) if copy.filter.is_some())),
            _ => false,
        })
        .count();
    assert_eq!(shadowed, 1);
}

/// An outline painted with a pattern strokes in it, as PowerPoint 16.114 for Mac drew one
/// with both colours and with neither (`testing/powerpoint-probes/not-drawn`, `pattern`).
#[test]
fn a_patterned_outline_strokes_in_its_pattern() {
    for pattern in [
        r#"<a:pattFill prst="lgCheck"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr><a:bgClr><a:srgbClr val="0000FF"/></a:bgClr></a:pattFill>"#,
        r#"<a:pattFill prst="lgCheck"/>"#,
    ] {
        let drawn = render(&Fixture {
            slide: rect_shape(
                6,
                (10, 10, 100, 60),
                "",
                &format!(r#"<a:noFill/><a:ln w="304800">{pattern}</a:ln>"#),
            ),
            ..Fixture::default()
        });
        let Item::Group(g) = &drawn.list.items[1] else {
            panic!("the shape");
        };
        let patterned = g.items.iter().any(|i| {
            matches!(i, Item::Path(p) if p.stroke.as_ref().is_some_and(|s| matches!(s.paint, Paint::Pattern(_))))
        });
        assert!(patterned, "{pattern}");
    }
}

#[test]
fn a_group_places_its_children_in_its_child_space() {
    let e = 9525;
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="5" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{}" y="0"/><a:ext cx="{}" cy="{}"/><a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/></a:xfrm>{}</p:grpSpPr>{}</p:grpSp>"#,
        100 * e,
        200 * e,
        200 * e,
        100 * e,
        100 * e,
        solid("00FF00"),
        rect_shape(6, (0, 0, 10, 10), "", "<a:grpFill/>")
    );
    let drawn = render(&Fixture {
        slide: group,
        ..Fixture::default()
    });
    let Item::Group(g) = &drawn.list.items[1] else {
        panic!("the group");
    };
    assert_eq!(g.key.as_ref().map(|k| k.as_str()), Some("slide/0"));
    assert_eq!(g.transform.matrix(), [2.0, 0.0, 0.0, 2.0, 100.0, 0.0]);
    let Item::Group(child) = &g.items[0] else {
        panic!("the child");
    };
    assert_eq!(child.key.as_ref().map(|k| k.as_str()), Some("slide/0.0"));
    // `a:grpFill` takes the group's fill.
    assert_eq!(fill_colour(&child.items[0]), Some(colour("00FF00")));
}

/// With no fonts to draw it in, a shape's text is left out and said so,
/// its geometry drawn, and a caller asking for every feature is refused.
#[test]
fn a_shapes_text_with_no_fonts_is_reported_and_its_geometry_drawn() {
    let shape = rect_shape(2, (0, 0, 10, 10), "", &solid("FF0000")).replace(
        "</p:sp>",
        "<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>x</a:t></a:r></a:p></p:txBody></p:sp>",
    );
    let f = Fixture {
        slide: shape,
        ..Fixture::default()
    };
    let drawn = render(&f);
    assert_eq!(keys(&drawn.list), ["slide/0"]);
    assert_eq!(
        drawn.not_drawn,
        [NotDrawn {
            key: "slide/0".into(),
            what: "shape text (no fonts given to draw it in)",
        }]
    );
    let refused = render_slide(
        &f.deck(),
        0,
        &RenderOptions {
            unported: Unported::Refuse,
            ..RenderOptions::default()
        },
    );
    assert_eq!(
        refused,
        Err(RenderError::NotImplemented(
            "shape text (no fonts given to draw it in)"
        ))
    );
}

#[test]
fn a_miter_limit_is_read_as_a_ratio_of_the_lines_width() {
    let stroke_of = |join: &str| {
        let line = format!(
            r#"<a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>{join}</a:ln>"#
        );
        let drawn = render(&Fixture {
            slide: rect_shape(
                2,
                (10, 10, 40, 30),
                "",
                &format!("{}{line}", solid("FF0000")),
            ),
            ..Fixture::default()
        });
        let Item::Group(g) = &drawn.list.items[1] else {
            panic!("the shape's group");
        };
        g.items
            .iter()
            .find_map(|i| match i {
                Item::Path(p) => p.stroke.clone(),
                _ => None,
            })
            .expect("a stroke")
    };
    // The limits PowerPoint 16.113.4 wrote to its PDF for each `lim`
    // (`testing/powerpoint-probes/miter-limit/readings.json`): `lim / 100000`,
    // held at one, and 8 for a miter stating none.
    for (lim, limit) in [
        (Some(0), 1.0),
        (Some(100_000), 1.0),
        (Some(150_000), 1.5),
        (Some(300_000), 3.0),
        (Some(800_000), 8.0),
        (None, 8.0),
    ] {
        let miter = lim.map_or_else(
            || "<a:miter/>".to_owned(),
            |l| format!(r#"<a:miter lim="{l}"/>"#),
        );
        assert_eq!(stroke_of(&miter).miter_limit(), limit, "{miter}");
    }
}

#[test]
fn a_shapes_link_is_carried_on_its_group() {
    let shape = rect_shape(2, (0, 0, 10, 10), "", &solid("FF0000")).replace(
        r#"name="s2"/>"#,
        r#"name="s2"><a:hlinkClick r:id="rId9"/></p:cNvPr>"#,
    );
    let drawn = render(&Fixture {
        slide: shape,
        slide_rels: vec![Relationship {
            id: "rId9".into(),
            kind: RelKind::Hyperlink,
            target: RelTarget::External("https://example.com".into()),
        }],
        ..Fixture::default()
    });
    let Item::Group(g) = &drawn.list.items[1] else {
        panic!("the shape's group");
    };
    assert_eq!(g.link, Some(Link::Url("https://example.com".into())));
}

/// Every element that states links carries both, where a press goes and where the pointer coming
/// onto it goes: a shape, a line, a table's frame.
#[test]
fn an_elements_links_for_a_press_and_for_the_pointer_are_carried_on_its_group() {
    let links = r#"<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/><a:hlinkHover r:id="" action="ppaction://hlinkshowjump?jump=lastslide"/>"#;
    let box_of = r#"<a:off x="0" y="0"/><a:ext cx="1270000" cy="635000"/>"#;
    let shape = rect_shape(2, (0, 0, 10, 10), "", &solid("FF0000"))
        .replace(r#"name="s2"/>"#, &format!(r#"name="s2">{links}</p:cNvPr>"#));
    let line = format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name="line">{links}</p:cNvPr><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm>{box_of}</a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="12700">{}</a:ln></p:spPr></p:cxnSp>"#,
        solid("000000")
    );
    let table = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="table">{links}</p:cNvPr><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm>{box_of}</p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblGrid><a:gridCol w="1270000"/></a:tblGrid><a:tr h="635000"><a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody><a:tcPr/></a:tc></a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#
    );
    for (what, element) in [("a shape", shape), ("a line", line), ("a table", table)] {
        let drawn = render(&Fixture {
            slide: element,
            ..Fixture::default()
        });
        let Item::Group(g) = &drawn.list.items[1] else {
            panic!("{what}: its group");
        };
        assert_eq!(g.link, Some(Link::Internal(Jump::Next)), "{what}");
        assert_eq!(g.hover, Some(Link::Internal(Jump::Last)), "{what}");
    }
}

#[test]
fn a_shape_with_no_box_draws_nothing() {
    let shape = r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#;
    let drawn = render(&Fixture {
        slide: shape.into(),
        ..Fixture::default()
    });
    assert!(keys(&drawn.list).is_empty());
}

/// Every drawing site draws a 2 by 2 picture as its one colour: a shape's
/// stretched and tiled picture fill and a picture background.
#[test]
fn every_drawing_site_draws_the_averaged_picture() {
    let blip = |mode: &str| format!(r#"<a:blipFill><a:blip r:embed="rIdP"/>{mode}</a:blipFill>"#);
    let stretched = rect_shape(
        2,
        (0, 0, 40, 30),
        "",
        &blip("<a:stretch><a:fillRect/></a:stretch>"),
    );
    let tiled = rect_shape(
        3,
        (50, 0, 40, 30),
        "",
        &blip(r#"<a:tile sx="100000" sy="100000"/>"#),
    );
    let drawn = render(&Fixture {
        slide: format!("{stretched}{tiled}"),
        slide_bg: format!(
            "<p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg>",
            blip("<a:stretch><a:fillRect/></a:stretch>")
        ),
        assets: vec![("media/four.png".into(), four_colour_png())],
        slide_rels: vec![Relationship {
            id: "rIdP".into(),
            kind: RelKind::Image,
            target: RelTarget::Asset("media/four.png".into()),
        }],
        ..Fixture::default()
    });
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    let images = drawn.list.images();
    // One image, held once for the three sites.
    assert_eq!(images.len(), 1);
    assert_eq!(
        crate::test_support::pixels_of(&images[0]),
        vec![[128, 128, 128, 255]; 4]
    );
}

#[test]
fn a_pattern_stating_no_colour_draws_black_on_white() {
    // PowerPoint drew `lgCheck` with no `a:fgClr` black and with no
    // `a:bgClr` white.
    let drawn = render(&Fixture {
        slide: rect_shape(2, (0, 0, 40, 30), "", r#"<a:pattFill prst="lgCheck"/>"#),
        ..Fixture::default()
    });
    let pattern = drawn
        .list
        .items
        .iter()
        .find_map(|item| match item {
            Item::Group(g) => g.items.iter().find_map(|i| match i {
                Item::Path(p) => match p.fill.as_ref().map(|f| &f.paint) {
                    Some(Paint::Pattern(pattern)) => Some(pattern.clone()),
                    _ => None,
                },
                _ => None,
            }),
            _ => None,
        })
        .expect("the box is filled with the pattern");
    let colours: Vec<_> = pattern.items.iter().filter_map(fill_colour).collect();
    assert_eq!(
        colours.first(),
        Some(&colour("FFFFFF")),
        "the background tile"
    );
    let cells = pattern.items.iter().find_map(|i| match i {
        Item::Group(g) => g.items.first().and_then(fill_colour),
        _ => None,
    });
    assert_eq!(cells, Some(colour("000000")), "the foreground cells");
}

#[test]
fn a_fill_overlay_painting_nothing_is_drawn_as_nothing_and_reported_as_nothing() {
    // PowerPoint left a red box red under each of these overlays.
    let plain = Fixture {
        slide: rect_shape(2, (0, 0, 40, 30), "", &solid("FF0000")),
        ..Fixture::default()
    };
    for overlay in [
        r#"<a:pattFill prst="lgCheck"/>"#,
        r#"<a:pattFill prst="lgCheck"><a:bgClr><a:srgbClr val="0000FF"/></a:bgClr></a:pattFill>"#,
        r#"<a:blipFill><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#,
        "<a:grpFill/>",
        "<a:noFill/>",
    ] {
        let f = Fixture {
            slide: rect_shape(
                2,
                (0, 0, 40, 30),
                "",
                &format!(
                    r#"{}<a:effectLst><a:fillOverlay blend="mult">{overlay}</a:fillOverlay></a:effectLst>"#,
                    solid("FF0000")
                ),
            ),
            ..Fixture::default()
        };
        let drawn = render(&f);
        assert!(
            drawn.not_drawn.is_empty(),
            "{overlay}: {:?}",
            drawn.not_drawn
        );
        assert!(
            drawn.approximated.is_empty(),
            "{overlay}: {:?}",
            drawn.approximated
        );
        assert_eq!(drawn.list, render(&plain).list, "{overlay}");
    }
}

/// An element drawn alone reads the slide's background only when it shows that background
/// through itself: over a picture background the plain shape's drawing holds no image, the
/// one with `@useBgFill` holds the background's one.
#[test]
fn an_element_drawn_alone_reads_the_background_only_when_it_shows_it() {
    let plain = rect_shape(2, (0, 0, 40, 30), "", &solid("00FF00"));
    let through = rect_shape(3, (50, 0, 40, 30), "", "<a:noFill/>").replacen(
        "<p:sp>",
        r#"<p:sp useBgFill="1">"#,
        1,
    );
    let deck = Fixture {
        slide: format!("{plain}{through}"),
        slide_bg: r#"<p:bg><p:bgPr><a:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:effectLst/></p:bgPr></p:bg>"#.into(),
        assets: vec![("media/four.png".into(), four_colour_png())],
        slide_rels: vec![Relationship {
            id: "rIdP".into(),
            kind: RelKind::Image,
            target: RelTarget::Asset("media/four.png".into()),
        }],
        ..Fixture::default()
    }
    .deck();
    let style = ElementStyle::default();
    let options = RenderOptions::default();
    let images = |key: &str| {
        render_element(&deck, 0, key, &style, &options)
            .expect("renders")
            .expect("draws")
            .list
            .images()
            .len()
    };
    assert_eq!(images("slide/0"), 0, "the plain shape reads no background");
    assert_eq!(
        images("slide/1"),
        1,
        "the shape showing the background reads it"
    );
}

/// A freeform whose path the page's geometries hold 32 of at most.
fn long_path() -> String {
    let lines: String = (0..1 << 16)
        .map(|x| format!(r#"<a:lnTo><a:pt x="{x}" y="{}"/></a:lnTo>"#, x % 2))
        .collect();
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:custGeom><a:pathLst><a:path w="65536" h="1"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>{lines}</a:path></a:pathLst></a:custGeom>{}</p:spPr></p:sp>"#,
        solid("111111")
    )
}

#[test]
fn elements_drawn_one_after_another_take_together_what_a_page_may() {
    const DRAWN: usize = 40;
    let deck = Fixture {
        slide: long_path(),
        ..Fixture::default()
    }
    .deck();
    let style = ElementStyle::default();
    let options = RenderOptions::default();
    let whole = |rendered: Result<Option<Rendered>, RenderError>| {
        let rendered = rendered.expect("renders").expect("draws");
        rendered.approximated.is_empty()
    };
    let mut elements = SlideElements::new(&deck, 0, &options);
    let drawn: Vec<bool> = (0..DRAWN)
        .map(|_| whole(elements.draw("slide/0", &style)))
        .collect();
    let first_past = drawn.iter().position(|whole| !whole);
    assert!(first_past.is_some_and(|at| at > 0), "{drawn:?}");
    assert!(!drawn[DRAWN - 1], "nothing is given back");
    assert!(
        whole(render_element(&deck, 0, "slide/0", &style, &options)),
        "a page of its own holds the shape"
    );
}

fn layout_drawn(f: &Fixture) -> Rendered {
    render_layout(&f.deck(), 0, 0, &RenderOptions::default()).expect("a layout")
}

#[test]
fn a_layout_is_drawn_with_its_masters_and_its_own_shapes_and_no_placeholder() {
    // PowerPoint's gallery draws neither part's placeholders, even one holding text, and no
    // slide's shape.
    let drawn = layout_drawn(&Fixture {
        master: rect_shape(
            2,
            (0, 0, 10, 10),
            r#"<p:ph type="title"/>"#,
            &solid("111111"),
        ) + &rect_shape(3, (0, 0, 10, 10), "", &solid("111111")),
        layout: rect_shape(
            2,
            (0, 0, 10, 10),
            r#"<p:ph type="title"/>"#,
            &solid("222222"),
        ) + &rect_shape(3, (0, 0, 10, 10), "", &solid("222222")),
        slide: rect_shape(2, (0, 0, 10, 10), "", &solid("333333")),
        ..Fixture::default()
    });
    assert_eq!(keys(&drawn.list), ["master/1", "layout/1"]);
}

#[test]
fn a_layout_hiding_the_master_is_drawn_without_its_shapes() {
    let drawn = layout_drawn(&Fixture {
        layout_attrs: r#"showMasterSp="0""#.into(),
        ..three_parts()
    });
    assert_eq!(keys(&drawn.list), ["layout/0"]);
}

#[test]
fn a_layout_takes_its_own_background() {
    let drawn = layout_drawn(&Fixture {
        layout_bg: bg(&solid("00FF00")),
        ..Fixture::default()
    });
    assert_eq!(fill_colour(&drawn.list.items[0]), Some(colour("00FF00")));
}

/// The icon boxes a layout's picture draws: paths outlined in the boxes' light grey.
fn icon_boxes(list: &DisplayList) -> usize {
    list.items
        .iter()
        .filter(|i| match i {
            Item::Path(p) => p.stroke.as_ref().is_some_and(|s| {
                s.paint == Paint::Solid(ResolvedColor::opaque(Rgb::new(0xED, 0xED, 0xED)))
            }),
            _ => false,
        })
        .count()
}

#[test]
fn a_layouts_empty_content_placeholders_show_their_insert_icons_and_text_ones_none() {
    // PowerPoint 16.114's gallery: six boxes on a large content placeholder, one on a picture
    // placeholder, none on a body or title placeholder (measured).
    let drawn = layout_drawn(&Fixture {
        layout: rect_shape(2, (40, 120, 640, 380), r#"<p:ph idx="1"/>"#, "")
            + &rect_shape(3, (700, 120, 200, 200), r#"<p:ph type="pic" idx="2"/>"#, "")
            + &rect_shape(4, (40, 20, 880, 80), r#"<p:ph type="title"/>"#, "")
            + &rect_shape(
                5,
                (700, 360, 200, 120),
                r#"<p:ph type="body" idx="3"/>"#,
                "",
            ),
        ..Fixture::default()
    });
    assert_eq!(icon_boxes(&drawn.list), 7);
}

#[test]
fn a_layout_not_in_the_deck_is_refused() {
    let deck = Fixture::default().deck();
    assert!(render_layout(&deck, 0, 5, &RenderOptions::default()).is_err());
    assert!(render_layout(&deck, 3, 0, &RenderOptions::default()).is_err());
}
