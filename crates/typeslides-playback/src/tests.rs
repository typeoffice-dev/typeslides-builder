//! The crate's tests over decks: slides written over `latin-bullets.pptx`'s masters with the
//! time nodes the library's `Animate` and PowerPoint write.

use std::f64::consts::PI;
use std::sync::Arc;

use typecore_draw::{DisplayList, Item, NodeKey};
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::schema::p;
use typeslides_render::{RenderOptions, render_slide, slide_fragment};

use crate::filter::{FilterSpec, WHEEL_SPOKES, fan_spokes};
use crate::stage_tests::Running;
use crate::state::ActiveFilter;
use crate::transition::Transition;
use crate::{
    At, Frame, Heard, Input, NextChange, PlaybackError, Position, Route, ShowPlan, SlidePicture,
    SlideTimeline, Timelines, TriggerAt, play, transition, transition_into,
};

pub(crate) const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

/// A box `spid` at `(x, y, w, h)` in points, filled `rgb`.
pub(crate) fn rect(spid: u32, (x, y, w, h): (i64, i64, i64, i64), rgb: &str) -> String {
    let e = 12_700;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="box {spid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#,
        x * e,
        y * e,
        w * e,
        h * e
    )
}

pub(crate) fn slide_xml(tree: &str, rgb: &str, transition: &str, timing: &str) -> String {
    format!(
        r#"<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}{timing}</p:sld>"#
    )
}

fn target(spid: u32) -> String {
    format!(r#"<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>"#)
}

fn show(id: u32, spid: u32) -> String {
    show_to(id, &target(spid))
}

/// A `p:set` showing what `target` (a whole `p:tgtEl`) names.
pub(crate) fn show_to(id: u32, target: &str) -> String {
    format!(
        r#"<p:set><p:cBhvr><p:cTn id="{id}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{target}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>"#
    )
}

pub(crate) fn effect(
    id: u32,
    preset: u32,
    class: &str,
    node_type: &str,
    behaviours: &str,
) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="{preset}" presetClass="{class}" presetSubtype="0" fill="hold" nodeType="{node_type}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par>"#
    )
}

fn appear(id: u32, spid: u32) -> String {
    effect(id, 1, "entr", "clickEffect", &show(id + 1, spid))
}

pub(crate) fn fade(id: u32, spid: u32, dur: u32) -> String {
    effect(
        id,
        10,
        "entr",
        "clickEffect",
        &format!(
            r#"{}<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{}" dur="{dur}"/>{}</p:cBhvr></p:animEffect>"#,
            show(id + 1, spid),
            id + 2,
            target(spid)
        ),
    )
}

fn fly_in_left(id: u32, spid: u32, node_type: &str) -> String {
    let axis = |id: u32, attr: &str, a: &str, b: &str| {
        format!(
            r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="{id}" dur="1000" fill="hold"/>{}<p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="{a}"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="{b}"/></p:val></p:tav></p:tavLst></p:anim>"#,
            target(spid)
        )
    };
    effect(
        id,
        2,
        "entr",
        node_type,
        &format!(
            "{}{}{}",
            show(id + 1, spid),
            axis(id + 2, "ppt_x", "0-#ppt_w/2", "#ppt_x"),
            axis(id + 3, "ppt_y", "#ppt_y", "#ppt_y")
        ),
    )
}

fn fade_out(id: u32, spid: u32) -> String {
    effect(
        id,
        10,
        "exit",
        "clickEffect",
        &format!(
            r#"<p:animEffect transition="out" filter="fade"><p:cBhvr><p:cTn id="{}" dur="1000"/>{}</p:cBhvr></p:animEffect><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="999"/></p:stCondLst></p:cTn>{}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="hidden"/></p:to></p:set>"#,
            id + 1,
            target(spid),
            id + 2,
            target(spid)
        ),
    )
}

fn spin(id: u32, spid: u32) -> String {
    effect(
        id,
        8,
        "emph",
        "clickEffect",
        &format!(
            r#"<p:animRot by="21600000"><p:cBhvr><p:cTn id="{}" dur="1000" fill="hold"/>{}<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#,
            id + 1,
            target(spid)
        ),
    )
}

/// A main sequence whose clicks are `clicks`, each its start groups' effects; `first` is the
/// first click's start condition list.
fn timing_with(clicks: &[Vec<String>], first: &str) -> String {
    let mut id = 100;
    let mut body = String::new();
    for (i, click) in clicks.iter().enumerate() {
        let groups: String = click
            .iter()
            .enumerate()
            .map(|(g, e)| {
                id += 1;
                format!(
                    r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="{}"/></p:stCondLst><p:childTnLst>{e}</p:childTnLst></p:cTn></p:par>"#,
                    g * 1000
                )
            })
            .collect();
        id += 1;
        let conds = if i == 0 {
            first.to_owned()
        } else {
            r#"<p:cond delay="indefinite"/>"#.to_owned()
        };
        body.push_str(&format!(
            r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst>{conds}</p:stCondLst><p:childTnLst>{groups}</p:childTnLst></p:cTn></p:par>"#
        ));
    }
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{body}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
    )
}

pub(crate) fn timing(clicks: &[Vec<String>]) -> String {
    timing_with(clicks, r#"<p:cond delay="indefinite"/>"#)
}

fn base() -> Deck {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/corpus/decks/generated/latin-bullets.pptx"
    );
    let bytes = std::fs::read(path).expect("the base deck reads");
    typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).expect("a package"))
        .expect("a deck")
        .deck
}

/// A deck of `slides` (whole `p:sld` parts) over the base deck's masters.
pub(crate) fn deck(slides: &[String]) -> Deck {
    let mut deck = base();
    let template = deck.slides[0].clone();
    deck.slides = slides
        .iter()
        .enumerate()
        .map(|(i, xml)| {
            let mut s = Slide::clone(&template);
            s.key = format!("slides/slide{}", i + 1);
            s.slide =
                typecore_ooxml::read_fragment::<p::Slide>(xml.as_bytes()).expect("the slide reads");
            s.notes = None;
            s.comments = Vec::new();
            Slide::shared(s)
        })
        .collect();
    deck
}

const LEFT: (i64, i64, i64, i64) = (120, 170, 200, 200);
const RIGHT: (i64, i64, i64, i64) = (640, 170, 200, 200);

pub(crate) fn two_boxes(transition: &str, timing: &str) -> String {
    slide_xml(
        &format!("{}{}", rect(2, LEFT, "FFFFFF"), rect(3, RIGHT, "202020")),
        "308080",
        transition,
        timing,
    )
}

pub(crate) fn rest(deck: &Deck, index: usize) -> Frame {
    Frame::at_rest(render_slide(deck, index, &RenderOptions::default()).expect("renders"))
}

/// Whether `list` holds a group keyed `key`, at any depth.
pub(crate) fn holds(list: &DisplayList, key: &str) -> bool {
    let key = NodeKey::new(key).expect("a key");
    let mut found = false;
    for item in &list.items {
        item.visit(&mut |i| {
            if let Item::Group(g) = i
                && g.key.as_ref() == Some(&key)
            {
                found = true;
            }
            Ok(())
        })
        .expect("visits");
    }
    found
}

#[test]
fn the_library_presets_play_by_click_steps() {
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![appear(10, 2)], vec![fade(20, 3, 1000)]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(tl.steps(), 3, "step 0 and two clicks");
    assert_eq!(tl.step_end(1), Some(1));
    assert_eq!(tl.step_end(2), Some(1000));
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let s0 = tl.state(&At::step(0, 0));
    assert!(
        !s0.shapes["2"].visible && !s0.shapes["3"].visible,
        "entrances start hidden"
    );
    let s1 = tl.state(&At::step(1, 0));
    assert!(s1.shapes["2"].visible && !s1.shapes["3"].visible);
    let s2 = tl.state(&At::step(2, 500));
    assert!(s2.shapes["3"].visible);
    assert_eq!(s2.shapes["3"].filters, vec![fading(0.5, false)]);
    let s3 = tl.state(&At::step(2, 1000));
    assert!(
        s3.shapes["3"].filters.is_empty(),
        "the fade's value goes when it ends"
    );
    assert_eq!(tl.next_change(&At::step(2, 500)), NextChange::Moving);
    assert_eq!(tl.next_change(&At::step(2, 1000)), NextChange::Settled);
}

#[test]
fn a_fly_in_moves_from_beyond_the_edge() {
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![fly_in_left(10, 2, "clickEffect")]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let rest = tl.targets()["2"].rest;
    let start = &tl.state(&At::step(1, 0)).shapes["2"];
    assert!(
        (start.cx + rest.w / 2.0).abs() < 1e-9,
        "the centre starts half a width left of the slide"
    );
    let half = &tl.state(&At::step(1, 500)).shapes["2"];
    assert!((half.cx - (rest.cx - rest.w / 2.0) / 2.0).abs() < 1e-9);
    assert!((half.cy - rest.cy).abs() < 1e-9);
    let end = &tl.state(&At::step(1, 1000)).shapes["2"];
    assert!(end.is_rest(&rest));
}

#[test]
fn an_effect_starting_with_the_slide_is_step_zero() {
    // PowerPoint writes `delay="indefinite"` beside `evt="onBegin"` on the main sequence for
    // an effect after the previous one with nothing before it (corpus autoshape-case013).
    let first =
        r#"<p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond>"#;
    let d = deck(&[two_boxes(
        "",
        &timing_with(
            &[vec![fly_in_left(10, 2, "afterEffect")], vec![appear(20, 3)]],
            first,
        ),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(tl.steps(), 2);
    assert_eq!(tl.step_end(0), Some(1000));
    assert!(tl.state(&At::step(0, 0)).shapes["2"].visible);
    assert!(!tl.state(&At::step(0, 1000)).shapes["3"].visible);
}

#[test]
fn an_exit_hides_its_shape_once_it_ends() {
    let d = deck(&[two_boxes("", &timing(&[vec![fade_out(10, 2)]]))]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(
        tl.state(&At::step(0, 0))
            .shapes
            .get("2")
            .is_none_or(|s| s.visible)
    );
    let half = &tl.state(&At::step(1, 500)).shapes["2"];
    assert!(half.visible);
    assert_eq!(half.filters, vec![fading(0.5, true)]);
    assert!(!tl.state(&At::step(1, 1000)).shapes["2"].visible);
}

#[test]
fn an_earlier_step_is_drawn_at_its_end_whatever_the_route() {
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![spin(10, 3)], vec![fade(20, 2, 500)]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let spun = &tl.state(&At::step(1, 250)).shapes["3"];
    assert!((spun.rot - 90.0).abs() < 1e-9);
    let after = &tl.state(&At::step(2, 0)).shapes["3"];
    assert!(
        (after.rot - 360.0).abs() < 1e-9,
        "step 1 is evaluated at its end"
    );
    assert_eq!(tl.state(&At::step(2, 0)), tl.state(&At::step(2, 0)));
}

#[test]
fn a_position_draws_through_every_backend() {
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![appear(10, 2)], vec![fly_in_left(20, 3, "clickEffect")]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let frame = rest(&d, 0);
    let key = |spid: &str| tl.targets()[spid].key.clone();
    let start = play(&frame, &tl, &At::step(0, 0)).expect("plays");
    start.frame.list.validate().expect("a valid list");
    assert!(
        !holds(&start.frame.list, &key("2")),
        "a hidden shape is left out"
    );
    let moving = play(&frame, &tl, &At::step(2, 500)).expect("plays");
    moving.frame.list.validate().expect("a valid list");
    assert!(holds(&moving.frame.list, &key("2")) && holds(&moving.frame.list, &key("3")));
    let boxes = typeslides_render::boxes::element_boxes(&moving.frame.list, &moving.frame.faces)
        .expect("boxes");
    let moved = boxes
        .iter()
        .find(|b| b.key.as_str() == key("3"))
        .and_then(|b| b.rect)
        .expect("the flying box covers something");
    let rest3 = tl.targets()["3"].rest;
    let want = (rest3.cx - rest3.w / 2.0) / 2.0;
    assert!(
        (moved.x + moved.width / 2.0 - want).abs() < 0.5,
        "{moved:?}"
    );
    for played in [&start, &moving] {
        let f = &played.frame;
        typecore_raster::render(&f.list, &f.faces, 1.0).expect("rasters");
        typecore_svg::write_svg(&f.list, &f.faces, &slide_fragment).expect("writes SVG");
        typecore_pdf::export(
            &[typecore_pdf::PdfPage::new(&f.list, &f.faces)],
            &Default::default(),
        )
        .expect("writes PDF");
    }
}

#[test]
fn a_shape_in_a_group_moves_inside_it() {
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="5" name="group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="2540000" cy="2540000"/><a:chOff x="0" y="0"/><a:chExt cx="5080000" cy="5080000"/></a:xfrm></p:grpSpPr>{}</p:grpSp>"#,
        rect(6, (0, 0, 200, 200), "FFFFFF")
    );
    let d = deck(&[slide_xml(
        &group,
        "308080",
        "",
        &timing(&[vec![fly_in_left(10, 6, "clickEffect")]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let target = tl.targets()["6"].clone();
    assert!(target.key.ends_with("/0.0"), "{}", target.key);
    // The group halves its children: the box rests 100 pt square at (100, 100) pt.
    assert!((target.rest.w - 100.0 * 96.0 / 72.0).abs() < 1e-6);
    let frame = rest(&d, 0);
    let half = play(&frame, &tl, &At::step(1, 500)).expect("plays");
    half.frame.list.validate().expect("a valid list");
    let boxes = typeslides_render::boxes::element_boxes(&half.frame.list, &half.frame.faces)
        .expect("boxes");
    let drawn = boxes
        .iter()
        .find(|b| b.key.as_str() == target.key)
        .and_then(|b| b.rect)
        .expect("drawn");
    let want = (target.rest.cx - target.rest.w / 2.0) / 2.0;
    assert!(
        (drawn.x + drawn.width / 2.0 - want).abs() < 0.5,
        "{drawn:?} want centre {want}"
    );
}

#[test]
fn the_same_position_draws_the_same_pixels() {
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![spin(10, 3)], vec![fade(20, 2, 1000)]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let frame = rest(&d, 0);
    let pixels = |at: &At| {
        let p = play(&frame, &tl, at).expect("plays");
        typecore_raster::render(&p.frame.list, &p.frame.faces, 1.0)
            .expect("rasters")
            .premultiplied()
            .to_vec()
    };
    for at in [At::step(1, 333), At::step(2, 777)] {
        assert_eq!(pixels(&at), pixels(&at));
    }
    assert_ne!(pixels(&At::step(1, 100)), pixels(&At::step(1, 200)));
}

#[test]
fn a_transition_composes_both_slides_into_one_valid_list() {
    let a = two_boxes("", "");
    let b = slide_xml(
        &rect(2, RIGHT, "FF0000"),
        "C03030",
        r#"<p:transition spd="slow" p14:dur="1000"><p:push dir="u"/></p:transition>"#,
        "",
    );
    let d = deck(&[a, b]);
    let (fa, fb) = (rest(&d, 0), rest(&d, 1));
    let t = Transition::of(d.slides[1].slide.transition.as_deref(), &d.slides[1].key)
        .expect("a transition");
    assert_eq!(t.duration, 1000);
    for ms in [0, 250, 500, 1000] {
        let played = transition(&fa, &fb, &t, ms).expect("composes");
        played
            .frame
            .list
            .validate()
            .expect("one key a group, ids of its own tables");
        typecore_raster::render(&played.frame.list, &played.frame.faces, 1.0).expect("rasters");
    }
    let pixel = |ms: u32, x: u32, y: u32| {
        let p = transition(&fa, &fb, &t, ms).expect("composes");
        let r = typecore_raster::render(&p.frame.list, &p.frame.faces, 1.0).expect("rasters");
        let i = ((y * r.width() + x) * 4) as usize;
        r.premultiplied()[i..i + 3].to_vec()
    };
    assert_eq!(pixel(0, 4, 4), vec![0x30, 0x80, 0x80], "A at the start");
    assert_eq!(pixel(1000, 4, 4), vec![0xC0, 0x30, 0x30], "B at the end");
    // Half way up the push, the top half shows A's lower half and the bottom B's upper half.
    assert_eq!(pixel(500, 4, 700), vec![0xC0, 0x30, 0x30]);
    assert_eq!(pixel(500, 4, 4), vec![0x30, 0x80, 0x80]);
}

#[test]
fn a_slide_change_starts_from_the_outgoing_slides_last_step() {
    // Slide 1 hides its white box on its only click; slide 2 fades in.
    let a = two_boxes("", &timing(&[vec![fade_out(10, 2)]]));
    let b = two_boxes(r#"<p:transition spd="med"><p:fade/></p:transition>"#, "");
    let d = deck(&[a, b, two_boxes("", "")]);
    let rests: Vec<Frame> = (0..3).map(|i| rest(&d, i)).collect();
    let timelines: Vec<SlideTimeline> = (0..3)
        .map(|i| SlideTimeline::read(&d, i).expect("reads"))
        .collect();
    let picture = |i: usize| SlidePicture {
        rest: &rests[i],
        timeline: &timelines[i],
    };
    // The white box's centre, in px, at the start of the change.
    let centre = |ms: u32| {
        let played = transition_into(&d, 1, picture(0), picture(1), ms).expect("composes");
        let r =
            typecore_raster::render(&played.frame.list, &played.frame.faces, 1.0).expect("rasters");
        let i = ((360 * r.width() + 293) * 4) as usize;
        r.premultiplied()[i..i + 3].to_vec()
    };
    assert_eq!(
        centre(0),
        vec![0x30, 0x80, 0x80],
        "the outgoing slide's box is gone at the start of the change"
    );
    assert_eq!(
        centre(750),
        vec![0xFF, 0xFF, 0xFF],
        "the incoming slide's box at its end"
    );
    assert_eq!(
        transition_into(&d, 2, picture(1), picture(2), 0).err(),
        Some(PlaybackError::NoTransition(2))
    );
    assert_eq!(
        transition_into(&d, 5, picture(1), picture(2), 0).err(),
        Some(PlaybackError::NoSlide(5))
    );
}

#[test]
fn a_cut_takes_no_time_and_the_outgoing_slide_keeps_its_keys() {
    let cut = |body: &str| {
        let xml = two_boxes(
            &format!(r#"<p:transition spd="slow" p14:dur="1000">{body}</p:transition>"#),
            "",
        );
        let slide = typecore_ooxml::read_fragment::<p::Slide>(xml.as_bytes()).expect("reads");
        Transition::of(slide.transition.as_deref(), "").expect("a transition")
    };
    assert_eq!(cut(r#"<p:cut thruBlk="0"/>"#).duration, 0);
    assert_eq!(cut(r#"<p:cut thruBlk="1"/>"#).duration, 1000);
    let d = deck(&[two_boxes("", ""), two_boxes("", "")]);
    let (fa, fb) = (rest(&d, 0), rest(&d, 1));
    let fade = cut("<p:fade/>");
    let played = transition(&fa, &fb, &fade, 500).expect("composes");
    let a_key = format!("{}{}", crate::transition::FROM, "slides/slide1/0");
    assert!(
        holds(&played.frame.list, &a_key),
        "A's element keeps its key, prefixed"
    );
    assert!(holds(&played.frame.list, "slides/slide2/0"));
}

#[test]
fn held_timelines_are_bounded_and_an_edit_rereads_only_its_slide() {
    let slides: Vec<String> = (0..10)
        .map(|i| two_boxes("", &timing(&[vec![fade(10, 2, 100 * (i + 1))]])))
        .collect();
    let mut d = deck(&slides);
    let mut held = Timelines::new();
    for k in 0..40 {
        let shown = k % 10;
        held.get(&d, shown).expect("reads");
        held.get(&d, (shown + 1) % 10).expect("reads");
        assert!(held.held() <= crate::HELD);
    }
    let kept = held.get(&d, 9).expect("reads");
    let other = held.get(&d, 0).expect("reads");
    // An edit to slide 9: its timing changes; the session drops its timeline.
    let edited = two_boxes("", &timing(&[vec![fade(10, 2, 4321)]]));
    Arc::make_mut(&mut d.slides[9]).slide =
        typecore_ooxml::read_fragment::<p::Slide>(edited.as_bytes()).expect("reads");
    held.invalidate(&d.slides[9].key);
    let incremental = held.get(&d, 9).expect("reads");
    let full = SlideTimeline::read(&d, 9).expect("reads");
    assert_eq!(
        *incremental, full,
        "the incremental timeline equals the full read"
    );
    assert_ne!(*incremental, *kept);
    assert_eq!(incremental.step_end(1), Some(4321));
    assert!(
        Arc::ptr_eq(&other, &held.get(&d, 0).expect("reads")),
        "the other slide is reused"
    );
}

#[test]
fn the_show_plan_moves_by_clicks_time_and_back() {
    let with = |adv: &str, timing: &str| {
        two_boxes(
            &format!(
                r#"<p:transition spd="slow" advClick="1"{adv} p14:dur="500"><p:fade/></p:transition>"#
            ),
            timing,
        )
    };
    let mut hidden = with("", "");
    hidden = hidden.replacen("<p:sld ", r#"<p:sld show="0" "#, 1);
    let d = deck(&[
        with(r#" advTm="2000""#, &timing(&[vec![fade(10, 2, 1000)]])),
        hidden,
        with("", ""),
    ]);
    let plan = ShowPlan::new(&d);
    assert_eq!(plan.order(), &[0, 2], "the hidden slide is skipped");
    // The show starts with the first slide's transition, from black.
    assert_eq!(
        plan.start(),
        Position::Transition {
            slide: 0,
            from: None,
            t: 0
        }
    );
    let start = plan.next(&plan.start(), Input::Elapsed(500));
    assert_eq!(
        start,
        Position::Step {
            slide: 0,
            step: 0,
            t: 0,
            shown: 0
        },
        "the transition over, the first step"
    );
    let clicked = plan.next(&start, Input::Click);
    assert_eq!(
        clicked,
        Position::Step {
            slide: 0,
            step: 1,
            t: 0,
            shown: 0
        }
    );
    // The step settles at 1000 ms and the slide's time (2000 ms) is up later: then the
    // transition into slide 3 starts.
    let early = plan.next(&clicked, Input::Elapsed(1500));
    assert!(matches!(
        early,
        Position::Step {
            slide: 0,
            step: 1,
            ..
        }
    ));
    let late = plan.next(&early, Input::Elapsed(600));
    assert_eq!(
        late,
        Position::Transition {
            slide: 2,
            from: Some(0),
            t: 0
        }
    );
    let into = plan.next(&late, Input::Elapsed(700));
    assert_eq!(
        into,
        Position::Step {
            slide: 2,
            step: 0,
            t: 200,
            shown: 200
        }
    );
    let back = plan.next(&into, Input::Back);
    assert_eq!(
        back,
        Position::Step {
            slide: 0,
            step: 1,
            t: 1000,
            shown: 0
        }
    );
    let back2 = plan.next(&back, Input::Back);
    assert_eq!(
        back2,
        Position::Step {
            slide: 0,
            step: 0,
            t: 0,
            shown: 0
        }
    );
    assert_eq!(plan.next(&into, Input::Click), Position::End);
    assert_eq!(
        plan.next(&into, Input::Go(1)),
        Position::Transition {
            slide: 1,
            from: Some(2),
            t: 0
        }
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(
        plan.wake(
            &Position::Step {
                slide: 0,
                step: 1,
                t: 1200,
                shown: 1200
            },
            &Route::new(),
            &tl
        ),
        NextChange::At(2000)
    );
}

#[test]
fn a_trigger_sequence_plays_on_a_click_on_its_shape() {
    // A trigger sequence: a click on box 2 fades in box 3, a second click spins it.
    let trigger = format!(
        r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="50" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt spid="2"/></p:tgtEl></p:cond></p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst><p:par><p:cTn id="51" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="52" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par><p:par><p:cTn id="61" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="62" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>"#,
        fade(70, 3, 1000),
        spin(80, 3)
    );
    let xml = two_boxes(
        "",
        &format!(
            r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>{trigger}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
        ),
    );
    let mut show = Running::on(&deck(&[xml]));
    assert_eq!(show.timeline.trigger_shapes(), vec!["2"]);
    let box_3 = |show: &Running| show.timeline.state(&show.place()).shapes["3"].clone();
    assert!(!box_3(&show).visible, "a trigger's entrance starts hidden");
    assert_eq!(show.press(3), Heard::No, "box 3 starts no sequence");
    assert_eq!(show.press(2), Heard::Taken, "box 2 starts one");
    assert_eq!(
        show.place().triggers,
        vec![TriggerAt {
            sequence: 0,
            click: 0,
            t: 0
        }]
    );
    show.wait(500);
    assert_eq!(box_3(&show).filters, vec![fading(0.5, false)]);
    show.press(2);
    show.wait(250);
    let s = box_3(&show);
    assert!(
        s.visible && s.filters.is_empty() && (s.rot - 90.0).abs() < 1e-9,
        "{s:?}"
    );
    // A click on the shape while the last click plays ends it at once.
    assert_eq!(show.press(2), Heard::Taken);
    assert!((box_3(&show).rot - 360.0).abs() < 1e-9, "the spin's end");
    assert_eq!(show.wakes(), NextChange::Settled);
}

#[test]
fn an_effects_acceleration_reaches_its_motion_path() {
    // PowerPoint writes a motion path's acceleration on the effect's p:par.
    let path = effect(
        10,
        42,
        "path",
        "clickEffect",
        &format!(
            r#"<p:animMotion origin="layout" path="M 0 0 L 0.25 0 E" pathEditMode="relative"><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"/>{}<p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"#,
            target(2)
        ),
    )
    .replace(r#"presetSubtype="0" fill="hold""#, r#"presetSubtype="0" accel="50000" decel="50000" fill="hold""#);
    let d = deck(&[two_boxes("", &timing(&[vec![path]]))]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let rest = tl.targets()["2"].rest;
    let quarter = &tl.state(&At::step(1, 250)).shapes["2"];
    let width = typeslides_render::slide_size(&d).0;
    // A quarter of the way through PowerPoint's raised-cosine ease of 50 % each way.
    let eased = 0.25 - 0.5 / PI;
    assert!(
        (quarter.cx - rest.cx - eased * 0.25 * width).abs() < 1e-6,
        "{quarter:?}"
    );
}

/// A motion path `path` from `origin` with the extra attributes and children `extra`.
fn motion_path(origin: &str, path: &str, attributes: &str, children: &str) -> String {
    effect(
        10,
        0,
        "path",
        "clickEffect",
        &format!(
            r#"<p:animMotion origin="{origin}" path="{path}"{attributes}><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"/>{}<p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr>{children}</p:animMotion>"#,
            target(2)
        ),
    )
}

#[test]
fn a_path_from_the_slide_places_the_centre_and_its_turn_changes_nothing() {
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![motion_path(
            "parent",
            "M 0.5 0.5 L 0.75 0.5 E",
            "",
            "",
        )]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let (width, height) = typeslides_render::slide_size(&d);
    let half = &tl.state(&At::step(1, 500)).shapes["2"];
    assert!((half.cx - 0.625 * width).abs() < 1e-6, "{half:?}");
    assert!((half.cy - 0.5 * height).abs() < 1e-6, "{half:?}");
    // PowerPoint 16.114 moves the shape the same with a turn about a centre and a fixed
    // edit mode (testing/vrt/cases/playback-motion).
    let plain = deck(&[two_boxes(
        "",
        &timing(&[vec![motion_path("layout", "M 0 0 L 0.25 0 E", "", "")]]),
    )]);
    let turned = deck(&[two_boxes(
        "",
        &timing(&[vec![motion_path(
            "layout",
            "M 0 0 L 0.25 0 E",
            r#" pathEditMode="fixed" rAng="5400000""#,
            r#"<p:rCtr x="12500" y="0"/>"#,
        )]]),
    )]);
    let (a, b) = (
        SlideTimeline::read(&plain, 0).expect("reads"),
        SlideTimeline::read(&turned, 0).expect("reads"),
    );
    assert!(b.unplayed().is_empty(), "{:?}", b.unplayed());
    assert_eq!(
        a.state(&At::step(1, 500)).shapes["2"],
        b.state(&At::step(1, 500)).shapes["2"]
    );
}

#[test]
fn a_wheel_of_huge_spokes_draws_in_bounded_work_and_keeps_its_count() {
    let d = deck(&[two_boxes("", ""), two_boxes("", "")]);
    let (fa, fb) = (rest(&d, 0), rest(&d, 1));
    for spokes in ["4294967295", "99999999999"] {
        let xml = two_boxes(
            &format!(
                r#"<p:transition spd="slow" p14:dur="1000"><p:wheel spokes="{spokes}"/></p:transition>"#
            ),
            "",
        );
        let slide = typecore_ooxml::read_fragment::<p::Slide>(xml.as_bytes()).expect("reads");
        let stated = match slide.transition.as_deref().and_then(|t| t.choice.as_ref()) {
            Some(p::SlideTransitionChoiceChoice::Wheel(w)) => w.spokes,
            _ => None,
        };
        assert_eq!(stated, spokes.parse().ok(), "the model keeps the count");
        let kind = Transition::of(slide.transition.as_deref(), "").expect("a transition");
        let played = transition(&fa, &fb, &kind, 500).expect("composes");
        let list = &played.frame.list;
        list.validate().expect("a valid list");
        // The spokes drawn follow from the slide's size, whatever count the deck states: for
        // each slide a sector a spoke of four outline elements in at most two nested levels,
        // and a few thousand elements at most for the finer sectors of a few spokes.
        let most = fan_spokes(list.bounds(), spokes.parse().unwrap_or(WHEEL_SPOKES)) as usize;
        let mut drawn = 0;
        for item in &list.items {
            item.visit(&mut |i| {
                if let Item::Path(path) = i {
                    drawn += path.path.elements().len();
                }
                Ok(())
            })
            .expect("visits");
        }
        assert!(
            (most..=16 * most + 5000).contains(&drawn),
            "{drawn} elements for {most} spokes"
        );
        typecore_raster::render(list, &played.frame.faces, 0.25).expect("rasters");
    }
}

/// The Microsoft C runtime's `rand` written again here, so the pins below do not lean on the
/// code they check: the state stepped once, its bits 16 to 30.
fn crt_rand(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(214_013).wrapping_add(2_531_011);
    (*state >> 16) & 0x7fff
}

/// The cosine ease PowerPoint 16.114 fades a dissolve cell and a random bars corner on.
fn cosine_ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    (1.0 - libm::cos(PI * x)) / 2.0
}

/// A raster of `played` at its size: the colour of pixel `(x, y)` and the raster's size.
pub(crate) fn raster(played: &crate::Played) -> (Vec<u8>, u32, u32) {
    let r = typecore_raster::render(&played.frame.list, &played.frame.faces, 1.0).expect("rasters");
    (r.premultiplied().to_vec(), r.width(), r.height())
}

/// The share of B in the red channel at `(x, y)`, A black and B white.
pub(crate) fn share_of_b(pixels: &[u8], width: u32, x: f64, y: f64) -> f64 {
    let (x, y) = (x as u32, y as u32);
    f64::from(pixels[((y * width + x) * 4) as usize]) / 255.0
}

/// A black slide followed by a white one the transition `body` brings in over a second.
pub(crate) fn black_then_white(body: &str) -> (Frame, Frame, Transition) {
    black_then_white_across(1.0, body)
}

/// The same on slides `share` as wide.
pub(crate) fn black_then_white_across(share: f64, body: &str) -> (Frame, Frame, Transition) {
    let mut d = deck(&[
        slide_xml("", "000000", "", ""),
        slide_xml(
            "",
            "FFFFFF",
            &format!(r#"<p:transition spd="slow" p14:dur="1000">{body}</p:transition>"#),
            "",
        ),
    ]);
    let size = d.presentation.sld_sz.as_mut().expect("a slide size");
    let width = size.cx.as_mut().expect("a width");
    width.0 = (width.0 as f64 * share).round() as i64;
    let t = Transition::of(d.slides[1].slide.transition.as_deref(), &d.slides[1].key)
        .expect("a transition");
    (rest(&d, 0), rest(&d, 1), t)
}

#[test]
fn a_dissolve_shows_powerpoints_cells_at_their_times() {
    let (a, b, t) = black_then_white("<p:dissolve/>");
    assert!(!t.approximated());
    // Each cell takes the first of two values, rows from the bottom up, each left to right.
    let mut state = 0;
    let mut r = vec![[0.0; 54]; 42];
    for row in (0..42).rev() {
        for cell in &mut r[row] {
            *cell = f64::from(crt_rand(&mut state)) / 32767.0;
            crt_rand(&mut state);
        }
    }
    for ms in [130, 500, 870] {
        let played = transition(&a, &b, &t, ms).expect("composes");
        played.frame.list.validate().expect("a valid list");
        let (pixels, w, h) = raster(&played);
        let u = f64::from(ms) / 1000.0;
        let mut checked = 0;
        for (row, values) in r.iter().enumerate() {
            for (column, &value) in values.iter().enumerate() {
                let expected = cosine_ease((u - 0.875 * value) / 0.125);
                let x = (column as f64 + 0.5) * f64::from(w) / 54.0;
                let y = (row as f64 + 0.5) * f64::from(h) / 42.0;
                let drawn = share_of_b(&pixels, w, x, y);
                assert!(
                    (drawn - expected).abs() < 0.01,
                    "{ms} ms, cell {column} of row {row}: {drawn} drawn, {expected} expected"
                );
                checked += 1;
            }
        }
        assert_eq!(checked, 2268);
    }
}

#[test]
fn random_bars_fade_their_corners_in_powerpoints_order() {
    for (dir, horizontal) in [("horz", true), ("vert", false)] {
        let (a, b, t) = black_then_white(&format!(r#"<p:randomBar dir="{dir}"/>"#));
        assert!(!t.approximated());
        // One pair is skipped; then each value is the first of two.
        let mut state = 0;
        crt_rand(&mut state);
        crt_rand(&mut state);
        let mut next = || {
            let v = f64::from(crt_rand(&mut state)) / 32767.0;
            crt_rand(&mut state);
            v
        };
        let mut edges = vec![[0.0; 2]; 101];
        if horizontal {
            for edge in &mut edges {
                *edge = [next(), next()];
            }
        } else {
            for side in 0..2 {
                for edge in &mut edges {
                    edge[side] = next();
                }
            }
        }
        let played = transition(&a, &b, &t, 400).expect("composes");
        played.frame.list.validate().expect("a valid list");
        let (pixels, w, h) = raster(&played);
        let (w, h) = (f64::from(w), f64::from(h));
        for (k, ends) in edges.iter().enumerate().skip(1).take(99) {
            for (side, &value) in ends.iter().enumerate() {
                let expected = cosine_ease((0.4 - 0.5 * value) / 0.5);
                // Edge k from the bottom (horizontal bars) or the left, at its near end (left or
                // bottom) or its far one, a pixel inside the slide.
                let (x, y) = if horizontal {
                    let y = h - k as f64 * h / 100.0;
                    (if side == 0 { 0.5 } else { w - 0.5 }, y)
                } else {
                    let x = k as f64 * w / 100.0;
                    (x, if side == 0 { h - 0.5 } else { 0.5 })
                };
                let drawn = share_of_b(&pixels, w as u32, x, y.min(h - 0.5));
                assert!(
                    (drawn - expected).abs() < 0.08,
                    "{dir}, edge {k}, end {side}: {drawn} drawn, {expected} expected"
                );
            }
        }
    }
}

/// A shape leaving through the `slide` filter is drawn as PowerPoint draws it, its entrance
/// backwards, and nothing of it is reported.
#[test]
fn a_slide_filter_leaving_reports_nothing() {
    let behaviours = format!(
        r#"<p:animEffect transition="out" filter="slide(fromBottom)"><p:cBhvr><p:cTn id="11" dur="1000"/>{}</p:cBhvr></p:animEffect>"#,
        target(2)
    );
    let d = deck(&[slide_xml(
        &rect(2, (100, 100, 400, 200), "FFFFFF"),
        "000000",
        "",
        &timing(&[vec![effect(10, 12, "exit", "clickEffect", &behaviours)]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let played = play(&rest(&d, 0), &tl, &At::step(1, 500)).expect("plays");
    assert!(played.approximated.is_empty(), "{:?}", played.approximated);
}

/// A slide whose white box, the whole slide, enters by the filter `filter` over a second.
fn entering_by(filter: &str) -> (Frame, SlideTimeline) {
    let behaviours = format!(
        r#"{}<p:animEffect transition="in" filter="{filter}"><p:cBhvr><p:cTn id="13" dur="1000"/>{}</p:cBhvr></p:animEffect>"#,
        show(11, 2),
        target(2)
    );
    let d = deck(&[slide_xml(
        &rect(2, (0, 0, 960, 540), "FFFFFF"),
        "000000",
        "",
        &timing(&[vec![effect(10, 9, "entr", "clickEffect", &behaviours)]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    (rest(&d, 0), tl)
}

/// A filter's alpha for the sampled value `v` when it has shown `p`, its edge 0.143 of the
/// value range.
fn filter_alpha(v: f64, p: f64) -> f64 {
    ((v - 1.0 + p * 1.143) / 0.143).clamp(0.0, 1.0)
}

#[test]
fn the_dissolve_filter_thresholds_powerpoints_texture() {
    let mut state = 0;
    let texture: Vec<f64> = (0..256 * 256)
        .map(|_| {
            crt_rand(&mut state);
            f64::from(255 - ((state >> 16) & 0xff)) / 255.0
        })
        .collect();
    let (frame, tl) = entering_by("dissolve");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let played = play(&frame, &tl, &At::step(1, 500)).expect("plays");
    played.frame.list.validate().expect("a valid list");
    assert!(played.approximated.is_empty(), "{:?}", played.approximated);
    let (pixels, w, h) = raster(&played);
    let (fw, fh) = (f64::from(w), f64::from(h));
    let mut checked = 0;
    for py in (3..h - 3).step_by(37) {
        for px in (3..w - 3).step_by(41) {
            // Bilinear between texel centres, clamped at the edges.
            let at = |pos: f64, side: f64| {
                let t = (pos + 0.5) / side * 256.0 - 0.5;
                let i = libm::floor(t);
                (
                    (i.max(0.0) as usize).min(255),
                    ((i + 1.0).max(0.0) as usize).min(255),
                    t - i,
                )
            };
            let ((x0, x1, fx), (y0, y1, fy)) = (at(f64::from(px), fw), at(f64::from(py), fh));
            let v = |x: usize, y: usize| texture[y * 256 + x];
            let value = (v(x0, y0) * (1.0 - fx) + v(x1, y0) * fx) * (1.0 - fy)
                + (v(x0, y1) * (1.0 - fx) + v(x1, y1) * fx) * fy;
            let expected = filter_alpha(value, 0.5);
            let drawn = share_of_b(&pixels, w, f64::from(px), f64::from(py));
            // The texture's alpha is held in bytes and the edge's slope is 7: a byte is 0.027.
            assert!(
                (drawn - expected).abs() < 0.06,
                "({px}, {py}): {drawn} drawn, {expected} expected"
            );
            checked += 1;
        }
    }
    assert!(checked > 200, "{checked}");
}

#[test]
fn the_random_bars_filter_thresholds_powerpoints_bars() {
    let mut state = 1;
    let bars: Vec<f64> = (0..256)
        .map(|_| {
            crt_rand(&mut state);
            f64::from(255 - ((state >> 16) & 0xff)) / 255.0
        })
        .collect();
    for (filter, horizontal) in [
        ("randombar(horizontal)", true),
        ("randombar(vertical)", false),
    ] {
        let (frame, tl) = entering_by(filter);
        let played = play(&frame, &tl, &At::step(1, 400)).expect("plays");
        played.frame.list.validate().expect("a valid list");
        assert!(played.approximated.is_empty(), "{:?}", played.approximated);
        let (pixels, w, h) = raster(&played);
        let side = if horizontal { h } else { w };
        let mut worst: f64 = 0.0;
        for i in 1..255usize {
            // A texel centre down the box (horizontal bars) or across it, in the middle of the
            // other axis.
            let pos = (i as f64 + 0.5) / 256.0 * f64::from(side);
            let (x, y) = if horizontal {
                (f64::from(w) / 2.0, pos)
            } else {
                (pos, f64::from(h) / 2.0)
            };
            // The raster samples the pixel's centre, between this texel's centre and the next.
            let t = (libm::floor(pos) + 0.5) / f64::from(side) * 256.0 - 0.5;
            let j = libm::floor(t) as usize;
            let value = bars[j] + (bars[j + 1] - bars[j]) * (t - j as f64);
            let expected = filter_alpha(value, 0.4);
            let drawn = share_of_b(&pixels, w, x, y);
            worst = worst.max((drawn - expected).abs());
        }
        // The texture's alpha is held in bytes and the edge's slope is 7: a byte is 0.027.
        assert!(worst < 0.06, "{filter}: {worst}");
    }
}

#[test]
fn hidden_slides_are_played_when_asked_and_one_jumped_to_continues_in_the_order() {
    let plain = || two_boxes("", "");
    let hidden = plain().replacen("<p:sld ", r#"<p:sld show="0" "#, 1);
    let d = deck(&[plain(), hidden, plain()]);
    let mut plan = ShowPlan::new(&d);
    assert_eq!(plan.order(), &[0, 2]);
    // Jumped to while left out: the next slide is the one after it in the order, the one
    // before it the one before.
    let at = Position::Step {
        slide: 1,
        step: 0,
        t: 0,
        shown: 0,
    };
    let at_slide = |p: Position| match p {
        Position::Step { slide, .. } | Position::Transition { slide, .. } => Some(slide),
        Position::End => None,
    };
    assert_eq!(at_slide(plan.next(&at, Input::Click)), Some(2));
    assert_eq!(at_slide(plan.next(&at, Input::Back)), Some(0));
    // Once stood on, the hidden slide is stepped back through, and still stepped over on.
    plan.mark_seen(1);
    let third = Position::Step {
        slide: 2,
        step: 0,
        t: 0,
        shown: 0,
    };
    assert_eq!(at_slide(plan.next(&third, Input::Back)), Some(1));
    let first = Position::Step {
        slide: 0,
        step: 0,
        t: 0,
        shown: 0,
    };
    assert_eq!(at_slide(plan.next(&first, Input::Click)), Some(2));
    plan.set_hidden_shown(&d, true);
    assert!(plan.hidden_shown());
    assert_eq!(plan.order(), &[0, 1, 2], "played in its place");
    plan.set_hidden_shown(&d, false);
    assert_eq!(plan.order(), &[0, 2]);
}

/// A fade at `progress` of its run, entering or `leaving`.
pub(crate) fn fading(progress: f64, leaving: bool) -> ActiveFilter {
    ActiveFilter {
        spec: FilterSpec::Fade,
        progress,
        leaving,
    }
}

/// An effect alone (PowerPoint 16.114's preview of an effect just applied, measured): its group
/// starts with the click although it waited for an effect before it, and the slide's other
/// effects are left out, so the shape the first one brought in stands visible from the start.
#[test]
fn an_effect_alone_plays_at_once_over_the_other_shapes_as_drawn() {
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![appear(10, 2), fade(20, 3, 500)], vec![fade_out(30, 2)]]),
    )]);
    let tl = SlideTimeline::effect_alone(&d, 0, 20)
        .expect("reads")
        .expect("the slide has the effect");
    assert_eq!(tl.steps(), 2, "step 0 and the effect's click");
    let s0 = tl.state(&At::step(0, 0));
    // A shape no effect of the timeline animates is drawn as the slide draws it.
    assert!(
        s0.shapes.get("2").is_none_or(|s| s.visible),
        "the other effects are left out"
    );
    assert!(
        !s0.shapes["3"].visible,
        "the effect's entrance starts hidden"
    );
    // Played as the slide plays it, the fade waits a second for the group before it.
    let s1 = tl.state(&At::step(1, 600));
    assert!(s1.shapes["3"].visible, "the fade plays at once");
    assert!(
        s1.shapes.get("2").is_none_or(|s| s.visible),
        "the exit of the next click is left out"
    );
    assert!(
        SlideTimeline::effect_alone(&d, 0, 999)
            .expect("reads")
            .is_none()
    );
}

/// A sequence alone (PowerPoint 16.114's play from an effect a trigger starts, measured): the
/// shape the slide's own sequence takes out and the one another trigger brings in stand as the
/// slide draws them, and the effects of the sequence itself start hidden.
#[test]
fn a_sequence_alone_plays_over_the_shapes_other_sequences_change_as_drawn() {
    let on_click = |id: i64, spid: i64, effect: String| {
        format!(
            r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="{id}" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cond></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{effect}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:seq>"#,
            id + 1,
            id + 2,
        )
    };
    let slide = |other: &str| {
        let own = timing(&[vec![fade(20, 2, 500)]]);
        let end = own.rfind("</p:childTnLst>").expect("the root's children");
        let triggered = on_click(50, 2, fade(70, 3, 500));
        let xml = format!("{}{triggered}{other}{}", &own[..end], &own[end..]);
        deck(&[two_boxes("", &xml)])
    };
    let alone = |d: &Deck, node: i64| SlideTimeline::sequence_alone(d, 0, node).expect("reads");
    let seen = |tl: &SlideTimeline, spid: &str| {
        let state = tl.state(&At::step(0, 0));
        state.shapes.get(spid).is_none_or(|s| s.visible)
    };
    let d = slide("");
    let whole = SlideTimeline::read(&d, 0).expect("reads");
    assert!(!seen(&whole, "2") && !seen(&whole, "3"));
    let triggered = alone(&d, 70).expect("the slide has the effect");
    assert_eq!(triggered.trigger_shapes(), ["2"]);
    assert!(seen(&triggered, "2") && !seen(&triggered, "3"));
    let own = alone(&d, 20).expect("the slide has the effect");
    assert!(own.trigger_shapes().is_empty());
    assert!(!seen(&own, "2") && seen(&own, "3"));
    assert!(alone(&d, 999).is_none());

    let d = slide(&on_click(80, 3, fade(90, 2, 500)));
    let other = alone(&d, 90).expect("the slide has the effect");
    assert_eq!(other.trigger_shapes(), ["3"]);
    assert!(!seen(&other, "2") && seen(&other, "3"));
}

/// The canvas draws a slide's timeline on its workers.
#[test]
fn a_timeline_is_shared_between_threads() {
    fn shared<T: Send + Sync>() {}
    shared::<SlideTimeline>();
}
