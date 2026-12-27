//! Effects played on a part of an element that casts a shadow, a reflection or a glow, or that is
//! drawn more than once.

use std::ops::Range;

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

/// The end of a shape's effects, and the scene and the depth that make it a solid.
const SOLID: &str = r#"</a:effectLst><a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="127000"/>"#;

/// Each way a shape's effects draw it, by name, and how many times its words are drawn again.
fn dressed() -> Vec<(&'static str, String, usize)> {
    let shadow = |attributes: &str| {
        format!(r#"<a:outerShdw dist="127000" {attributes}>{BLACK}</a:outerShdw>"#)
    };
    let preset = |name: &str| {
        format!(r#"<a:prstShdw prst="{name}" dist="127000" dir="0">{BLACK}</a:prstShdw>"#)
    };
    let plain = shadow(r#"dir="0""#);
    vec![
        ("outer shadow", text_with(&plain), 0),
        (
            "perspective shadow",
            text_with(&shadow(r#"dir="0" sy="23000" kx="-1200000" algn="bl""#)),
            0,
        ),
        ("perspective preset shadow", text_with(&preset("shdw3")), 0),
        ("preset shadow", text_with(&preset("shdw14")), 0),
        ("reflection", text_with(REFLECTION), 0),
        (
            "shadow and reflection",
            text_with(&format!("{plain}{REFLECTION}")),
            0,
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
            0,
        ),
        (
            "a group's glow and the shape's own",
            grouped(&text_with(GLOW), GLOW),
            0,
        ),
        (
            "a group's shadow and the shape's own",
            grouped(&text_with(&plain), &plain),
            0,
        ),
        (
            "a group's shadow and a solid's own",
            grouped(&text_with(&plain).replace("</a:effectLst>", SOLID), &plain),
            1,
        ),
    ]
}

#[test]
fn a_part_of_a_text_plays_once_and_once_more_where_the_shape_is_drawn_twice() {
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
            // Its own group, and a copy only where a solid is drawn once for its group's effects and
            // once for its own.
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

/// The slide of `d` drawn whole, its text in no groups for playback.
fn whole(d: &Deck) -> (Vec<u8>, u32, u32) {
    let frame = paragraph_tests::rest(d, 0, false);
    let r = typecore_raster::render(&frame.list, &frame.faces, 1.0).expect("rasters");
    (r.premultiplied().to_vec(), r.width(), r.height())
}

/// The pixels of `(rows, columns)` of a picture.
fn cut((pixels, width, _): &(Vec<u8>, u32, u32), rows: Range<u32>, columns: Range<u32>) -> Vec<u8> {
    let at = |y: u32, x: u32| ((y * width + x) * 4) as usize;
    let row = |y| &pixels[at(y, columns.start)..at(y, columns.end)];
    rows.flat_map(row).copied().collect()
}

/// A text box low enough that its reflection lies on the slide, two paragraphs in it, with `effects`.
/// The words stand left of `LEFT` and above `MIRROR`.
fn low(effects: &str) -> String {
    let height = |points: i32| format!(r#"cy="{}""#, points * 12_700);
    text_with(effects).replace(&height(420), &height(180))
}

const LEFT: u32 = 700;
const MIRROR: u32 = 320;

/// A shadow clear to the right of the words, sharp.
fn aside() -> String {
    format!(r#"<a:outerShdw blurRad="0" dist="6350000" dir="0">{BLACK}</a:outerShdw>"#)
}

#[test]
fn a_shadow_and_a_reflection_stand_whole_while_the_paragraphs_come() {
    let clicks = [
        vec![fade_paragraph(10, 2, 0)],
        vec![fade_paragraph(20, 2, 1)],
    ];
    let blank = whole(&slide("", &[]));
    for (name, effects) in [("shadow", aside()), ("reflection", REFLECTION.to_owned())] {
        let d = slide(&low(&effects), &clicks);
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        let frame = rest(&d, 0, &tl);
        let at = |step, ms| raster(&play(&frame, &tl, &At::step(step, ms)).expect("plays"));
        let all = whole(&d);
        let (width, height) = (all.1, all.2);
        // Where the words stand, and where their shadow or their reflection does.
        let (words, cast) = match name {
            "shadow" => ((0..height, 0..LEFT), (0..height, LEFT..width)),
            _ => ((0..MIRROR, 0..width), (MIRROR..height, 0..width)),
        };
        let of = |picture: &_, (rows, columns): &(Range<u32>, Range<u32>)| {
            cut(picture, rows.clone(), columns.clone())
        };
        assert!(of(&all, &cast) != of(&blank, &cast), "{name} is drawn");
        for (step, ms) in [(0, 0), (1, 400), (1, 1000), (2, 700)] {
            let here = at(step, ms);
            assert!(of(&here, &cast) == of(&all, &cast), "{name}, {step} {ms}");
        }
        assert!(of(&at(0, 0), &words) == of(&blank, &words), "{name}");
        assert!(at(2, 1000) == all, "{name}, the slide at rest");
    }
}

#[test]
fn a_paragraph_moves_away_from_its_reflection() {
    let target = paragraphs(2, 0, 0);
    let up = effect(
        10,
        42,
        "path",
        "clickEffect",
        &format!(
            r#"<p:animMotion origin="layout" path="M 0 0 L 0.2 0 E" pathEditMode="relative"><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"/>{target}<p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"#
        ),
    );
    let d = slide(&low(REFLECTION), &[vec![up]]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let frame = rest(&d, 0, &tl);
    let moved = raster(&play(&frame, &tl, &At::step(1, 1000)).expect("plays"));
    let all = whole(&d);
    let below = |picture| cut(picture, MIRROR..all.2, 0..all.1);
    let above = |picture| cut(picture, 0..MIRROR, 0..all.1);
    assert!(above(&moved) != above(&all), "the words move");
    assert!(below(&moved) == below(&all), "their reflection stays");
}

/// The most a channel of two pictures differs.
fn furthest(a: &(Vec<u8>, u32, u32), b: &(Vec<u8>, u32, u32)) -> u8 {
    let far = a.0.iter().zip(&b.0).map(|(a, b)| a.abs_diff(*b));
    far.max().unwrap_or_default()
}

#[test]
fn a_shape_drawn_in_parts_is_the_shape_drawn_whole() {
    let come = || vec![fade_paragraph(10, 2, 0)];
    for (name, tree, _) in dressed() {
        let d = slide(&tree, &[come()]);
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        let frame = rest(&d, 0, &tl);
        let last = raster(&play(&frame, &tl, &At::step(1, 1000)).expect("plays"));
        let far = furthest(&last, &whole(&d));
        assert!(far <= 1, "{name}: {far} levels");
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
    assert!(holds(&list, &paragraph_key("slides/slide1/1", 0)));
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
