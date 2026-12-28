//! Where the links of a slide's elements answer: on the elements themselves.

use typecore_draw::{Item, Jump, Link, Rect};
use typecore_render::boxes::edit::HitRule;
use typecore_render::boxes::links::{LinkAreas, POINTS_TESTED};

use crate::slide::{RenderOptions, Rendered, render_slide};
use crate::test_support::Fixture;

/// EMU of a px of the slide.
const PX: i64 = 9525;
const RULE: HitRule = HitRule {
    tolerance: 2.0,
    unfilled_inside: true,
    templates: false,
};

fn xfrm(name: &str, (x, y, w, h): (i64, i64, i64, i64), more: &str) -> String {
    format!(
        r#"<{name}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>{more}</{name}>"#,
        x * PX,
        y * PX,
        w * PX,
        h * PX
    )
}

fn hover(jump: &str) -> String {
    format!(r#"<a:hlinkHover r:id="" action="ppaction://hlinkshowjump?jump={jump}"/>"#)
}

/// A shape of the preset `geometry` filled with `fill`, its line 1 px, linked by `link`.
fn shape(geometry: &str, frame: (i64, i64, i64, i64), fill: &str, link: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s">{link}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom>{fill}<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr></p:sp>"#,
        xfrm("a:xfrm", frame, "")
    )
}

/// The slide that holds `elements`, drawn as `options` say, and its links.
fn drawn(elements: &str, options: &RenderOptions<'_>) -> (Rendered, LinkAreas) {
    let deck = Fixture {
        slide: elements.to_owned(),
        ..Fixture::default()
    }
    .deck();
    let drawn = render_slide(&deck, 0, options).expect("a slide");
    let areas = LinkAreas::of(&drawn.list, drawn.faces.as_slice(), &drawn.elements);
    (drawn, areas.expect("the areas"))
}

/// The link the pointer follows at `at` of a slide that holds `elements`.
fn at(elements: &str, at: (f64, f64)) -> Option<Link> {
    let (drawn, areas) = drawn(elements, &RenderOptions::default());
    let points = areas.points(at, |_, at| Some(at));
    areas
        .answering(&drawn.elements, &RULE, at, &points)
        .next()
        .and_then(|(_, a)| a.hover.clone())
}

/// A shape's link answers inside its outline, whether it paints there or not, and on its line as far
/// as a line is reached: not in the corners of an ellipse's or a triangle's box, and beside a
/// slanted line not at all. PowerPoint 16.114 follows the links of the same shapes at the same
/// places (measured in a show).
#[test]
fn a_link_answers_on_its_element() {
    let next = Some(Link::Internal(Jump::Next));
    let link = hover("nextslide");
    let grey = r#"<a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill>"#;
    let frame = (100, 100, 200, 100);
    let line = shape("line", frame, "", &link);
    let stroke = r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#;
    let unseen = shape("rect", frame, "<a:noFill/>", &link).replace(stroke, "<a:noFill/></a:ln>");
    let words = r#"</p:spPr><p:txBody><a:bodyPr anchor="t"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1200"/><a:t>I</a:t></a:r></a:p></p:txBody>"#;
    let text_box = unseen.replace("</p:spPr>", words);
    for (what, element, on, off) in [
        (
            "a hollow rectangle",
            shape("rect", frame, "<a:noFill/>", &link),
            (200.0, 150.0),
            (200.0, 210.0),
        ),
        (
            "a rectangle",
            shape("rect", frame, grey, &link),
            (200.0, 150.0),
            (200.0, 210.0),
        ),
        (
            "an ellipse",
            shape("ellipse", frame, grey, &link),
            (200.0, 150.0),
            (106.0, 106.0),
        ),
        (
            "a triangle",
            shape("triangle", frame, grey, &link),
            (200.0, 180.0),
            (106.0, 106.0),
        ),
        ("a line", line, (200.0, 150.0), (270.0, 110.0)),
        (
            "a rectangle's edge from beside it",
            shape("rect", frame, grey, &link),
            (98.0, 150.0),
            (96.0, 150.0),
        ),
        (
            "a shape that paints nothing",
            unseen,
            (200.0, 150.0),
            (200.0, 210.0),
        ),
        (
            "a text box beside its words",
            text_box,
            (290.0, 190.0),
            (290.0, 210.0),
        ),
    ] {
        assert_eq!(at(&element, on), next, "{what}");
        assert_eq!(at(&element, off), None, "{what}: off it");
    }
}

/// A linked shape that paints neither its inside nor its line says the box its link covers, which
/// what it draws does not; any other shape says none.
#[test]
fn a_linked_shape_that_paints_nothing_says_its_box() {
    let click = r#"<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#;
    let grey = r#"<a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill>"#;
    let frame = (100, 100, 200, 100);
    let line = r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#;
    let bare = |s: String| s.replace(line, "<a:noFill/></a:ln>");
    let area = |element: String| {
        let deck = Fixture {
            slide: element,
            ..Fixture::default()
        }
        .deck();
        let drawn = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
        let mut found = Vec::new();
        for item in &drawn.list.items {
            item.visit(&mut |i| {
                if let Item::Group(g) = i
                    && g.key.as_ref().is_some_and(|k| k.as_str() == "slide/0")
                {
                    found.push(g.link_area);
                }
                Ok(())
            })
            .expect("visited");
        }
        assert_eq!(found.len(), 1, "{found:?}");
        found[0]
    };
    let hollow = "<a:noFill/>";
    let own = Some(Rect::new(0.0, 0.0, 200.0, 100.0));
    assert_eq!(area(bare(shape("rect", frame, hollow, click))), own);
    assert_eq!(
        area(bare(shape("rect", frame, hollow, ""))),
        None,
        "no link"
    );
    assert_eq!(
        area(bare(shape("rect", frame, grey, click))),
        None,
        "filled"
    );
    assert_eq!(area(shape("rect", frame, hollow, click)), None, "outlined");
}

/// A group's link answers on its elements and not in the gap between them, and an element of the
/// group with a link of its own answers with that one.
#[test]
fn a_groups_link_answers_on_its_elements() {
    let grey = r#"<a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill>"#;
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="g">{}</p:cNvPr><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{}</p:grpSpPr>{}{}</p:grpSp>"#,
        hover("nextslide"),
        xfrm(
            "a:xfrm",
            (100, 100, 200, 60),
            &format!(
                r#"<a:chOff x="{0}" y="{0}"/><a:chExt cx="{1}" cy="{2}"/>"#,
                100 * PX,
                200 * PX,
                60 * PX
            )
        ),
        shape("rect", (100, 100, 60, 60), grey, &hover("lastslide")),
        shape("rect", (240, 100, 60, 60), grey, ""),
    );
    let jump = |j| Some(Link::Internal(j));
    assert_eq!(at(&group, (130.0, 130.0)), jump(Jump::Last), "its own link");
    assert_eq!(at(&group, (270.0, 130.0)), jump(Jump::Next), "the group's");
    assert_eq!(at(&group, (200.0, 130.0)), None, "the gap");
}

/// Of twelve shapes in a row only the second has a link. The eleventh and the twelfth, whose keys
/// begin with the second's, do not answer with it.
#[test]
fn a_link_answers_on_no_element_whose_key_begins_with_its_own() {
    let grey = r#"<a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill>"#;
    let row: String = (0..12)
        .map(|i| {
            let link = if i == 1 {
                hover("nextslide")
            } else {
                String::new()
            };
            shape("rect", (100 * i, 100, 60, 60), grey, &link)
        })
        .collect();
    let next = Some(Link::Internal(Jump::Next));
    for i in 0..9 {
        let expected = next.clone().filter(|_| i == 1);
        assert_eq!(at(&row, (100.0 * f64::from(i) + 30.0, 130.0)), expected);
    }
    // An editor records the elements without a link too.
    let options = RenderOptions {
        edit_geometry: true,
        ..RenderOptions::default()
    };
    let (drawn, areas) = drawn(&row, &options);
    let on = |key: &str, x: f64, left: &mut usize| {
        areas
            .elements
            .on_element(&drawn.elements, key, (x, 130.0), &RULE, left)
    };
    let second = drawn.elements[1].key.as_str();
    assert!(drawn.elements[10].key.starts_with(second));
    let mut left = POINTS_TESTED;
    assert_eq!(on(second, 130.0, &mut left), Some(true));
    let one = POINTS_TESTED - left;
    assert_eq!(on(second, 1030.0, &mut left), Some(false));
    assert_eq!(POINTS_TESTED - left, 2 * one, "one outline each time");
    assert_eq!(
        on(second, 130.0, &mut (one - 1)),
        None,
        "no more to go through"
    );
}
