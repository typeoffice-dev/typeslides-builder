//! Effects played on a part of an element whose drawing holds the part more than once: a shadow and
//! a reflection are copies of a shape's body, its paragraphs, words and letters in them.

use typecore_draw::{Affine, DisplayList, Item, Point};
use typecore_render::renderer::copy_key;
use typeslides_model::deck::Deck;
use typeslides_model::read_part;
use typeslides_render::{letter_key, paragraph_key, word_key};

use crate::paragraph_tests::{self, fade_paragraph, paragraphs, text_box};
use crate::tests::{deck, effect, holds, raster, slide_xml, timing};
use crate::unit_tests::{fade_by, rest};
use crate::{At, SlideTimeline, play};

const BLACK: &str = r#"<a:srgbClr val="000000"/>"#;
const GLOW: &str = r#"<a:glow rad="127000"><a:srgbClr val="FFC000"/></a:glow>"#;
const REFLECTION: &str = r#"<a:reflection stA="50000" endPos="90000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>"#;

/// Two paragraphs in a text box with `effects` in its effect list.
fn text_with(effects: &str) -> String {
    text_box(2, &["Alpha bravo", "Charlie"]).replace(
        "</p:spPr>",
        &format!("<a:effectLst>{effects}</a:effectLst></p:spPr>"),
    )
}

/// `shape` alone in a group with `effects` in its effect list.
fn grouped(shape: &str, effects: &str) -> String {
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="12192000" cy="6858000"/><a:chOff x="0" y="0"/><a:chExt cx="12192000" cy="6858000"/></a:xfrm><a:effectLst>{effects}</a:effectLst></p:grpSpPr>{shape}</p:grpSp>"#
    )
}

fn slide(tree: &str, clicks: &[Vec<String>]) -> Deck {
    deck(&[slide_xml(tree, "308080", "", &timing(clicks))])
}

/// Each way a shape's effects draw it, by name, and how many copies of its words it makes.
fn dressed() -> Vec<(&'static str, String, usize)> {
    let shadow = |attributes: &str| {
        format!(r#"<a:outerShdw dist="127000" {attributes}>{BLACK}</a:outerShdw>"#)
    };
    let preset = |name: &str| {
        format!(r#"<a:prstShdw prst="{name}" dist="127000" dir="0">{BLACK}</a:prstShdw>"#)
    };
    let plain = shadow(r#"dir="0""#);
    vec![
        ("outer shadow", text_with(&plain), 1),
        (
            "perspective shadow",
            text_with(&shadow(r#"dir="0" sy="23000" kx="-1200000" algn="bl""#)),
            1,
        ),
        ("perspective preset shadow", text_with(&preset("shdw3")), 1),
        ("preset shadow", text_with(&preset("shdw14")), 0),
        ("reflection", text_with(REFLECTION), 1),
        (
            "shadow and reflection",
            text_with(&format!("{plain}{REFLECTION}")),
            2,
        ),
        ("glow", text_with(GLOW), 0),
        ("soft edge", text_with(r#"<a:softEdge rad="63500"/>"#), 0),
        (
            "inner shadow",
            text_with(&format!(
                r#"<a:innerShdw blurRad="63500" dist="50800" dir="0">{BLACK}</a:innerShdw>"#
            )),
            0,
        ),
        (
            "a group's shadow",
            grouped(&text_box(2, &["Alpha bravo", "Charlie"]), &plain),
            1,
        ),
        (
            "a group's glow and the shape's own",
            grouped(&text_with(GLOW), GLOW),
            1,
        ),
        (
            "a group's shadow and the shape's own",
            grouped(&text_with(&plain), &plain),
            3,
        ),
    ]
}

#[test]
fn a_part_of_a_text_comes_with_its_copies_in_a_shadow_and_a_reflection() {
    let by = |kind: &str| {
        fade_by(
            10,
            2,
            1000,
            &format!(r#"<p:iterate type="{kind}"><p:tmAbs val="100"/></p:iterate>"#),
        )
    };
    for (name, tree, copies) in dressed() {
        for (unit, effect) in [
            ("paragraph", fade_paragraph(10, 2, 0)),
            ("word", by("wd")),
            ("letter", by("lt")),
        ] {
            let d = slide(&tree, &[vec![effect]]);
            let tl = SlideTimeline::read(&d, 0).expect("reads");
            let frame = rest(&d, 0, &tl);
            let shape = &tl.targets()["2"].key;
            let own = match unit {
                "paragraph" => paragraph_key(shape, 0),
                "word" => word_key(shape, 0, 0, 0),
                _ => letter_key(shape, 0, 0),
            };
            // Its own group and as many copies of it as the effects make, and none past them.
            let shown = |step| {
                let played = play(&frame, &tl, &At::step(step, 1000)).expect("plays");
                assert!(
                    played.approximated.is_empty(),
                    "{name}, {unit}: {:?}",
                    played.approximated
                );
                let list = played.frame.list;
                let held = (1..=copies + 1).filter(|n| holds(&list, &copy_key(&own, *n)));
                (holds(&list, &own), held.count())
            };
            assert_eq!(shown(0), (false, 0), "{name}, {unit}, before");
            assert_eq!(shown(1), (true, copies), "{name}, {unit}, after");
        }
    }
}

/// The change laid on the group of `list` keyed `key`, in the space the group stands in.
fn change(list: &DisplayList, key: &str) -> Affine {
    let mut found = None;
    for item in &list.items {
        item.visit(&mut |i| {
            if let Item::Group(outer) = i
                && let [Item::Group(inner)] = outer.items.as_slice()
                && inner.key.as_ref().is_some_and(|k| k.as_str() == key)
            {
                found = Some(outer.transform);
            }
            Ok(())
        })
        .expect("visits");
    }
    found.expect("the group is held")
}

#[test]
fn a_paragraph_moves_in_its_reflection_as_it_moves_in_the_shape() {
    let target = paragraphs(2, 0, 0);
    let down = effect(
        10,
        42,
        "path",
        "clickEffect",
        &format!(
            r#"<p:animMotion origin="layout" path="M 0 0 L 0 0.25 E" pathEditMode="relative"><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"/>{target}<p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"#
        ),
    );
    let d = slide(&text_with(REFLECTION), &[vec![down]]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let frame = rest(&d, 0, &tl);
    let own = paragraph_key(&tl.targets()["2"].key, 0);
    let played = play(&frame, &tl, &At::step(1, 1000)).expect("plays");
    let list = played.frame.list;
    let moved = change(&list, &own);
    assert!(
        (moved.apply(Point::new(0.0, 0.0)).y - 0.25 * list.bounds().height).abs() < 0.01,
        "{moved:?}"
    );
    // The reflection turns the shape over, so the same change in it is a move up on the slide.
    assert_eq!(change(&list, &copy_key(&own, 1)), moved);
}

/// The pixels of the only slide of `d` drawn whole, its text in no groups for playback.
fn whole(d: &Deck) -> Vec<u8> {
    let frame = paragraph_tests::rest(d, 0, false);
    let r = typecore_raster::render(&frame.list, &frame.faces, 1.0).expect("rasters");
    r.premultiplied().to_vec()
}

#[test]
fn a_list_by_paragraph_draws_the_words_that_have_come_and_their_shadows_alone() {
    let shadow = format!(r#"<a:outerShdw dist="127000" dir="0">{BLACK}</a:outerShdw>"#);
    let list = |lines: &[&str], effects: &str| {
        text_box(2, lines).replace(
            "</p:spPr>",
            &format!("<a:effectLst>{effects}</a:effectLst></p:spPr>"),
        )
    };
    for effects in [shadow.as_str(), REFLECTION] {
        let clicks = [
            vec![fade_paragraph(10, 2, 0)],
            vec![fade_paragraph(20, 2, 1)],
        ];
        let d = slide(&list(&["Alpha", "Bravo"], effects), &clicks);
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        let frame = rest(&d, 0, &tl);
        let pixels = |step| raster(&play(&frame, &tl, &At::step(step, 1000)).expect("plays")).0;
        assert!(
            pixels(0) == whole(&slide("", &[])),
            "no word and no shadow before the first click"
        );
        assert!(pixels(2) == whole(&d), "the slide at rest after the last");
        // A reflection fades over the whole text's height, the lines still to come included.
        if effects == shadow {
            let first = whole(&slide(&list(&["Alpha", ""], effects), &[]));
            assert!(pixels(1) == first, "the first line and its shadow alone");
        }
    }
}

#[test]
fn a_shadowed_shape_stands_while_a_paragraph_of_another_comes() {
    let shadow = format!(r#"<a:outerShdw dist="127000" dir="0">{BLACK}</a:outerShdw>"#);
    let other = text_with(&shadow).replace(r#"id="2""#, r#"id="3""#);
    let tree = format!("{}{other}", text_box(2, &["Alpha", "Bravo"]));
    let d = slide(&tree, &[vec![fade_paragraph(10, 2, 0)]]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let frame = rest(&d, 0, &tl);
    let shape = &tl.targets()["2"].key;
    let list = play(&frame, &tl, &At::step(0, 0))
        .expect("plays")
        .frame
        .list;
    assert!(!holds(&list, &paragraph_key(shape, 0)));
    let other = paragraph_key("slides/slide1/1", 0);
    assert!(holds(&list, &other) && holds(&list, &copy_key(&other, 1)));
}

#[test]
fn a_chart_whose_series_have_shadows_is_built_by_series() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/vrt/cases/playback-graphics/deck.pptx"
    );
    let bytes = std::fs::read(path).expect("the deck reads");
    let mut d = typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).expect("a package"))
        .expect("a deck")
        .deck;
    let series = |i: usize| {
        format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill><a:effectLst><a:outerShdw blurRad="50800" dist="38100" dir="2700000">{BLACK}</a:outerShdw></a:effectLst></c:spPr><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>1</c:v></c:pt><c:pt idx="1"><c:v>2</c:v></c:pt></c:numLit></c:val></c:ser>"#
        )
    };
    let xml = format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{}{}<c:axId val="1"/><c:axId val="2"/></c:barChart></c:plotArea></c:chart></c:chartSpace>"#,
        series(0),
        series(1)
    );
    let mut chart = (*d.charts[0]).clone();
    chart.chart = read_part(xml.as_bytes()).expect("a chart part");
    d.charts[0] = chart.into();
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.draws_graphic_parts());
    let frame = rest(&d, 0, &tl);
    let shown = |step: usize| {
        let at = At::step(step, tl.step_end(step).unwrap_or(0));
        let list = play(&frame, &tl, &at).expect("plays").frame.list;
        [0, 1].map(|s| {
            let bar = format!("slide1/0#s{s}c0");
            (holds(&list, &bar), holds(&list, &format!("{bar}h")))
        })
    };
    assert_eq!(
        shown(1),
        [(false, false), (false, false)],
        "the background alone"
    );
    assert_eq!(shown(2), [(true, true), (false, false)]);
    assert_eq!(shown(3), [(true, true), (true, true)]);
}
