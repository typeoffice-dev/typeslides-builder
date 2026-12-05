//! End conditions (`p:endCondLst`, `p:endSync`) and the motion, scale and filter attributes
//! PowerPoint reads and draws nothing for (`testing/vrt/cases/playback-conditions`,
//! `testing/vrt/cases/playback-motion`).

use crate::tests::{deck, fade, timing, two_boxes};
use crate::{At, SlideTimeline};

const NEXT_CLICK_END: &str = r#"<p:endCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst>"#;

/// An effect `id` of class `class` on its behaviours, filled `fill`, with `extra` (end
/// conditions) after its start conditions.
fn effect_with(id: u32, class: &str, fill: &str, extra: &str, behaviours: &str) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="9" presetClass="{class}" presetSubtype="0" fill="{fill}" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst>{extra}<p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par>"#
    )
}

fn target(spid: u32) -> String {
    format!(r#"<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>"#)
}

fn half_opacity(id: u32, spid: u32) -> String {
    format!(
        r#"<p:set><p:cBhvr><p:cTn id="{id}" dur="indefinite"/>{}<p:attrNameLst><p:attrName>style.opacity</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="0.5"/></p:to></p:set>"#,
        target(spid)
    )
}

fn turn_and_grow(id: u32, spid: u32) -> String {
    format!(
        r#"<p:animRot by="5400000"><p:cBhvr><p:cTn id="{id}" dur="500" fill="hold"/>{t}<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot><p:animScale><p:cBhvr><p:cTn id="{}" dur="1500" fill="hold"/>{t}</p:cBhvr><p:by x="150000" y="150000"/></p:animScale>"#,
        id + 1,
        t = target(spid)
    )
}

#[test]
fn an_effect_ended_by_the_next_click_plays_through_its_step_and_stops_at_the_next() {
    let until_next = effect_with(10, "emph", "remove", NEXT_CLICK_END, &half_opacity(11, 2));
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![until_next], vec![fade(20, 3, 1000)]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    assert_eq!(tl.state(&At::step(1, 0)).shapes["2"].opacity, 0.5);
    assert_eq!(tl.state(&At::step(1, 60_000)).shapes["2"].opacity, 0.5);
    // The next click stops it; fill="remove" puts the box back as it rests.
    assert!(
        tl.state(&At::step(2, 0))
            .shapes
            .get("2")
            .is_none_or(|s| s.opacity == 1.0)
    );
}

#[test]
fn an_effect_synced_to_its_first_child_ends_when_that_child_ends() {
    let first = r#"<p:endSync evt="end" delay="0"><p:rtn val="first"/></p:endSync>"#;
    let d = deck(&[two_boxes(
        "",
        &timing(&[vec![effect_with(
            10,
            "emph",
            "hold",
            first,
            &turn_and_grow(11, 2),
        )]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let s = &tl.state(&At::step(1, 1500)).shapes["2"];
    assert!((s.rot - 90.0).abs() < 1e-9, "{}", s.rot);
    // The stretch stopped a third through its 1500 ms.
    assert!(
        (s.scale.0 - (1.0 + 0.5 / 3.0)).abs() < 1e-9,
        "{:?}",
        s.scale
    );
}

#[test]
fn a_turned_path_zoomed_contents_and_the_image_filter_are_read_without_a_report() {
    let path = format!(
        r#"<p:animMotion origin="layout" path="M 0 0 L 0.25 0 E" pathEditMode="relative" rAng="5400000" ptsTypes="AA"><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"/>{}<p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr><p:rCtr x="12500" y="0"/></p:animMotion>"#,
        target(2)
    );
    let zoom = format!(
        r#"<p:animScale zoomContents="1"><p:cBhvr><p:cTn id="21" dur="1000" fill="hold"/>{}</p:cBhvr><p:by x="150000" y="150000"/></p:animScale>"#,
        target(3)
    );
    let image = format!(
        r#"<p:animEffect filter="image" prLst="opacity: 0.5"><p:cBhvr><p:cTn id="31" dur="1000"/>{}</p:cBhvr></p:animEffect>"#,
        target(3)
    );
    let d = deck(&[two_boxes(
        "",
        &timing(&[
            vec![effect_with(10, "path", "hold", "", &path)],
            vec![effect_with(20, "emph", "hold", "", &zoom)],
            vec![effect_with(30, "emph", "hold", "", &image)],
        ]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    // The path moves the box straight right, as its points say.
    let moved = &tl.state(&At::step(1, 1000)).shapes["2"];
    let start = tl.state(&At::step(1, 0)).shapes["2"].clone();
    assert!((moved.cy - start.cy).abs() < 1e-9);
    assert!(moved.cx > start.cx);
    // The image filter leaves the box drawn whole.
    assert!(tl.state(&At::step(3, 500)).shapes["3"].filters.is_empty());
}

#[test]
fn an_end_condition_delay_counts_from_the_parents_begin() {
    // The effect starts 500 ms into its group and ends at 1300 ms into the group, not 1800.
    let end = r#"<p:endCondLst><p:cond delay="1300"/></p:endCondLst>"#;
    let spin = format!(
        r#"<p:animRot by="21600000"><p:cBhvr><p:cTn id="11" dur="3000" fill="hold"/>{}<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#,
        target(2)
    );
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="500"/></p:stCondLst>{end}<p:childTnLst>{spin}</p:childTnLst></p:cTn></p:par>"#
    );
    let d = deck(&[two_boxes("", &timing(&[vec![effect]]))]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    // Stopped after 800 ms of its 3000 ms turn: 96 degrees, held.
    let s = &tl.state(&At::step(1, 2500)).shapes["2"];
    assert!((s.rot - 96.0).abs() < 1e-6, "{}", s.rot);
}
