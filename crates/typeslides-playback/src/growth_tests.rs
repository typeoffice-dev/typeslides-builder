//! Slides on which many things wait for many others: the work grows with their number, not with its
//! square.

use std::time::{Duration, Instant};

use crate::SlideTimeline;
use crate::stage_tests::{NOW, Tree, WITH_SLIDE, dials, on};
use crate::tests::deck;

/// Measures something and three times as much of it in several rounds: it takes three times as long,
/// where work that grows with the square takes nine times. The machine may be busy, so one round is
/// enough.
pub(crate) fn grows_with_its_size(mut measure: impl FnMut(u32) -> [Duration; 2]) {
    let mut rounds = Vec::new();
    for round in 0..5 {
        let [few, many] = measure(round);
        rounds.push([few, many]);
        if many < few * 5 {
            return;
        }
    }
    panic!("{rounds:?}");
}

/// Reads the slides `slide` makes of 2000 and of 6000 things.
fn reading_grows_with(slide: impl Fn(u32) -> String) {
    let decks = [2000, 6000].map(|count| deck(&[slide(count)]));
    grows_with_its_size(|_| {
        decks.each_ref().map(|deck| {
            let from = Instant::now();
            let read = SlideTimeline::read(deck, 0).expect("the slide reads");
            let took = from.elapsed();
            assert!(read.unplayed().is_empty());
            took
        })
    });
}

#[test]
fn nodes_that_wait_for_the_sounds_to_stop_do_not_each_go_through_the_effects_that_stop_them() {
    let stopped = r#"<p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>"#;
    let stops = r#"<p:cmd type="evt" cmd="onstopaudio"><p:cBhvr><p:cTn dur="1" fill="hold"/><p:tgtEl><p:sldTgt/></p:tgtEl></p:cBhvr></p:cmd>"#;
    reading_grows_with(|count| {
        let tree = Tree::default();
        let step = tree.step(WITH_SLIDE, &tree.turn(4, 1000, "", ""));
        let beside: String = (0..count)
            .map(|_| {
                tree.node("par", NOW, "", "", stops)
                    + &tree.node("par", stopped, "", "", &tree.turn(3, 1, "", ""))
            })
            .collect();
        dials(&step, &beside)
    });
}

#[test]
fn trigger_sequences_that_never_start_do_not_each_go_through_what_the_slide_waits_for() {
    reading_grows_with(|count| {
        let tree = Tree::default();
        let waiting: String = (0..count)
            .map(|k| {
                let clicked = on("onClick", 1000 + k, 0);
                tree.turn(2, 1, "", "").replacen(NOW, &clicked, 1)
            })
            .collect();
        let (click, end) = (on("onClick", 7, 0), on("onEnd", 7, 0));
        let never: String = (0..count)
            .map(|_| {
                let steps = tree.step(NOW, &tree.turn(3, 1, "", ""));
                tree.trigger(7, "", &steps).replacen(&click, &end, 1)
            })
            .collect();
        dials(&tree.step(WITH_SLIDE, &waiting), &never)
    });
}
