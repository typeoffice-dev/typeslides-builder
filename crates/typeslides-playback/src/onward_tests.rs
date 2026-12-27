//! A sequence inside an effect whose later steps wait for a click, as PowerPoint 16.114 played it
//! (`testing/powerpoint-probes/time-dials`, 「Waiting inside a step」): dials turn 50 degrees a
//! second.

use crate::course::{Awaited, Came, Course};
use crate::stage_tests::{
    NEXT, NOW, ON_CLICK, PREVIOUS, Running, Tree, WITH_SLIDE, after, dials, on, running,
};
use crate::tests::deck;
use crate::{Heard, Input, SlideTimeline};

/// What PowerPoint writes on a sequence.
const SEEKS: &str = r#" concurrent="1" nextAc="seek""#;

/// The sequence of `steps`, `moved` written after them.
fn sequence(tree: &Tree, steps: &str, moved: &str) -> String {
    let sequence = tree.node("seq", NOW, "", "", steps);
    let open = sequence
        .strip_suffix("</p:seq>")
        .expect("a sequence ends with its tag");
    let open = open.replacen("<p:seq>", &format!("<p:seq{SEEKS}>"), 1);
    format!("{open}{moved}</p:seq>")
}

/// The effect `turn` holding `sequence` beside its turn.
fn beside(turn: &str, sequence: &str) -> String {
    turn.replacen("</p:animRot>", &format!("</p:animRot>{sequence}"), 1)
}

/// An effect turning the dial 4 for `beside` ms that also holds a sequence turning the dials 2, 3
/// and 5 for a second each, the last two waiting to be moved on to; `moved` is written after them.
fn holding(tree: &Tree, beside: u32, moved: &str) -> String {
    let waits = |spid| tree.turn(spid, 1000, "", "").replacen(NOW, ON_CLICK, 1);
    let steps = tree.turn(2, 1000, "", "") + &waits(3) + &waits(5);
    let sequence = sequence(tree, &steps, moved);
    self::beside(&tree.turn(4, beside, "", ""), &sequence)
}

fn onward(conds: &str) -> String {
    format!("<p:nextCondLst>{conds}</p:nextCondLst>")
}

/// A show whose first step, started by `start`, holds the sequence and whose second turns the dial 6.
fn steps(start: &str, beside: u32, moved: &str) -> String {
    let tree = Tree::default();
    tree.step(start, &holding(&tree, beside, moved))
        + &tree.step(ON_CLICK, &tree.turn(6, 1000, "", ""))
}

/// What moves a sequence on with the show's next click and back with a step back.
fn on_and_back() -> String {
    format!("<p:prevCondLst>{PREVIOUS}</p:prevCondLst>{}", onward(NEXT))
}

fn show(beside: u32, moved: &str) -> Running {
    running(&steps(WITH_SLIDE, beside, moved), "")
}

const DIALS: [u32; 5] = [2, 3, 5, 4, 6];

#[test]
fn a_click_moves_a_sequence_inside_a_step_and_the_main_one_on() {
    let mut show = show(6000, &onward(NEXT));
    show.wait(500);
    assert_eq!(show.angles(DIALS), [25.0, 0.0, 0.0, 25.0, 0.0]);
    show.wait(1500);
    show.click();
    show.wait(500);
    // The step that still has one waiting plays on beside the next.
    assert_eq!(show.angles(DIALS), [50.0, 25.0, 0.0, 125.0, 25.0]);
    show.wait(1000);
    // The main sequence has no step left, the one inside its first step has.
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 25.0, 200.0, 50.0]);
    show.wait(4000);
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 50.0, 300.0, 50.0]);
}

#[test]
fn a_sequence_moves_on_after_everything_beside_it_is_over() {
    let mut show = show(500, &onward(NEXT));
    show.wait(2000);
    assert_eq!(show.angles(DIALS), [50.0, 0.0, 0.0, 25.0, 0.0]);
    show.click();
    show.wait(1500);
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 25.0, 25.0, 50.0]);
}

#[test]
fn a_click_on_the_shape_a_sequence_waits_for_moves_it_alone() {
    let mut show = show(6000, &onward(&on("onClick", 7, 0)));
    show.wait(2000);
    assert_eq!(show.press(7), Heard::Noted);
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 25.0, 0.0, 125.0, 0.0]);
    show.wait(1000);
    assert_eq!(show.press(7), Heard::Noted);
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 25.0, 200.0, 0.0]);
}

#[test]
fn a_sequence_nothing_moves_on_stays_in_its_first_step() {
    let mut show = show(6000, "");
    show.wait(2000);
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 0.0, 0.0, 125.0, 25.0]);
    show.click();
    show.wait(4500);
    assert_eq!(show.angles(DIALS), [50.0, 0.0, 0.0, 300.0, 50.0]);
}

#[test]
fn a_click_takes_the_step_a_sequence_stands_in_to_its_end() {
    let mut show = show(6000, &onward(NEXT));
    show.wait(500);
    show.click();
    show.wait(250);
    assert_eq!(show.angles(DIALS), [50.0, 12.5, 0.0, 37.5, 12.5]);
    show.wait(2750);
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 25.0, 200.0, 50.0]);
}

/// `p:seq@concurrent` alone plays the step it leaves on, neither attribute stops it there.
#[test]
fn a_sequence_leaves_a_step_as_its_attributes_say() {
    for (attrs, left) in [(r#" concurrent="1""#, 37.5), ("", 25.0)] {
        let steps = steps(WITH_SLIDE, 6000, &onward(NEXT)).replacen(
            &format!("<p:seq{SEEKS}>"),
            &format!("<p:seq{attrs}>"),
            1,
        );
        let mut show = running(&steps, "");
        show.wait(500);
        show.click();
        show.wait(250);
        assert_eq!(show.angles([2, 3]), [left, 12.5], "{attrs}");
    }
}

#[test]
fn a_step_back_takes_the_step_a_sequence_stands_in_away_and_a_click_plays_it_again() {
    let mut show = show(6000, &on_and_back());
    show.wait(2000);
    show.click();
    show.wait(1500);
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 0.0, 175.0, 50.0]);
    show.input(Input::Back);
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 0.0, 0.0, 200.0, 0.0]);
    show.wait(1000);
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 25.0, 0.0, 275.0, 25.0]);
}

#[test]
fn a_first_step_that_waits_starts_with_the_first_click() {
    let steps = steps(WITH_SLIDE, 6000, &onward(NEXT));
    let sequence = steps.find("<p:seq").expect("the sequence");
    let (before, after) = steps.split_at(sequence);
    let own = after.find("<p:par>").expect("its first step");
    let first = after[own..].replacen(NOW, ON_CLICK, 1);
    let mut show = running(&format!("{before}{}{first}", &after[..own]), "");
    show.wait(2000);
    assert_eq!(show.angles(DIALS), [0.0, 0.0, 0.0, 100.0, 0.0]);
    show.click();
    show.wait(1500);
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 25.0, 0.0, 200.0, 50.0]);
}

#[test]
fn the_click_that_starts_a_step_does_not_move_the_sequence_inside_it() {
    let mut show = running(&steps(ON_CLICK, 6000, &onward(NEXT)), "");
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [25.0, 0.0, 0.0, 25.0, 0.0]);
    show.wait(1000);
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 25.0, 0.0, 100.0, 25.0]);
}

#[test]
fn a_click_after_the_last_step_of_a_sequence_takes_the_step_that_holds_it_to_its_end() {
    let tree = Tree::default();
    let main = tree.step(WITH_SLIDE, &tree.turn(6, 1000, "", ""))
        + &tree.step(ON_CLICK, &holding(&tree, 6000, &onward(NEXT)));
    let mut show = running(&main, "");
    show.wait(1000);
    show.click();
    show.wait(1000);
    show.click();
    show.wait(1500);
    show.click();
    show.wait(1400);
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 50.0, 195.0, 50.0]);
    show.click();
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 50.0, 300.0, 50.0]);
}

#[test]
fn a_sequence_inside_a_trigger_sequence_moves_on_with_the_shows_clicks() {
    let tree = Tree::default();
    let held = tree.step(NOW, &holding(&tree, 6000, &onward(NEXT)));
    let main = tree.step(ON_CLICK, &tree.turn(6, 1000, "", ""));
    let mut show = running(&main, &tree.trigger(7, "", &held));
    show.wait(1000);
    show.press(7);
    show.wait(1500);
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 25.0, 0.0, 100.0, 25.0]);
    show.wait(1000);
    show.click();
    show.wait(500);
    assert_eq!(show.angles(DIALS), [50.0, 50.0, 25.0, 175.0, 50.0]);
}

#[test]
fn a_shape_a_waiting_step_brings_in_is_hidden_until_then() {
    let waiting = format!(
        r#"presetClass="emph" presetSubtype="0" nodeType="withEffect" fill="hold"><p:stCondLst>{ON_CLICK}"#
    );
    for moved in [onward(NEXT), String::new()] {
        let steps = steps(WITH_SLIDE, 6000, &moved);
        assert_eq!(steps.matches(&waiting).count(), 2);
        let entering = steps.replacen(&waiting, &waiting.replacen("emph", "entr", 1), 1);
        let show = running(&entering, "");
        let hidden: Vec<_> = show.timeline.timing.timeline.entering.iter().collect();
        assert_eq!(hidden, ["3"], "{moved}");
    }
}

#[test]
fn a_sequence_moved_on_by_no_event_is_reported() {
    let slide = dials(&steps(WITH_SLIDE, 6000, &onward(NOW)), "");
    let timeline = SlideTimeline::read(&deck(&[slide]), 0).expect("the slide reads");
    let unplayed: Vec<_> = timeline.unplayed().iter().map(|u| u.what).collect();
    assert_eq!(
        unplayed,
        ["a p:seq inside a group moved on by something other than an event"]
    );
}

#[test]
fn a_sequence_of_many_steps_plays_those_the_clicks_have_come_to() {
    let tree = Tree::default();
    let waits: String = (0..5000)
        .map(|_| tree.turn(3, 10, "", "").replacen(NOW, ON_CLICK, 1))
        .collect();
    let steps = tree.turn(2, 10, "", "") + &waits;
    let sequence = sequence(&tree, &steps, &onward(NEXT));
    let held = beside(&tree.turn(4, 100, "", ""), &sequence);
    let mut show = running(&tree.step(WITH_SLIDE, &held), "");
    show.wait(20);
    for _ in 0..3 {
        show.click();
        show.wait(20);
    }
    let place = show.place();
    let read = show.timeline.timing.at(place.course.as_ref());
    assert_eq!(read.steps[0].behaviours.len(), 5);
}

/// A slide in its first step, on which the show moved on and back `times` times and then on `last`
/// times, `apart` ms between any two.
fn moved_often(times: u32, last: u32, apart: u32) -> Course {
    let both = [Awaited::Next, Awaited::Previous];
    let moves = (0..times).flat_map(|_| both.clone());
    let mut course = Course::standing(0, 100_000, 100_000);
    course.events = (1..)
        .zip(moves.chain((0..last).map(|_| Awaited::Next)))
        .map(|(k, what)| Came {
            at: k * apart,
            what,
        })
        .collect();
    course
}

const TOO_OFTEN: &str = "effects started more often than a slide plays them";

/// How many behaviours the first step of `show` plays with `course` come on it, and what it reports.
fn plays(show: &Running, course: &Course) -> (usize, Vec<&'static str>) {
    let read = show.timeline.timing.at(Some(course));
    let unplayed = read.unplayed.iter().map(|u| u.what).collect();
    (read.steps[0].behaviours.len(), unplayed)
}

#[test]
fn a_sequence_moved_on_and_back_often_plays_all_its_steps() {
    let waits = |spid, tree: &Tree| tree.turn(spid, 10, "", "").replacen(NOW, ON_CLICK, 1);
    let timed = |spid, tree: &Tree| tree.turn(spid, 10, "", "").replacen(NOW, &after(900), 1);
    // A last step that waits as well, and one that starts by itself long after the one before it.
    for last in [&waits as &dyn Fn(u32, &Tree) -> String, &timed] {
        let tree = Tree::default();
        let steps = tree.turn(2, 10, "", "") + &waits(3, &tree) + &last(5, &tree);
        let sequence = sequence(&tree, &steps, &on_and_back());
        let held = beside(&tree.turn(4, 6000, "", ""), &sequence);
        let show = running(&tree.step(WITH_SLIDE, &held), "");
        let (played, unplayed) = plays(&show, &moved_often(500, 2, 20));
        assert_eq!((played, unplayed), (4, vec![]));
    }
}

/// An effect that holds a sequence whose second step waits and holds the next of `levels` such
/// effects, and whose third starts by itself an hour later.
fn nested(tree: &Tree, levels: u32) -> String {
    let inner = match levels {
        0 => String::new(),
        _ => nested(tree, levels - 1),
    };
    let waiting = beside(&tree.turn(3, 10, "", ""), &inner).replacen(NOW, ON_CLICK, 1);
    let late = tree.turn(5, 10, "", "").replacen(NOW, &after(3_600_000), 1);
    let steps = tree.turn(2, 10, "", "") + &waiting + &late;
    let sequence = sequence(tree, &steps, &on_and_back());
    beside(&tree.turn(4, 10, "", ""), &sequence)
}

#[test]
fn sequences_inside_one_another_moved_on_and_back_often_are_read_a_bounded_number_of_times() {
    let tree = Tree::default();
    let show = running(&tree.step(WITH_SLIDE, &nested(&tree, 4)), "");
    let (played, unplayed) = plays(&show, &moved_often(40, 1, 20));
    // What was read until then stays: the outermost effect and the first step of its sequence.
    assert!(played >= 2, "{played}");
    assert_eq!(unplayed, [TOO_OFTEN]);
    // Moved a few times they are read whole.
    let (_, unplayed) = plays(&show, &moved_often(3, 1, 20));
    assert!(unplayed.is_empty(), "{unplayed:?}");
}
