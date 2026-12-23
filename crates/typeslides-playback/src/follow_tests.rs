//! A plan that follows the edits to its deck against one read whole.

use std::sync::Arc;

use typeslides_model::deck::{Deck, Slide};

use crate::tests::{deck, fade, timing, two_boxes};
use crate::{Followed, ShowPlan};

/// Slides of one, two, … clicks, keyed by their places.
fn slides(count: u32) -> Deck {
    let of = |clicks: u32| {
        let steps: Vec<Vec<String>> = (0..clicks)
            .map(|k| vec![fade(10 * (k + 1), 2 + k % 2, 1000)])
            .collect();
        two_boxes("", &timing(&steps))
    };
    deck(&(1..=count).map(of).collect::<Vec<_>>())
}

fn keys(plan: &ShowPlan) -> Vec<&str> {
    (0..)
        .map_while(|index| plan.slide(index))
        .map(|slide| slide.key.as_str())
        .collect()
}

/// `slide` as it stands in another deck, with the timing of `with`.
fn retimed(slide: &Arc<Slide>, with: &Arc<Slide>) -> Arc<Slide> {
    let mut out = Slide::clone(slide);
    out.slide.timing = with.slide.timing.clone();
    Slide::shared(out)
}

#[test]
fn slides_that_come_go_and_move_leave_the_plan_a_whole_reading_gives() {
    let before = slides(5);
    let mut plan = ShowPlan::new(&before);
    let mut after = before.clone();
    // The last comes first, the second goes, the third is edited, and a new one ends the deck.
    let last = after.slides.remove(4);
    after.slides.insert(0, last);
    after.slides.remove(2);
    after.slides[2] = retimed(&after.slides[2], &before.slides[0]);
    let mut new = Slide::clone(&before.slides[1]);
    new.key = "slides/new".to_owned();
    after.slides.push(Slide::shared(new));
    let edited = after.slides[2].key.clone();
    assert_eq!(plan.follow(&after, |key| key == edited), Followed::Show);
    assert_eq!(plan, ShowPlan::new(&after));
    assert_eq!(
        keys(&plan),
        after
            .slides
            .iter()
            .map(|slide| slide.key.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn an_edit_reads_the_slides_it_names_and_no_other() {
    let before = slides(4);
    let mut plan = ShowPlan::new(&before);
    let mut after = before.clone();
    after.slides[1] = retimed(&after.slides[1], &before.slides[3]);
    after.slides[2] = retimed(&after.slides[2], &before.slides[3]);
    let named = after.slides[1].key.clone();
    let followed = plan.follow(&after, |key| key == named);
    assert_eq!(followed, Followed::Slides(vec![1]));
    let steps = |plan: &ShowPlan, index| plan.slide(index).map(|slide| slide.step_ends.len());
    assert_eq!(steps(&plan, 1), Some(5));
    assert_eq!(steps(&plan, 2), Some(4), "the one not named was not read");
    // In their new places the kept ones are still not read again.
    after.slides.swap(0, 2);
    assert_eq!(plan.follow(&after, |_| false), Followed::Show);
    assert_eq!((steps(&plan, 0), steps(&plan, 2)), (Some(4), Some(2)));
}

#[test]
fn a_slide_hidden_changes_the_show_unless_it_plays_the_hidden_ones() {
    let before = slides(3);
    let mut after = before.clone();
    let mut hidden = Slide::clone(&after.slides[1]);
    hidden.slide.show = Some(false);
    after.slides[1] = Slide::shared(hidden);
    let named = after.slides[1].key.clone();
    let mut plan = ShowPlan::new(&before);
    assert_eq!(plan.follow(&after, |key| key == named), Followed::Show);
    assert_eq!(plan.order(), [0, 2]);
    let mut whole = ShowPlan::new(&before);
    whole.set_hidden_shown(&before, true);
    let followed = whole.follow(&after, |key| key == named);
    assert_eq!(followed, Followed::Slides(vec![1]));
    assert_eq!(whole.order(), [0, 1, 2]);
    assert!(whole.slide(1).is_some_and(|slide| slide.hidden));
}
