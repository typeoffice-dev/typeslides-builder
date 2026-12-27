use std::collections::BTreeSet;

use typecore_ooxml::write_fragment;

use crate::effects::{EffectStart, main_steps, trigger_steps};
use crate::read_part;
use crate::schema::p;
use crate::timing_shapes::without_shapes;

const START: &str = "<p:stCondLst><p:cond delay=\"0\"/></p:stCondLst>";

/// An effect of half a second on the shape `spid`, which starts as `start` says.
fn effect(spid: u32, start: &str) -> String {
    format!(
        "<p:par><p:cTn presetID=\"10\" presetClass=\"entr\" fill=\"hold\" nodeType=\"{start}Effect\">{START}\
         <p:childTnLst><p:animEffect transition=\"in\" filter=\"fade\"><p:cBhvr><p:cTn dur=\"500\"/>\
         <p:tgtEl><p:spTgt spid=\"{spid}\"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>"
    )
}

/// A step that starts after `delay`, of the groups `groups`, each its start and its effects.
fn step(delay: &str, groups: &[(u32, &[String])]) -> String {
    let groups: String = groups
        .iter()
        .map(|(at, effects)| {
            format!(
                "<p:par><p:cTn fill=\"hold\"><p:stCondLst><p:cond delay=\"{at}\"/></p:stCondLst>\
                 <p:childTnLst>{}</p:childTnLst></p:cTn></p:par>",
                effects.concat()
            )
        })
        .collect();
    format!(
        "<p:par><p:cTn fill=\"hold\"><p:stCondLst><p:cond delay=\"{delay}\"/></p:stCondLst>\
         <p:childTnLst>{groups}</p:childTnLst></p:cTn></p:par>"
    )
}

fn main_sequence(steps: &[String]) -> String {
    format!(
        "<p:seq concurrent=\"1\" nextAc=\"seek\"><p:cTn id=\"2\" dur=\"indefinite\" nodeType=\"mainSeq\">\
         <p:childTnLst>{}</p:childTnLst></p:cTn></p:seq>",
        steps.concat()
    )
}

/// A sequence a click on the shape `spid` starts.
fn started_by(spid: u32, steps: &[String]) -> String {
    let click = format!(
        "<p:cond evt=\"onClick\" delay=\"0\"><p:tgtEl><p:spTgt spid=\"{spid}\"/></p:tgtEl></p:cond>"
    );
    format!(
        "<p:seq concurrent=\"1\" nextAc=\"seek\"><p:cTn id=\"20\" restart=\"whenNotActive\" fill=\"hold\" \
         evtFilter=\"cancelBubble\" nodeType=\"interactiveSeq\"><p:stCondLst>{click}</p:stCondLst>\
         <p:endSync evt=\"end\" delay=\"0\"><p:rtn val=\"all\"/></p:endSync><p:childTnLst>{}</p:childTnLst>\
         </p:cTn><p:nextCondLst>{click}</p:nextCondLst></p:seq>",
        steps.concat()
    )
}

/// The timing of `sequences` once the shape `gone` left the slide.
fn left(sequences: &[String], gone: &str) -> p::SlideTiming {
    let xml = format!(
        "<p:timing xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:tnLst><p:par>\
         <p:cTn id=\"1\" dur=\"indefinite\" restart=\"never\" nodeType=\"tmRoot\"><p:childTnLst>{}</p:childTnLst>\
         </p:cTn></p:par></p:tnLst></p:timing>",
        sequences.concat()
    );
    let mut timing: p::SlideTiming = read_part(xml.as_bytes()).unwrap();
    assert!(without_shapes(&mut timing, &BTreeSet::from([gone])));
    let written = write_fragment(&timing, "p:timing");
    assert!(!written.contains(&format!("spid=\"{gone}\"")), "{written}");
    timing
}

/// The number of a step and its groups, each the shapes with the starts of their effects.
type Step = (u32, Vec<Vec<(String, EffectStart)>>);

/// The slide's own order: each step's number, 0 for one that starts with the slide, with the shape
/// and the start of each of its effects, a list for each group.
fn order(timing: &p::SlideTiming) -> Vec<Step> {
    main_steps(timing)
        .into_iter()
        .map(|step| {
            let groups = step.groups.into_iter();
            let groups = groups.map(|g| g.rows.into_iter().map(|r| (r.spid, r.start)).collect());
            (step.number, groups.collect())
        })
        .collect()
}

fn on(spid: &str, start: EffectStart) -> (String, EffectStart) {
    (spid.to_string(), start)
}

#[test]
fn what_a_shape_taken_out_started_plays_after_the_slides_own_order() {
    let own = main_sequence(&[step("indefinite", &[(0, &[effect(2, "click")])])]);
    let first = step("0", &[(0, &[effect(4, "click"), effect(2, "with")])]);
    let second = step("indefinite", &[(0, &[effect(4, "click")])]);
    let other = started_by(5, &[step("0", &[(0, &[effect(2, "click")])])]);
    let timing = left(&[own, started_by(3, &[first, second]), other], "3");
    let clicked = |spid| on(spid, EffectStart::Click);
    assert_eq!(
        order(&timing),
        [
            (1, vec![vec![clicked("2")]]),
            (2, vec![vec![clicked("4"), on("2", EffectStart::With)]]),
            (3, vec![vec![clicked("4")]]),
        ]
    );
    assert_eq!(trigger_steps(&timing).len(), 1);
}

#[test]
fn a_slide_without_an_order_of_its_own_gets_one() {
    let started = started_by(3, &[step("0", &[(0, &[effect(2, "click")])])]);
    let timing = left(&[started], "3");
    assert_eq!(
        order(&timing),
        [(1, vec![vec![on("2", EffectStart::Click)]])]
    );
    assert!(trigger_steps(&timing).is_empty());
    let written = write_fragment(&timing, "p:timing");
    for part in ["evt=\"onPrev\"", "evt=\"onNext\"", "dur=\"indefinite\""] {
        assert!(written.contains(part), "{part}: {written}");
    }
    for part in ["cancelBubble", "whenNotActive", "endSync", "onClick"] {
        assert!(!written.contains(part), "{part}: {written}");
    }
}

#[test]
fn an_effect_left_first_starts_with_the_slide() {
    let steps = [
        step(
            "indefinite",
            &[(0, &[effect(2, "click"), effect(4, "with")])],
        ),
        step("indefinite", &[(0, &[effect(3, "click")])]),
    ];
    assert_eq!(
        order(&left(&[main_sequence(&steps)], "2")),
        [
            (0, vec![vec![on("4", EffectStart::With)]]),
            (1, vec![vec![on("3", EffectStart::Click)]]),
        ]
    );
    // A sound that starts itself with a click, an effect beside it.
    let started = step("0", &[(0, &[effect(5, "click"), effect(2, "with")])]);
    assert_eq!(
        order(&left(&[started_by(5, &[started])], "5")),
        [(0, vec![vec![on("2", EffectStart::With)]])]
    );
}

#[test]
fn a_step_left_without_its_click_plays_in_the_one_before_it() {
    let before = step("indefinite", &[(0, &[effect(2, "click")])]);
    let with = step(
        "indefinite",
        &[(0, &[effect(3, "click"), effect(4, "with")])],
    );
    assert_eq!(
        order(&left(&[main_sequence(&[before.clone(), with])], "3")),
        [(
            1,
            vec![vec![
                on("2", EffectStart::Click),
                on("4", EffectStart::With)
            ]]
        )]
    );
    let after = step(
        "indefinite",
        &[(0, &[effect(3, "click")]), (500, &[effect(4, "after")])],
    );
    let timing = left(&[main_sequence(&[before, after])], "3");
    assert_eq!(
        order(&timing),
        [(
            1,
            vec![
                vec![on("2", EffectStart::Click)],
                vec![on("4", EffectStart::After)],
            ]
        )]
    );
    // It starts where the effect before it ends.
    assert!(write_fragment(&timing, "p:timing").contains("delay=\"500\""));
}
