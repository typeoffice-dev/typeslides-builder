//! Containers of many children that a click starts again: the work grows with the number of children, not
//! with its square.

use std::sync::Arc;
use std::time::{Duration, Instant};

use typeslides_model::schema::p;

use crate::course::{Awaited, Came, Course};
use crate::stage_tests::{NOW, Tree, WITH_SLIDE, after, dials, on};
use crate::tests::deck;
use crate::{At, Fired, SlideTimeline, TriggerEvent};

/// The common time node of `node`, a container or a turn.
fn time_node(node: &mut p::TimeNodeListChoiceChoice) -> &mut p::TLCommonTimeNodeData {
    use p::TimeNodeListChoiceChoice as N;
    match node {
        N::Par(n) => n.c_tn.as_deref_mut(),
        N::Excl(n) => n.c_tn.as_deref_mut(),
        N::AnimRot(n) => n.c_bhvr.as_deref_mut().and_then(|b| b.c_tn.as_deref_mut()),
        _ => None,
    }
    .expect("a node with a time")
}

fn children(node: &mut p::TimeNodeListChoiceChoice) -> &mut Vec<p::TimeNodeListChoiceChoice> {
    let list = time_node(node).child_tn_lst.as_deref_mut();
    &mut list.expect("a container with children").choice
}

/// Gives `node` and every node in it an id of its own.
fn number(node: &mut p::TimeNodeListChoiceChoice, next: &mut i64) {
    let ctn = time_node(node);
    ctn.id = Some(*next);
    *next += 1;
    if let Some(list) = ctn.child_tn_lst.as_deref_mut() {
        for child in &mut list.choice {
            number(child, next);
        }
    }
}

/// The timeline of a slide with a `kind` of `count` children beside the main sequence, `inside` another
/// container or not. Each turns a dial for `ms`, the first the dial 2 and every other one the dial 3, 2 ms
/// after the one before it, and again with a click on the shape 6. The children are made in the model:
/// reading so large a file takes longer than what is measured.
fn wide(kind: &str, inside: bool, count: u32, ms: u32) -> SlideTimeline {
    let tree = Tree::default();
    let start = after(0) + &on("onClick", 6, 0);
    let child = |spid| tree.node("par", &start, "", "", &tree.turn(spid, ms, "", ""));
    let mut held = tree.node(kind, NOW, "", "", &(child(2) + &child(3)));
    if inside {
        held = tree.node("par", NOW, "", "", &held);
    }
    let step = tree.step(WITH_SLIDE, &tree.turn(4, 1000, "", ""));
    let mut deck = deck(&[dials(&step, &held)]);
    let slide = Arc::make_mut(&mut deck.slides[0]);
    let timing = slide.slide.timing.as_deref_mut().expect("a timing");
    let roots = timing.tn_lst.as_deref_mut().expect("a time node");
    let mut node = children(&mut roots.choice[0])
        .last_mut()
        .expect("the group");
    if inside {
        node = &mut children(node)[0];
    }
    let group = children(node);
    let second = group[1].clone();
    group.resize(count as usize, second);
    let mut next = 1_000_000;
    for (child, begins) in group.iter_mut().zip((0..).step_by(2)) {
        number(child, &mut next);
        let conds = time_node(child).st_cond_lst.as_deref_mut();
        conds.expect("its conditions").cond[0].delay = Some(p::TLTime::Integer(begins));
    }
    SlideTimeline::read(&deck, 0).expect("the slide reads")
}

/// The angle of the dial 2 `since` ms after a click on the shape 6 that came `came` ms into the slide,
/// and how long reading the timeline with that click took.
fn clicked(timeline: &SlideTimeline, came: u32, since: u32) -> (f64, Duration) {
    let mut course = Course::standing(0, came + since, came + since);
    let what = Awaited::On(Fired {
        spid: "6".to_owned(),
        event: TriggerEvent::Click,
    });
    course.events = vec![Came { at: came, what }];
    let from = Instant::now();
    let read = timeline.timing.at(Some(&course));
    let took = from.elapsed();
    drop(read);
    let at = At {
        course: Some(course),
        ..At::step(0, came + since)
    };
    let state = timeline.state(&at);
    ((state.shapes["2"].rot * 1e6).round() / 1e6, took)
}

/// A click on 20000 and on 60000 children of a `kind` that turn for `ms`, all of which have started: the
/// dial 2 stands at `angle` 10 ms after it.
fn grows_with_its_children(kind: &str, inside: bool, ms: u32, angle: f64) {
    let shows = [20_000, 60_000].map(|count| (count, wide(kind, inside, count, ms)));
    // Three times the children take three times as long; going through all of them for each would take
    // nine times. The machine may be busy, so one round of several is enough.
    let mut rounds = Vec::new();
    for round in 0..5 {
        let [few, many] = shows.each_ref().map(|(count, timeline)| {
            let (stands, took) = clicked(timeline, 2 * count + 10 + round, 10);
            assert_eq!(stands, angle, "{count}");
            took
        });
        rounds.push([few, many]);
        if many < few * 6 {
            println!("{kind}, inside {inside}, {ms} ms: {rounds:?}");
            return;
        }
    }
    panic!("{rounds:?}");
}

#[test]
fn a_click_on_many_children_that_are_over_grows_with_their_number() {
    grows_with_its_children("par", false, 1, 0.05);
}

#[test]
fn a_click_on_many_children_of_an_inner_container_that_are_over_grows_with_their_number() {
    grows_with_its_children("par", true, 1, 0.05);
}

#[test]
fn a_click_on_many_children_that_play_grows_with_their_number() {
    grows_with_its_children("par", false, 600_000, 0.5);
}

#[test]
fn a_click_on_many_children_of_an_inner_container_that_play_grows_with_their_number() {
    grows_with_its_children("par", true, 600_000, 0.5);
}

#[test]
fn a_click_on_many_children_of_an_exclusive_group_that_are_over_grows_with_their_number() {
    grows_with_its_children("excl", false, 1, 0.05);
    grows_with_its_children("excl", true, 1, 0.05);
}

/// The second child stops the first when it starts, and again when the click has started both.
#[test]
fn a_click_on_many_children_of_an_exclusive_group_grows_with_their_number() {
    grows_with_its_children("excl", false, 600_000, 0.0);
    grows_with_its_children("excl", true, 600_000, 0.0);
}
