//! What a show and the timeline its slide is drawn from read of a slide as things come on it, which is
//! read once for both ([`crate::ShowPlan::timeline`]).

use std::sync::Arc;

use typecore_ooxml::read_fragment;
use typeslides_model::schema::p;

use crate::slide_timing::AtCourse;
use crate::stage_tests::{NEXT, ON_CLICK, Tree, WITH_SLIDE, dials, on};
use crate::tests::{deck, two_boxes};
use crate::timeline::Timeline;
use crate::{At, Input, Route, ShowPlan, SlideTimeline, Timelines};

/// A slide whose effect in step 0 ends with the show's next click and whose steps after it turn a dial
/// each, one of them changing a colour of the theme as well.
fn waiting() -> String {
    let tree = Tree::default();
    let coloured = r#"<p:animClr clrSpc="rgb"><p:cBhvr><p:cTn id="900" dur="500" fill="hold"/><p:tgtEl><p:spTgt spid="4"/></p:tgtEl><p:attrNameLst><p:attrName>fillcolor</p:attrName></p:attrNameLst></p:cBhvr><p:to><a:schemeClr val="accent2"/></p:to></p:animClr>"#;
    let steps = [
        tree.step(WITH_SLIDE, &tree.turn(2, 6000, "", NEXT)),
        tree.step(ON_CLICK, &(tree.turn(3, 1000, "", "") + coloured)),
        tree.step(ON_CLICK, &tree.turn(5, 1000, "", &on("onClick", 6, 0))),
    ];
    dials(&steps.concat(), "")
}

/// The timeline the show `plan` reads of its first slide at `at`.
fn of_show(plan: &ShowPlan, at: &At) -> Arc<Timeline> {
    let summary = plan.slide(0).expect("the slide is summed up");
    let (read, _) = summary.read(at.course.as_ref().expect("a course"));
    match read {
        Some(AtCourse::Read(read)) => read,
        _ => panic!("the slide waits for something"),
    }
}

/// The timeline `timeline` is drawn from at `at`.
fn drawn(timeline: &SlideTimeline, at: &At) -> Arc<Timeline> {
    match timeline.timing.at(at.course.as_ref()) {
        AtCourse::Read(read) => read,
        AtCourse::Rest(_) => panic!("the slide waits for something"),
    }
}

/// Every reading of the slide met so far, each once.
#[derive(Default)]
struct Readings(Vec<Arc<Timeline>>);

impl Readings {
    fn met(&mut self, read: Arc<Timeline>) {
        if !self.0.iter().any(|known| Arc::ptr_eq(known, &read)) {
            self.0.push(read);
        }
    }
}

#[test]
fn a_frame_reads_the_slide_once_where_something_came_and_not_at_all_where_nothing_did() {
    let deck = deck(&[waiting()]);
    let plan = ShowPlan::new(&deck);
    let mut held = Timelines::new();
    let (mut route, mut at) = (Route::new(), plan.start());
    let mut readings = Readings::default();
    let mut counts = Vec::new();
    for input in [
        Input::Elapsed(300),
        Input::Elapsed(16),
        Input::Click,
        Input::Elapsed(16),
        Input::Elapsed(400),
        Input::Click,
        Input::Elapsed(16),
    ] {
        let before = readings.0.len();
        at = plan.next_routed(&at, &mut route, input);
        let place = route.at(&at).expect("a slide is shown");
        let timeline = held.planned(&deck, &plan, 0).expect("the slide reads");
        readings.met(drawn(&timeline, &place));
        // The show looks at what the next input would bring, off copies of its route.
        for ahead in [Input::Click, Input::Back] {
            plan.next_routed(&at, &mut route.clone(), ahead);
        }
        readings.met(of_show(&plan, &place));
        readings.met(drawn(&timeline, &place));
        counts.push(readings.0.len() - before);
    }
    assert_eq!(counts, [1, 0, 1, 0, 0, 1, 0]);
}

#[test]
fn a_timeline_of_a_show_is_the_one_read_alone_also_after_an_edit() {
    let mut deck = deck(&[waiting(), two_boxes("", ""), waiting()]);
    let mut plan = ShowPlan::new(&deck);
    let mut held = Timelines::new();
    for index in 0..3 {
        let read = SlideTimeline::read(&deck, index).expect("the slide reads");
        let planned = held.planned(&deck, &plan, index);
        assert_eq!(*planned.expect("the slide reads"), read);
    }
    let edited = waiting().replace(r#"dur="1000""#, r#"dur="700""#);
    Arc::make_mut(&mut deck.slides[2]).slide =
        read_fragment::<p::Slide>(edited.as_bytes()).expect("the slide reads");
    plan.update(&deck, 2);
    held.invalidate(&deck.slides[2].key);
    let planned = held.planned(&deck, &plan, 2).expect("the slide reads");
    let read = SlideTimeline::read(&deck, 2).expect("the slide reads");
    assert_eq!(*planned, read);
    assert_eq!(planned.step_end(1), Some(700));
    assert_eq!(plan, ShowPlan::new(&deck));
}
