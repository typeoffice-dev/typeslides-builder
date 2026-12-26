//! How much plays on the lines of a character range (`p:charRg`): what its behaviours hold counts,
//! and so does what starts on it while the show runs.

use crate::paragraph_tests::text_box;
use crate::stage_tests::{NOW, Running, on};
use crate::tests::{deck, slide_xml, timing};
use crate::unit_tests::rest;
use crate::{Frame, Heard};

/// The lines of the text, each a letter with its paragraph's end after it.
const LINES: usize = 200;
/// What the behaviours of the range name it by.
const RANGE: &str = "2#c0-400";

/// A `p:cBhvr` numbered `id` on the attribute `attribute` of the whole text's range.
fn on_range(id: usize, attribute: &str) -> String {
    format!(
        r#"<p:cBhvr><p:cTn id="{id}" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="2"><p:txEl><p:charRg st="0" end="400"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>{attribute}</p:attrName></p:attrNameLst></p:cBhvr>"#
    )
}

fn turn(id: usize) -> String {
    format!(r#"<p:animRot by="60000">{}</p:animRot>"#, on_range(id, "r"))
}

/// A show whose first click starts one effect of `behaviours` on the text 2, half a second into that
/// click; and the slide at rest. `beside` are time nodes beside the main sequence.
fn running(behaviours: &str, beside: &str) -> (Running, Frame) {
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst>{NOW}</p:stCondLst><p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par>"#
    );
    let shapes = text_box(2, &["a"; LINES]) + &text_box(3, &["b"]);
    let children = "<p:childTnLst>";
    let timing = timing(&[vec![effect]]).replacen(children, &format!("{children}{beside}"), 1);
    let d = deck(&[slide_xml(&shapes, "308080", "", &timing)]);
    let mut show = Running::on(&d);
    let frame = rest(&d, 0, &show.timeline);
    show.click();
    show.wait(500);
    (show, frame)
}

/// How many pieces the range plays as where `show` stands, and how many behaviours play on them.
fn playing(show: &Running, frame: &Frame) -> (usize, usize) {
    let at = show.place();
    let state = show.timeline.state_in(frame, &at);
    let of_range = |id: &&String| id.starts_with(RANGE);
    let pieces = state.shapes.keys().filter(of_range).count();
    let past = state
        .approximated
        .iter()
        .any(|u| u.what.contains("more lines than its effects play apart"));
    assert_eq!(past, pieces == 1, "{:?}", state.approximated);
    let timeline = show.timeline.timing.at(at.course.as_ref());
    let steps = timeline.steps.iter().chain([&timeline.beside]);
    let behaviours = steps.flat_map(|step| &step.behaviours);
    (pieces, behaviours.filter(|b| b.target == RANGE).count())
}

/// A position goes through the values of a behaviour once for each line.
#[test]
fn an_effect_of_many_values_plays_on_a_bounded_number_of_lines() {
    let moved = |values: usize| {
        let values: String = (0..values)
            .map(|i| format!(r#"<p:tav tm="{i}"><p:val><p:fltVal val="{i}"/></p:val></p:tav>"#))
            .collect();
        running(
            &format!(
                r#"<p:anim calcmode="lin" valueType="num">{}<p:tavLst>{values}</p:tavLst></p:anim>"#,
                on_range(11, "style.rotation")
            ),
            "",
        )
    };
    let (show, frame) = moved(100);
    assert_eq!(playing(&show, &frame), (LINES, 1));
    let (show, frame) = moved(6_000);
    assert_eq!(playing(&show, &frame), (1, 1));
}

/// Every line keeps the text a behaviour sets.
#[test]
fn an_effect_setting_a_long_text_plays_on_a_bounded_number_of_lines() {
    let named = |name: &str| {
        running(
            &format!(
                r#"<p:set>{}<p:to><p:strVal val="{name}"/></p:to></p:set>"#,
                on_range(11, "style.fontFamily")
            ),
            "",
        )
    };
    let (show, frame) = named("Georgia");
    assert_eq!(playing(&show, &frame), (LINES, 1));
    let (show, frame) = named(&"x".repeat(100_000));
    assert_eq!(playing(&show, &frame), (1, 1));
}

/// What a click on a shape starts is not in the timeline the slide starts with.
#[test]
fn what_starts_on_a_range_while_the_show_runs_counts_for_its_lines() {
    let waiting = |turns: usize| {
        let turns: String = (0..turns).map(|i| turn(1_000 + i)).collect();
        let step = |id: usize, start: &str, children: &str| {
            format!(
                r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst>{start}</p:stCondLst><p:childTnLst>{children}</p:childTnLst></p:cTn></p:par>"#
            )
        };
        let steps = step(52, &on("onClick", 3, 0), &turn(53)) + &step(54, NOW, &turns);
        let sequence = format!(
            r#"<p:seq><p:cTn id="51" fill="hold"><p:childTnLst>{steps}</p:childTnLst></p:cTn></p:seq>"#
        );
        running(&turn(11), &step(50, NOW, &sequence))
    };
    for (turns, lines) in [(20, LINES), (200, 1)] {
        let (mut show, frame) = waiting(turns);
        assert_eq!(playing(&show, &frame), (LINES, 1));
        assert_eq!(show.press(3), Heard::Noted);
        show.wait(1_500);
        assert_eq!(playing(&show, &frame), (lines, 2 + turns));
    }
}
