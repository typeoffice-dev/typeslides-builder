//! Click times a recording keeps in a slide's `TIMING` tag (`docs/design/playback.md`,
//! 「기록한 클릭 시간」), replayed by the show's plan when the show uses timings. The times are the
//! ones the playback-timings movie (testing/vrt/playback/make_deck.py --timings) measured.

use std::sync::Arc;

use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typeslides_model::deck::{Deck, TAGS_RELATIONSHIP};
use typeslides_model::schema::p;

use crate::course::Awaited;
use crate::recorded::timing_tag;
use crate::tests::{deck, fade, timing, two_boxes};
use crate::{
    CallPlace, Fired, Input, MediaCall, NextChange, Position, Route, ShowPlan, SlideTimeline,
};

pub(crate) const FADE: &str =
    r#"<p:transition spd="slow" advClick="0" advTm="5000" p14:dur="1000"><p:fade/></p:transition>"#;
const CUT: &str = r#"<p:transition advClick="0" advTm="6000"/>"#;

/// A deck of one slide of `clicks` fades whose `TIMING` tag holds `value`.
pub(crate) fn tagged(value: &str, clicks: usize, transition: &str) -> Deck {
    let steps: Vec<Vec<String>> = (0..clicks)
        .map(|k| {
            let id = 10 * u32::try_from(k + 1).expect("few clicks");
            vec![fade(id, 2 + u32::try_from(k % 2).expect("0 or 1"), 1000)]
        })
        .collect();
    let xml = two_boxes(transition, &timing(&steps)).replace(
        "</p:spTree></p:cSld>",
        r#"</p:spTree><p:custDataLst><p:tags r:id="rIdTags"/></p:custDataLst></p:cSld>"#,
    );
    let mut d = deck(&[xml]);
    retag(&mut d, value);
    let slide = Arc::make_mut(&mut d.slides[0]);
    slide.rels.push(Relationship {
        id: "rIdTags".into(),
        kind: TAGS_RELATIONSHIP,
        target: RelTarget::Product(ProductTarget::Part(0)),
    });
    d
}

/// Sets the deck's first tag list part to a `TIMING` tag of `value`.
fn retag(d: &mut Deck, value: &str) {
    let list = p::TagList {
        tag: vec![p::StringTag {
            name: Some("TIMING".into()),
            val: Some(value.into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    if d.tags.is_empty() {
        d.tags.push(list);
    } else {
        d.tags[0] = list;
    }
}

fn step_of(at: &Position) -> (usize, u32) {
    match *at {
        Position::Step { step, t, .. } => (step, t),
        ref other => panic!("not on a step: {other:?}"),
    }
}

fn after(plan: &ShowPlan, from: &Position, ms: u32) -> Position {
    plan.next(from, Input::Elapsed(ms))
}

#[test]
fn a_timing_value_is_seconds_since_the_click_before() {
    assert_eq!(timing_tag("|3.1|3"), Some(vec![3100, 6100]));
    assert_eq!(timing_tag("|3.3"), Some(vec![3300]));
    assert_eq!(timing_tag(""), Some(vec![]));
    assert_eq!(timing_tag("|.5|0.25"), Some(vec![500, 750]));
    assert_eq!(
        timing_tag("|1.2345"),
        Some(vec![1235]),
        "rounded at the fourth decimal"
    );
    for bad in ["|", "3.1|3", "|a", "|-1", "|1,5", "|1.2.3", "|1e3"] {
        assert_eq!(timing_tag(bad), None, "{bad}");
    }
}

#[test]
fn recorded_clicks_start_their_steps_at_their_times() {
    // The movie started the steps of `|1.5|2` 1.5 s and 3.5 s into the slide.
    let d = tagged("|1.5|2", 2, CUT);
    let plan = ShowPlan::new(&d);
    assert_eq!(plan.slide(0).expect("a slide").recorded, vec![1500, 3500]);
    let start = plan.start();
    assert_eq!(step_of(&after(&plan, &start, 1499)), (0, 1499));
    assert_eq!(step_of(&after(&plan, &start, 1500)), (1, 0));
    assert_eq!(step_of(&after(&plan, &start, 2000)), (1, 500));
    // One long elapse passes both records, the second step starting at its own time.
    assert_eq!(step_of(&after(&plan, &start, 3600)), (2, 100));
    // The same time in small elapses lands on the same place.
    let mut at = start.clone();
    for _ in 0..36 {
        at = after(&plan, &at, 100);
    }
    assert_eq!(step_of(&at), (2, 100));
}

#[test]
fn recorded_times_count_from_the_end_of_the_transition() {
    // The movie started the steps of `|1|1.5` 1.0 s and 2.5 s after the 1 s fade into the
    // slide ended.
    let d = tagged("|1|1.5", 2, FADE);
    let plan = ShowPlan::new(&d);
    let entering = Position::Transition {
        slide: 0,
        from: None,
        t: 0,
    };
    assert_eq!(step_of(&after(&plan, &entering, 1999)), (0, 999));
    assert_eq!(step_of(&after(&plan, &entering, 2000)), (1, 0));
    assert_eq!(step_of(&after(&plan, &entering, 3500)), (2, 0));
}

#[test]
fn steps_past_the_records_wait_and_records_past_the_steps_are_not_played() {
    // Three steps, two records: the third step is not started by time.
    let d = tagged("|1|1", 3, CUT);
    let plan = ShowPlan::new(&d);
    let start = plan.start();
    assert_eq!(step_of(&after(&plan, &start, 2000)), (2, 0));
    assert_eq!(step_of(&after(&plan, &start, 5000)), (2, 3000));
    // One step, three records: the records after the first play nothing.
    let d = tagged("|1|1|1", 1, CUT);
    let plan = ShowPlan::new(&d);
    let start = plan.start();
    assert_eq!(step_of(&after(&plan, &start, 2500)), (1, 1500));
    assert!(plan.slide(0).expect("a slide").unplayed.is_empty());
}

#[test]
fn a_click_before_a_record_moves_on_and_the_record_starts_the_next_step() {
    let d = tagged("|1.5|2", 2, CUT);
    let plan = ShowPlan::new(&d);
    let clicked = plan.next(&after(&plan, &plan.start(), 500), Input::Click);
    assert_eq!(step_of(&clicked), (1, 0));
    // The first record has passed by the time 1.5 s are reached: the next record is 3.5 s.
    assert_eq!(step_of(&after(&plan, &clicked, 1000)), (1, 1000));
    assert_eq!(step_of(&after(&plan, &clicked, 3000)), (2, 0));
}

#[test]
fn the_next_change_is_the_next_record() {
    let d = tagged("|1.5|2", 2, CUT);
    let plan = ShowPlan::new(&d);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let wakes = |at: &Position| plan.wake(at, &Route::new(), &tl);
    assert_eq!(wakes(&plan.start()), NextChange::At(1500));
    let settled = after(&plan, &plan.start(), 2600);
    assert_eq!(step_of(&settled), (1, 1100));
    assert_eq!(wakes(&settled), NextChange::At(2000));
}

#[test]
fn a_show_without_timings_ignores_the_records() {
    let mut d = tagged("|1.5|2", 2, CUT);
    let mut props = d.presentation_properties.clone().unwrap_or_default();
    let mut show = props.show_pr.as_deref().cloned().unwrap_or_default();
    show.use_timings = Some(false);
    props.show_pr = Some(Box::new(show));
    d.presentation_properties = Some(props);
    let plan = ShowPlan::new(&d);
    assert_eq!(step_of(&after(&plan, &plan.start(), 10_000)), (0, 10_000));
}

#[test]
fn a_value_that_is_not_seconds_is_reported_and_not_played() {
    let d = tagged("|1.5|soon", 2, CUT);
    let plan = ShowPlan::new(&d);
    let s = plan.slide(0).expect("a slide");
    assert!(s.recorded.is_empty());
    assert_eq!(s.unplayed.len(), 1, "{:?}", s.unplayed);
    assert_eq!(step_of(&after(&plan, &plan.start(), 10_000)), (0, 10_000));
}

#[test]
fn an_edit_to_the_tag_is_read_again_for_its_slide() {
    let mut d = tagged("|1.5|2", 2, CUT);
    let mut plan = ShowPlan::new(&d);
    retag(&mut d, "|0.5");
    plan.update(&d, 0);
    assert_eq!(plan.slide(0).expect("a slide").recorded, vec![500]);
}

/// PowerPoint 16.114's movie of a deck narrated in its recording's form
/// (testing/powerpoint-probes/narration-write) draws neither narration's picture: a media node
/// with `showWhenStopped="0"` keeps its shape out of the show while its media does not play.
#[test]
fn a_narration_picture_is_not_drawn_in_the_show() {
    let audio = r#"<p:audio isNarration="1"><p:cMediaNode vol="80000" showWhenStopped="0"><p:cTn id="90" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="3"/></p:tgtEl></p:cMediaNode></p:audio>"#;
    let shown = r#"<p:audio><p:cMediaNode vol="80000"><p:cTn id="91" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"/></p:tgtEl></p:cMediaNode></p:audio>"#;
    let xml = two_boxes("", &timing(&[vec![fade(10, 2, 1000)]])).replace(
        "</p:seq></p:childTnLst>",
        &format!("</p:seq>{audio}{shown}</p:childTnLst>"),
    );
    let d = deck(&[xml]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let state = tl.state(&crate::At::step(0, 0));
    assert!(!state.shapes["3"].visible, "the narration's picture");
    assert!(
        state.shapes.get("2").is_some_and(|s| !s.visible),
        "the faded box starts hidden"
    );
    let after = tl.state(&crate::At::step(1, 1000));
    assert!(!after.shapes["3"].visible);
    assert!(
        after.shapes["2"].visible,
        "a sound that shows when stopped is drawn"
    );
}

/// `xml` (a `p:sld`) with the recorded event list `records` in its extension list.
pub(crate) fn with_events(xml: &str, records: &str) -> String {
    xml.replacen(
        "</p:sld>",
        &format!(
            r#"<p:extLst><p:ext uri="{{E180D4A7-C9FB-4DFB-919C-405C955672EB}}"><p14:showEvtLst xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main">{records}</p14:showEvtLst></p:ext></p:extLst></p:sld>"#
        ),
        1,
    )
}

/// A slide of `clicks` fades whose recorded event list holds `records`.
fn evented(records: &str, clicks: usize) -> Deck {
    let steps: Vec<Vec<String>> = (0..clicks)
        .map(|k| {
            let id = 10 * u32::try_from(k + 1).expect("few clicks");
            vec![fade(id, 2 + u32::try_from(k % 2).expect("0 or 1"), 1000)]
        })
        .collect();
    deck(&[with_events(&two_boxes(CUT, &timing(&steps)), records)])
}

#[test]
fn recorded_next_clicks_of_an_event_list_start_their_steps_at_their_times() {
    // The narration probe's movie faded the box in from 0.53 s for a click recorded at 500 ms,
    // written with or without a unit.
    for time in ["500", "0.5s"] {
        let d = evented(
            &format!(
                r#"<p14:nullEvt time="100" objId="1"/><p14:triggerEvt type="onNext" time="{time}" objId="2"/>"#
            ),
            1,
        );
        let plan = ShowPlan::new(&d);
        let summary = plan.slide(0).expect("a slide");
        assert_eq!(summary.recorded, vec![500], "{time}");
        assert!(summary.unplayed.is_empty(), "{:?}", summary.unplayed);
        let start = plan.start();
        assert_eq!(step_of(&after(&plan, &start, 499)), (0, 499));
        assert_eq!(step_of(&after(&plan, &start, 600)), (1, 100));
    }
}

#[test]
fn a_recorded_next_click_that_names_nothing_on_the_slide_starts_no_step() {
    // PowerPoint 16.114's movie placed the step as in a deck without records
    // (testing/powerpoint-probes/time-dials).
    let d = evented(
        r#"<p14:triggerEvt type="onNext" time="300" objId="77"/><p14:triggerEvt type="onNext" time="500" objId="2"/>"#,
        2,
    );
    let plan = ShowPlan::new(&d);
    let summary = plan.slide(0).expect("a slide");
    assert_eq!(summary.recorded, vec![500]);
    assert!(summary.unplayed.is_empty(), "{:?}", summary.unplayed);
}

#[test]
fn an_event_list_wins_over_a_timing_tag_and_a_record_that_is_no_input_is_reported() {
    let mut d = tagged("|1.5|2", 2, CUT);
    let slide = Arc::make_mut(&mut d.slides[0]);
    let xml = r#"<p14:triggerEvt type="onNext" time="700" objId="2"/><p14:triggerEvt type="onClick" time="900" objId="3"/><p14:triggerEvt type="onPrev" time="950" objId="2"/><p14:triggerEvt type="onBegin" time="960" objId="2"/><p14:playEvt time="1000" objId="4"/>"#;
    let events = evented(xml, 2);
    slide.slide.ext_lst = events.slides[0].slide.ext_lst.clone();
    let plan = ShowPlan::new(&d);
    let summary = plan.slide(0).expect("a slide");
    assert_eq!(summary.recorded, vec![700]);
    let inputs: Vec<(u32, Awaited)> = summary
        .records
        .iter()
        .map(|came| (came.at, came.what.clone()))
        .collect();
    assert_eq!(
        inputs,
        vec![
            (700, Awaited::Next),
            (900, Awaited::On(Fired::click("3"))),
            (950, Awaited::Previous),
        ]
    );
    let reported: Vec<&str> = summary.unplayed.iter().map(|u| u.what).collect();
    assert!(
        reported.iter().any(|w| w.contains("TIMING")),
        "{reported:?}"
    );
    assert!(
        reported.iter().any(|w| w.contains("no input of the show")),
        "{reported:?}"
    );
    assert!(
        !reported.iter().any(|w| w.contains("media event")),
        "a recorded media event is played: {reported:?}"
    );
    // Where the record steps back, a step may start twice: its media keeps its time on the slide.
    let media: Vec<(CallPlace, f64)> = summary
        .recorded_media
        .iter()
        .map(|call| (call.place, call.at))
        .collect();
    assert_eq!(media, vec![(CallPlace::Slide, 1000.0)]);
}

#[test]
fn a_rehearsal_leaves_the_recorded_times_aside_and_a_show_after_it_follows_them() {
    // 「예행 연습」 plays on clicks alone (PowerPoint 16.114: a rehearsal of a slide that held
    // `advTm` and `TIMING` stayed on its first step 21 s in).
    let d = tagged("|1.5|2", 2, CUT);
    let mut plan = ShowPlan::new(&d);
    assert!(plan.uses_timings());
    plan.set_timings_ignored(&d, true);
    assert!(!plan.uses_timings());
    let start = plan.start();
    assert_eq!(step_of(&after(&plan, &start, 7000)), (0, 7000));
    // A setting read again keeps the times aside.
    plan.set_hidden_shown(&d, true);
    assert!(!plan.uses_timings());
    assert_eq!(step_of(&after(&plan, &start, 7000)), (0, 7000));
    plan.set_timings_ignored(&d, false);
    assert!(plan.uses_timings());
    assert_eq!(step_of(&after(&plan, &start, 1500)), (1, 0));
}

#[test]
fn recorded_media_events_play_in_the_step_their_time_falls_in() {
    // PowerPoint 16.114's movie played a sound recorded as played at 1000 ms, paused at 2000,
    // resumed at 2500 and stopped at 3500 at those times
    // (testing/powerpoint-probes/recorded-triggers, media.py).
    let d = evented(
        r#"<p14:stopEvt time="300" objId="4"/><p14:triggerEvt type="onNext" time="700" objId="2"/><p14:playEvt time="1000" objId="4"/><p14:seekEvt time="1200" objId="4" seek="500"/><p14:pauseEvt time="2000" objId="4"/><p14:resumeEvt time="2500" objId="4"/>"#,
        1,
    );
    let mut plan = ShowPlan::new(&d);
    let summary = plan.slide(0).expect("a slide");
    assert!(summary.unplayed.is_empty(), "{:?}", summary.unplayed);
    let calls: Vec<(CallPlace, f64, &str, MediaCall)> = plan
        .recorded_media(0)
        .iter()
        .map(|c| (c.place, c.at, c.spid.as_str(), c.call.clone()))
        .collect();
    assert_eq!(
        calls,
        vec![
            (CallPlace::Step(0), 300.0, "4", MediaCall::End),
            (CallPlace::Step(1), 300.0, "4", MediaCall::PlayFrom(0.0)),
            (CallPlace::Step(1), 500.0, "4", MediaCall::Seek(500.0)),
            (CallPlace::Step(1), 1300.0, "4", MediaCall::Pause),
            (CallPlace::Step(1), 1800.0, "4", MediaCall::Resume),
        ]
    );
    plan.set_timings_ignored(&d, true);
    assert!(plan.recorded_media(0).is_empty(), "times left aside");
}

#[test]
fn a_media_event_after_a_click_past_the_last_step_stays_in_the_last_step() {
    let d = evented(
        r#"<p14:triggerEvt type="onNext" time="700" objId="2"/><p14:triggerEvt type="onNext" time="900" objId="2"/><p14:playEvt time="1000" objId="4"/>"#,
        1,
    );
    let plan = ShowPlan::new(&d);
    let calls: Vec<(CallPlace, f64, MediaCall)> = plan
        .recorded_media(0)
        .iter()
        .map(|c| (c.place, c.at, c.call.clone()))
        .collect();
    assert_eq!(
        calls,
        vec![(CallPlace::Step(1), 300.0, MediaCall::PlayFrom(0.0))],
        "the second click starts no step: the event plays in step 1, 300 ms after the first"
    );
}
