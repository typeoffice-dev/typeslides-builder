//! `rand` in animation formulas: the values a show draws (`crate::state`'s `Sequence`).

use crate::tests::{deck, effect, show_to, slide_xml, timing};
use crate::{At, SlideTimeline};

/// A box 2 that moves along x from `#ppt_x` to `#ppt_x+rand(0.5)` in one click.
fn moved() -> String {
    let target = r#"<p:tgtEl><p:spTgt spid="2"/></p:tgtEl>"#;
    let anim = format!(
        r##"<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="12" dur="1000" fill="hold"/>{target}<p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="#ppt_x"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="#ppt_x+rand(0.5)"/></p:val></p:tav></p:tavLst></p:anim>"##
    );
    let box2 = r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1524000" y="1524000"/><a:ext cx="1524000" cy="1524000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp>"#;
    slide_xml(
        box2,
        "308080",
        "",
        &timing(&[vec![effect(
            10,
            42,
            "path",
            "clickEffect",
            &format!("{}{anim}", show_to(11, target)),
        )]]),
    )
}

fn end_x(timeline: &SlideTimeline) -> f64 {
    timeline.state(&At::step(1, 1000)).shapes["2"].cx
}

#[test]
fn a_show_draws_rand_once_per_behaviour_and_another_show_draws_again() {
    let d = deck(&[moved()]);
    let read = SlideTimeline::read(&d, 0).expect("reads");
    let start = read.state(&At::step(1, 0)).shapes["2"].cx;
    // Seed 0 unless a viewer seeds the show: every read draws the same.
    let once = end_x(&read);
    assert_eq!(once, end_x(&SlideTimeline::read(&d, 0).expect("reads")));
    let moved_by = once - start;
    assert!((0.0..0.5 * 960.0).contains(&moved_by), "{moved_by}");
    // Within a show the value holds at every position, so no frame jumps.
    let show = read.clone().with_seed(7);
    let half = show.state(&At::step(1, 500)).shapes["2"].cx;
    let end = end_x(&show);
    assert!(((half - start) * 2.0 - (end - start)).abs() < 1e-9);
    // Other shows draw other values.
    let draws: Vec<f64> = (1..=8)
        .map(|seed| end_x(&read.clone().with_seed(seed)))
        .collect();
    let mut distinct = draws.clone();
    distinct.sort_by(f64::total_cmp);
    distinct.dedup();
    assert!(distinct.len() >= 7, "{draws:?}");
    // PowerPoint draws other values in every show too: nothing is approximated.
    assert!(
        show.state(&At::step(1, 1000)).approximated.is_empty(),
        "{:?}",
        show.state(&At::step(1, 1000)).approximated
    );
}
