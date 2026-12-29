//! Effects that wait for one another over many steps (`docs/design/playback.md`, 「슬라이드에서 일어난 일」):
//! each starts at its time however many there are before it, and following them ends.

use std::time::Instant;

use crate::growth_tests::{grows_with_its_size, starts};
use crate::stage_tests::{NOW, Running, Tree, WITH_SLIDE, after, dials, of_node};
use crate::tests::deck;
use crate::{SlideTimeline, Unplayed};

/// The report of effects whose times a slide is not read often enough for.
const NOT_FOLLOWED: &str =
    "effects that wait for one another, timed as the last reading of the slide found them";

/// The id of the effect `turn`.
fn id_of(turn: &str) -> u32 {
    let id = turn.split('"').nth(1).and_then(|id| id.parse().ok());
    id.expect("the effect's id")
}

/// `count` steps after one of 10 ms that starts with the slide. Each starts by itself as the step before
/// it ends, and its effect of 10 ms starts 5 ms after the effect of that step has ended.
pub(crate) fn chain(count: u32) -> String {
    let tree = Tree::default();
    let first = tree.turn(3, 10, "", "");
    let mut before = id_of(&first);
    let mut steps = tree.step(WITH_SLIDE, &first);
    for _ in 0..count {
        let turn = tree.turn(3, 10, "", "");
        let start = of_node("end", before, 5);
        before = id_of(&turn);
        steps += &tree.step(&after(0), &turn.replacen(NOW, &start, 1));
    }
    dials(&steps, "")
}

/// `count` effects of 10 ms, by turns beside the main sequence and in its first step, which is read
/// before what plays beside it. Each starts 5 ms after the one before it has ended, and so does an effect
/// after them that turns the dial 5 for a second. `first` starts the first.
pub(crate) fn woven(count: u32, first: impl Fn(u32) -> String) -> String {
    let tree = Tree::default();
    let mut turns: Vec<String> = (0..count).map(|_| tree.turn(3, 10, "", "")).collect();
    turns.push(tree.turn(5, 1000, "", ""));
    let ids: Vec<u32> = turns.iter().map(|turn| id_of(turn)).collect();
    let starts = ids.iter().map(|id| of_node("end", *id, 5));
    let starts = std::iter::once(first(ids[ids.len() - 2])).chain(starts);
    let [mut step, mut beside] = [String::new(), String::new()];
    for (nth, (turn, start)) in turns.iter().zip(starts).enumerate() {
        let holds = if nth % 2 == 0 { &mut beside } else { &mut step };
        *holds += &turn.replacen(NOW, &start, 1);
    }
    dials(&tree.step(WITH_SLIDE, &step), &beside)
}

fn said(unplayed: &[Unplayed]) -> Vec<&'static str> {
    unplayed.iter().map(|unplayed| unplayed.what).collect()
}

/// What the slide `show` stands on leaves out at the position it stands at.
fn left_out(show: &Running) -> Vec<&'static str> {
    said(
        &show
            .timeline
            .timing
            .at(show.place().course.as_ref())
            .unplayed,
    )
}

#[test]
fn every_step_of_a_chain_starts_at_its_time_whatever_its_length() {
    for count in [1, 9, 40] {
        let deck = deck(&[chain(count)]);
        let mut show = Running::on(&deck);
        show.wait(10 + 15 * count);
        let after_first = (0..count).map(|nth| Some(i64::from(10 + 15 * nth)));
        let expected: Vec<_> = std::iter::once(Some(0)).chain(after_first).collect();
        assert_eq!(starts(&show), expected, "{count} steps in one go");
        assert_eq!(left_out(&show), [""; 0], "{count} steps");
        let mut slowly = Running::on(&deck);
        for _ in 0..10 + 15 * count {
            slowly.wait(1);
        }
        assert_eq!(slowly.place(), show.place(), "{count} steps one by one");
    }
}

#[test]
fn effects_that_wait_for_ones_read_after_them_start_at_their_times() {
    for count in [9, 40] {
        let mut show = Running::on(&deck(&[woven(count, |_| NOW.to_owned())]));
        show.wait(15 * count - 1);
        assert_eq!(show.angles([5]), [0.0], "{count} effects");
        show.wait(201);
        assert_eq!(show.angles([5]), [10.0], "{count} effects");
        assert_eq!(left_out(&show), [""; 0], "{count} effects");
    }
}

#[test]
fn effects_that_wait_for_one_another_in_a_circle_end() {
    for count in [2, 9, 40] {
        // One that starts by itself as well goes round once.
        let either = |last| NOW.to_owned() + &of_node("end", last, 5);
        let mut show = Running::on(&deck(&[woven(count, either)]));
        show.wait(15 * count + 200);
        assert_eq!(show.angles([5]), [10.0], "{count} effects");
        assert_eq!(left_out(&show), [""; 0], "{count} effects");
        // One nothing else starts never does.
        let mut show = Running::on(&deck(&[woven(count, |last| of_node("end", last, 5))]));
        show.wait(15 * count + 200);
        assert_eq!(show.angles([3, 5]), [0.0, 0.0], "{count} effects");
        assert_eq!(left_out(&show), [""; 0], "{count} effects");
    }
}

/// A slide is read for the effects that wait for one another as long as that takes no more than a slide
/// may take, and says so where it takes more.
#[test]
fn a_slide_of_many_effects_that_wait_for_one_another_is_not_read_for_each() {
    let decks = [2000, 6000].map(|count| deck(&[woven(count, |_| NOW.to_owned())]));
    grows_with_its_size(|_| {
        decks.each_ref().map(|deck| {
            let from = Instant::now();
            let read = SlideTimeline::read(deck, 0).expect("the slide reads");
            let took = from.elapsed();
            assert_eq!(said(read.unplayed()), [NOT_FOLLOWED]);
            took
        })
    });
}
