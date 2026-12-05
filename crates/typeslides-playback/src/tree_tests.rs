//! Timing-tree semantics past the effects themselves: after effects (`p:subTnLst`), end
//! conditions (`p:endCondLst`), an effect ended with its first child (`p:endSync`) and time
//! filters (`tmFilter`), as PowerPoint 16.114 played them (`testing/vrt/cases/playback-trees`).

use crate::tests::{deck, effect, show_to, slide_xml, timing};
use crate::{At, SlideTimeline};

const NS_BOXES: (&str, &str) = (
    r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="a"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1524000" y="2159000"/><a:ext cx="2540000" cy="2540000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></p:spPr></p:sp>"#,
    r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="b"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="8128000" y="2159000"/><a:ext cx="2540000" cy="2540000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="000000"/></a:solidFill></p:spPr></p:sp>"#,
);

fn target(spid: u32) -> String {
    format!(r#"<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>"#)
}

/// The timeline of one slide of the two boxes whose main sequence is `clicks`.
fn timeline(clicks: &[Vec<String>]) -> SlideTimeline {
    let tree = format!("{}{}", NS_BOXES.0, NS_BOXES.1);
    let d = deck(&[slide_xml(&tree, "3080D0", "", &timing(clicks))]);
    SlideTimeline::read(&d, 0).expect("the slide reads")
}

/// A fade in of `spid` over 1000 ms, with `extra` after its behaviours (a `p:subTnLst`).
fn fade_then(id: u32, spid: u32, extra: &str) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{}<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{}" dur="1000"/>{}</p:cBhvr></p:animEffect></p:childTnLst>{extra}</p:cTn></p:par>"#,
        show_to(id + 1, &target(spid)),
        id + 2,
        target(spid)
    )
}

/// The after effect PowerPoint writes to hide `spid`: at the effect `effect`'s end
/// (`sameClick`) or on the next click (`nextClick`).
fn hide(rel: &str, effect: u32, spid: u32) -> String {
    let start = if rel == "sameClick" {
        format!(
            r#"<p:stCondLst><p:cond evt="end" delay="0"><p:tn val="{effect}"/></p:cond></p:stCondLst>"#
        )
    } else {
        String::new()
    };
    format!(
        r#"<p:subTnLst><p:set><p:cBhvr override="childStyle"><p:cTn dur="1" fill="hold" display="0" masterRel="{rel}" afterEffect="1">{start}</p:cTn>{}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="hidden"/></p:to></p:set></p:subTnLst>"#,
        target(spid)
    )
}

/// A whole turn of `spid` over `dur` ms, its time node stating `attrs`.
fn turn(id: u32, spid: u32, dur: u32, attrs: &str) -> String {
    format!(
        r#"<p:animRot by="21600000"><p:cBhvr><p:cTn id="{id}" dur="{dur}"{attrs} fill="hold"/>{}<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#,
        target(spid)
    )
}

/// An emphasis effect starting `delay` ms into its group, its time node stating `attrs` and
/// holding `ends` and `behaviours`.
fn emphasis(id: u32, delay: u32, attrs: &str, ends: &str, behaviours: &str) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="8" presetClass="emph" presetSubtype="0"{attrs} fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst>{ends}<p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par>"#
    )
}

fn visible(tl: &SlideTimeline, at: At, spid: &str) -> bool {
    tl.state(&at).shapes.get(spid).is_none_or(|s| s.visible)
}

fn turned(tl: &SlideTimeline, at: At, spid: &str) -> f64 {
    tl.state(&at).shapes.get(spid).map_or(0.0, |s| s.rot)
}

#[test]
fn an_after_effect_hides_its_shape_when_the_effect_ends() {
    let tl = timeline(&[vec![fade_then(10, 2, &hide("sameClick", 10, 2))]]);
    assert!(
        !visible(&tl, At::step(0, 0), "2"),
        "an entrance starts hidden"
    );
    assert!(
        visible(&tl, At::step(1, 500), "2"),
        "shown while it fades in"
    );
    assert!(visible(&tl, At::step(1, 999), "2"));
    assert!(
        !visible(&tl, At::step(1, 1001), "2"),
        "hidden once the fade ends"
    );
    assert_eq!(tl.step_end(1), Some(1001));
}

#[test]
fn an_after_effect_on_the_next_click_hides_its_shape_as_that_click_starts() {
    let tl = timeline(&[
        vec![fade_then(10, 2, &hide("nextClick", 10, 2))],
        vec![effect(
            20,
            10,
            "entr",
            "clickEffect",
            &show_to(21, &target(3)),
        )],
    ]);
    assert!(
        visible(&tl, At::step(1, 5000), "2"),
        "the click's own step keeps it"
    );
    assert!(
        !visible(&tl, At::step(2, 0), "2"),
        "the next click hides it at once"
    );
    assert!(!visible(&tl, At::step(2, 1000), "2"));
}

#[test]
fn an_end_condition_cuts_a_repeat_at_its_delay_from_the_parents_start() {
    let ends = r#"<p:endCondLst><p:cond delay="1300"/></p:endCondLst>"#;
    let tl = timeline(&[vec![emphasis(
        10,
        0,
        r#" repeatCount="indefinite""#,
        ends,
        &turn(11, 2, 1000, ""),
    )]]);
    assert!((turned(&tl, At::step(1, 650), "2") - 234.0).abs() < 1e-9);
    // Cut 1.3 plays in, it holds the angle of its second play's 0.3 (468 degrees).
    assert!((turned(&tl, At::step(1, 5000), "2") - 108.0).abs() < 1e-9);
    // The delay counts from the group's start, not the effect's own: an effect starting
    // 500 ms in turns for 800 ms.
    let late = timeline(&[vec![emphasis(
        10,
        500,
        r#" repeatCount="indefinite""#,
        ends,
        &turn(11, 2, 1000, ""),
    )]]);
    assert!((turned(&late, At::step(1, 5000), "2") - 288.0).abs() < 1e-9);
    assert_eq!(late.step_end(1), Some(1300));
}

#[test]
fn an_effect_synced_to_its_first_child_freezes_the_others_then() {
    let sync = r#"<p:endSync evt="end" delay="0"><p:rtn val="first"/></p:endSync>"#;
    let tl = timeline(&[vec![emphasis(
        10,
        0,
        "",
        sync,
        &format!("{}{}", turn(11, 2, 1000, ""), turn(12, 3, 3000, "")),
    )]]);
    assert!((turned(&tl, At::step(1, 2000), "2") - 360.0).abs() < 1e-9);
    assert!((turned(&tl, At::step(1, 2000), "3") - 120.0).abs() < 1e-9);
    assert_eq!(tl.step_end(1), Some(1000));
}

#[test]
fn an_effect_synced_to_its_first_child_and_ended_by_the_next_click_ends_with_the_child() {
    // The next click is later than any child's end in the step, so p:endSync still ends it.
    let ends = r#"<p:endCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst><p:endSync evt="end" delay="0"><p:rtn val="first"/></p:endSync>"#;
    let tl = timeline(&[vec![emphasis(
        10,
        0,
        "",
        ends,
        &format!("{}{}", turn(11, 2, 1000, ""), turn(12, 3, 3000, "")),
    )]]);
    assert!((turned(&tl, At::step(1, 2000), "3") - 120.0).abs() < 1e-9);
    assert_eq!(tl.step_end(1), Some(1000));
}

#[test]
fn a_time_filter_bends_a_behaviours_progress() {
    let filtered = turn(11, 2, 1000, r#" tmFilter="0,0; 0.5,1; 1,1""#);
    let tl = timeline(&[vec![emphasis(10, 0, "", "", &filtered)]]);
    assert!((turned(&tl, At::step(1, 250), "2") - 180.0).abs() < 1e-9);
    assert!((turned(&tl, At::step(1, 500), "2") - 360.0).abs() < 1e-9);
    assert!((turned(&tl, At::step(1, 750), "2") - 360.0).abs() < 1e-9);
}

#[test]
fn a_time_filter_on_an_effect_bends_the_time_of_its_behaviours() {
    // The filter PowerPoint 16.114 played on an effect's p:par in playback-trees: a fifth of
    // the way at half the time.
    let tl = timeline(&[vec![emphasis(
        10,
        0,
        r#" tmFilter="0,0; 0.5,0.2; 1,1""#,
        "",
        &turn(11, 2, 1000, ""),
    )]]);
    assert!((turned(&tl, At::step(1, 250), "2") - 36.0).abs() < 1e-9);
    assert!((turned(&tl, At::step(1, 500), "2") - 72.0).abs() < 1e-9);
    assert!((turned(&tl, At::step(1, 750), "2") - 216.0).abs() < 1e-9);
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
}

#[test]
fn a_repeat_until_the_next_click_plays_until_the_step_ends_and_is_reported() {
    let ends = r#"<p:endCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst>"#;
    let tl = timeline(&[
        vec![emphasis(
            10,
            0,
            r#" repeatCount="indefinite""#,
            ends,
            &turn(11, 2, 1000, ""),
        )],
        vec![effect(
            20,
            10,
            "entr",
            "clickEffect",
            &show_to(21, &target(3)),
        )],
    ]);
    assert_eq!(tl.step_end(1), None, "nothing in the step ends it");
    // A turn is drawn by its angle within the current play: 2.25 plays show a quarter turn.
    assert!((turned(&tl, At::step(1, 2250), "2") - 90.0).abs() < 1e-9);
    // The next click holds it; where depends on when the click came, which a position does
    // not hold, so it rests where its first play ends.
    assert!((turned(&tl, At::step(2, 0), "2") - 360.0).abs() < 1e-9);
    assert!(
        tl.unplayed()
            .iter()
            .any(|u| u.what.contains("until the next click")),
        "{:?}",
        tl.unplayed()
    );
}

/// The layout and master timing deck of the playback VRT
/// (`testing/vrt/cases/playback-layouts`).
fn layouts_deck() -> typeslides_model::deck::Deck {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/vrt/cases/playback-layouts/deck.pptx"
    );
    let bytes = std::fs::read(path).expect("the deck reads");
    typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).expect("a package"))
        .expect("a deck")
        .deck
}

#[test]
fn a_masters_and_a_layouts_clicks_play_before_the_slides() {
    let deck = layouts_deck();
    // The master's box, then the layout's box and title, then the slide's own box.
    let tl = SlideTimeline::read(&deck, 3).expect("the slide reads");
    assert_eq!(tl.steps(), 4);
    let state = |step| tl.state(&At::step(step, 2000));
    let at_start = tl.state(&At::step(0, 0));
    for hidden in ["master:20", "layout:10", "2", "3"] {
        assert!(
            at_start.shapes.get(hidden).is_some_and(|s| !s.visible),
            "{hidden} starts hidden: {:?}",
            at_start.shapes.keys().collect::<Vec<_>>()
        );
    }
    assert!(state(1).shapes["master:20"].visible);
    assert!(!state(1).shapes["layout:10"].visible);
    assert!(state(2).shapes["layout:10"].visible);
    assert!(
        state(2).shapes["2"].visible,
        "the layout's title effect plays on the slide's title"
    );
    assert!(!state(2).shapes["3"].visible);
    assert!(state(3).shapes["3"].visible);
}

#[test]
fn show_master_placeholder_animation_off_keeps_the_title_still() {
    let deck = layouts_deck();
    let tl = SlideTimeline::read(&deck, 2).expect("the slide reads");
    assert_eq!(tl.steps(), 3);
    let at_start = tl.state(&At::step(0, 0));
    assert!(at_start.shapes.get("2").is_none_or(|s| s.visible));
    assert!(at_start.shapes.get("layout:10").is_some_and(|s| !s.visible));
}

#[test]
fn a_timing_powerpoint_drops_on_open_plays_without_effects() {
    // PowerPoint's timing check fails on a p:excl inside a click and drops the slide's whole
    // timing tree (testing/powerpoint-probes/timing-tree); the click beside it goes with it.
    let fade = crate::tests::fade(10, 2, 500);
    let wrapped = format!(
        r#"<p:excl><p:cTn id="90" fill="hold"><p:childTnLst>{}</p:childTnLst></p:cTn></p:excl>"#,
        crate::tests::fade(20, 3, 500)
    );
    let dropped = timeline(&[vec![fade.clone()], vec![wrapped]]);
    assert_eq!(dropped.steps(), 1, "only the slide's start is left");
    assert_eq!(dropped.unplayed().len(), 1, "{:?}", dropped.unplayed());
    assert!(dropped.unplayed()[0].what.contains("drops on open"));
    let kept = timeline(&[vec![fade]]);
    assert_eq!(kept.steps(), 2);
    assert!(kept.unplayed().is_empty(), "{:?}", kept.unplayed());
}
