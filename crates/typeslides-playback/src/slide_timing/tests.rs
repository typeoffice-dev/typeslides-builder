//! A slide read again strand by strand, only what an input touches: it is the slide read whole, an
//! input reads as many strands on a long slide as on a short one, and what is kept is bounded by
//! the slide.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Weak};

use typeslides_model::deck::Deck;

use super::{SlideTiming, Source};
use crate::chain_tests::{chain, woven};
use crate::course::{Awaited, Course};
use crate::stage_tests::{
    NEXT, NOW, ON_CLICK, Running, Tree, WITH_SLIDE, after, dials, of_node, on,
};
use crate::tests::{deck, two_boxes};
use crate::timeline::{self, Memo, Place, Step, Timeline};
use crate::{Fired, Input, Position, Route, ShowPlan, Timelines};

/// The slide with what `course` holds, every strand read for it.
fn whole(source: &Source, course: &Course) -> Timeline {
    let mut timeline = timeline::read(
        &source.parts(),
        Some(course),
        &mut |spid| source.texts.get(spid).cloned(),
        source.palette.as_ref(),
        &mut Memo::default(),
    );
    timeline::hold_for_sounds(&mut timeline, &source.sounds);
    timeline
}

/// `timeline` with its behaviours numbered through in the order of their places: a slide read whole
/// gives a strand the numbers after those of the strand before it, however often that started.
fn numbered(mut timeline: Timeline) -> Timeline {
    let steps = |timeline: &mut Timeline, each: &mut dyn FnMut(&mut Place)| {
        let triggers = timeline.triggers.iter_mut().flat_map(|t| &mut t.clicks);
        let beside = std::iter::once(&mut timeline.beside);
        for step in timeline.steps.iter_mut().chain(triggers).chain(beside) {
            for behaviour in &mut Arc::make_mut(step).behaviours {
                each(&mut behaviour.order);
            }
        }
    };
    let mut places = BTreeSet::new();
    steps(&mut timeline, &mut |place| {
        places.insert(*place);
    });
    let places: Vec<Place> = places.into_iter().collect();
    steps(&mut timeline, &mut |place| {
        let order = places
            .binary_search(place)
            .expect("a place of the timeline");
        *place = Place { strand: 0, order };
    });
    timeline.arisen.clear();
    timeline
}

/// Asserts that `timing` gives the slide with what `course` holds as reading it whole does, and
/// answers whether the slide is read again at all.
fn is_read_whole(timing: &SlideTiming, course: &Course, of: &str) -> bool {
    let Some(source) = &timing.source else {
        return false;
    };
    let pieced = numbered(Timeline::clone(&timing.at(Some(course))));
    let whole = numbered(whole(source, course));
    assert_eq!(pieced, whole, "{of} with {course:?}");
    true
}

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from((self.0 >> 33) % sides.max(1) as u64).expect("below the sides")
    }
}

/// What the slide listens for: what starts its trigger sequences and what its nodes wait for.
fn listens_for(timing: &SlideTiming) -> Vec<Fired> {
    let timeline = &timing.timeline;
    let triggers = timeline.triggers.iter().map(|trigger| Fired {
        spid: trigger.shape.clone(),
        event: trigger.event.clone(),
    });
    let awaited = timeline.awaits.iter().filter_map(|what| match what {
        Awaited::On(fired) => Some(fired.clone()),
        Awaited::Next | Awaited::Previous => None,
    });
    triggers.chain(awaited).collect()
}

/// Runs the show of `deck` through `inputs` inputs thrown by `dice`, the slide compared after each,
/// and answers how often it was.
fn thrown(deck: &Deck, inputs: usize, dice: &mut Dice, of: &str) -> usize {
    thrown_in(&ShowPlan::new(deck), deck, inputs, dice, of)
}

/// Runs the show `plan` of `deck` as [`thrown`] does.
fn thrown_in(plan: &ShowPlan, deck: &Deck, inputs: usize, dice: &mut Dice, of: &str) -> usize {
    let mut compared = 0;
    let mut held = Timelines::new();
    let (mut route, mut at) = (Route::new(), plan.start());
    for _ in 0..inputs {
        let slide = match at {
            Position::Step { slide, .. } | Position::Transition { slide, .. } => slide,
            _ => return compared,
        };
        let timeline = held.planned(deck, plan, slide).expect("the slide reads");
        if let Some(place) = route.at(&at)
            && let Some(course) = &place.course
        {
            compared += usize::from(is_read_whole(&timeline.timing, course, of));
        }
        let fired = listens_for(&timeline.timing);
        match dice.below(8) {
            0 | 1 => at = plan.next_routed(&at, &mut route, Input::Click),
            2 => at = plan.next_routed(&at, &mut route, Input::Back),
            3 | 4 if !fired.is_empty() => {
                plan.fire(&at, &mut route, &fired[dice.below(fired.len())]);
            }
            _ => {
                let ms = [16, 200, 700, 3000][dice.below(4)];
                at = plan.next_routed(&at, &mut route, Input::Elapsed(ms));
            }
        }
    }
    compared
}

/// A slide whose steps, triggers and what plays beside them wait for clicks, for events and for one
/// another.
fn entangled() -> String {
    let tree = Tree::default();
    let first = tree.turn(2, 4000, r#" repeatCount="3000""#, NEXT);
    let steps = [
        tree.step(WITH_SLIDE, &first),
        tree.step(
            ON_CLICK,
            &(tree.turn(3, 1000, "", "") + &tree.turn(4, 2000, "", &on("onClick", 7, 100))),
        ),
        tree.step(
            &(ON_CLICK.to_owned() + &after(500)),
            &tree.turn(4, 800, "", ""),
        ),
        tree.step(
            ON_CLICK,
            &tree
                .turn(5, 900, "", "")
                .replacen(NOW, &of_node("onEnd", 4, 200), 1),
        ),
        tree.step(
            ON_CLICK,
            &tree.turn(6, 1500, r#" repeatCount="indefinite""#, ""),
        ),
        tree.step(ON_CLICK, &tree.turn(2, 700, "", "")),
    ];
    let trigger = tree.trigger(
        6,
        r#" restart="whenNotActive""#,
        &(tree.step(NOW, &tree.turn(6, 1200, "", NEXT))
            + &tree.step(NOW, &tree.turn(5, 300, "", ""))),
    );
    let pressed = on("onClick", 5, 0);
    let beside = tree.node("par", &pressed, "", "", &tree.turn(7, 2500, "", ""));
    dials(&steps.concat(), &(trigger + &beside))
}

#[test]
fn a_slide_read_strand_by_strand_is_the_slide_read_whole() {
    let stops = |nexts: &str| {
        let seq = r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="2""#;
        let slide = entangled();
        assert!(slide.contains(seq));
        slide.replace(seq, &format!(r#"<p:seq {nexts}><p:cTn id="2""#))
    };
    for (nth, slide) in [entangled(), stops(r#"concurrent="1""#), stops("")]
        .into_iter()
        .enumerate()
    {
        let deck = deck(&[slide, two_boxes("", ""), entangled()]);
        for seed in 1..9 {
            let of = format!("slide {nth}, seed {seed}");
            let compared = thrown(&deck, 120, &mut Dice(seed), &of);
            assert!(compared > 20, "{of}: compared {compared} times");
        }
    }
}

#[test]
fn effects_that_wait_for_one_another_read_strand_by_strand_are_the_slide_read_whole() {
    let slides = [
        ("each for the step before it", chain(12)),
        (
            "each for one read before or after it",
            woven(12, |_| NOW.to_owned()),
        ),
        (
            "in a circle",
            woven(9, |last| of_node("end", last, 5) + NOW),
        ),
    ];
    for (of, slide) in slides {
        let deck = deck(&[slide]);
        let compared: usize = (1..13)
            .map(|seed| thrown(&deck, 60, &mut Dice(seed), of))
            .sum();
        assert!(compared > 50, "{of}: compared {compared} times");
    }
}

#[test]
fn the_slides_of_the_playback_decks_read_strand_by_strand_are_the_slides_read_whole() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/vrt/cases");
    let mut waiting = BTreeMap::new();
    for case in fs::read_dir(cases).expect("the cases are listed") {
        let path = case.expect("a case").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !name.starts_with("playback-") {
            continue;
        }
        let bytes = fs::read(path.join("deck.pptx")).expect("the deck reads");
        let package = typeslides_pptx::read(&bytes).expect("a package");
        let deck = typeslides_pptx::disassemble(&package).expect("a deck").deck;
        for (index, slide) in deck.slides.iter().enumerate() {
            if !SlideTiming::read(&deck, index, None).waits() {
                continue;
            }
            // A show of the slide alone, since one that leaves it compares no more of it.
            let mut alone = deck.clone();
            alone.slides = vec![slide.clone()];
            let of = format!("{name}, slide {}", index + 1);
            let compared: usize = (1..5)
                .map(|seed| thrown(&alone, 60, &mut Dice(seed), &of))
                .sum();
            waiting.insert(of, compared);
        }
    }
    assert!(!waiting.is_empty(), "some of the decks wait for something");
    let least = waiting.values().min().copied().unwrap_or_default();
    assert!(least > 20, "how often each was compared: {waiting:?}");
}

/// The steps of `timeline`, the clicks of its triggers and what plays beside them.
fn strands(timeline: &Timeline) -> Vec<Arc<Step>> {
    let triggers = timeline.triggers.iter().flat_map(|t| &t.clicks);
    let beside = [&timeline.beside];
    let strands = timeline.steps.iter().chain(triggers).chain(beside);
    strands.cloned().collect()
}

/// A slide of `count` steps, each of which waits for the show's next click and for a click on a
/// shape, with `beside` them.
fn long(tree: &Tree, count: u32, beside: &str) -> String {
    let ends = NEXT.to_owned() + &on("onClick", 7, 0);
    let steps: String = (0..count)
        .map(|_| tree.step(ON_CLICK, &tree.turn(2, 60_000, "", &ends)))
        .collect();
    dials(&steps, beside)
}

#[test]
fn an_input_reads_as_many_steps_of_a_long_slide_as_of_a_short_one() {
    let read = |count: u32| {
        let mut show = Running::on(&deck(&[long(&Tree::default(), count, "")]));
        let mut before = strands(&show.timeline.timing.timeline);
        let mut read = |show: &Running| {
            let now = strands(&show.timeline.timing.at(show.place().course.as_ref()));
            let known: BTreeSet<_> = before.iter().map(Arc::as_ptr).collect();
            let anew = now.iter().filter(|s| !known.contains(&Arc::as_ptr(s)));
            let anew = anew.count();
            before = now;
            anew
        };
        read(&show);
        let mut counts = Vec::new();
        for _ in 0..3 {
            show.click();
            counts.push(read(&show));
            show.wait(100);
            counts.push(read(&show));
            show.press(7);
            counts.push(read(&show));
        }
        counts
    };
    let short = read(100);
    assert_eq!(read(2000), short);
    assert!(short.iter().all(|steps| *steps <= 2), "{short:?}");
}

#[test]
fn what_is_kept_of_a_slide_is_bounded_by_its_steps_however_long_the_show_runs() {
    // An effect that starts again with every click on the shape the steps wait for.
    let tree = Tree::default();
    let pressed = on("onClick", 7, 0);
    let again = tree.node("par", &pressed, "", "", &tree.turn(3, 400, "", ""));
    let mut show = Running::on(&deck(&[long(&tree, 4, &again)]));
    let mut dice = Dice(3);
    let mut met: Vec<Weak<Step>> = Vec::new();
    for _ in 0..1500 {
        match dice.below(4) {
            0 => show.click(),
            1 => show.input(Input::Back),
            2 => {
                show.press(7);
            }
            _ => show.wait(50),
        }
        let place = show.place();
        for step in strands(&show.timeline.timing.at(place.course.as_ref())) {
            assert!(
                step.behaviours.len() <= 1,
                "a start takes the last one's place"
            );
            let step = Arc::downgrade(&step);
            if !met.iter().any(|known| known.ptr_eq(&step)) {
                met.push(step);
            }
        }
    }
    let strands = strands(&show.timeline.timing.timeline).len();
    let kept = met.iter().filter(|step| step.strong_count() > 0).count();
    assert!(met.len() > 100, "{} readings", met.len());
    // Four readings of each, and four as their sequence leaves them.
    assert!(kept <= strands * 8, "{kept} kept of {strands} strands");
}

#[test]
fn an_edit_of_a_slide_leaves_what_was_read_of_the_others() {
    let mut deck = deck(&[entangled(), entangled()]);
    let mut plan = ShowPlan::new(&deck);
    let timing = |plan: &ShowPlan, deck: &Deck, index| {
        let timeline = plan.timeline(deck, index).expect("the slide reads");
        timeline
            .timing
            .source
            .expect("the slide waits for something")
    };
    let before = [0, 1].map(|index| timing(&plan, &deck, index));
    Arc::make_mut(&mut deck.slides[1]).slide.show = Some(true);
    plan.update(&deck, 1);
    assert!(Arc::ptr_eq(&before[0], &timing(&plan, &deck, 0)));
    assert!(!Arc::ptr_eq(&before[1], &timing(&plan, &deck, 1)));
}

#[test]
fn a_slide_edited_while_a_show_runs_is_read_as_a_new_show_reads_it() {
    let first = deck(&[entangled(), entangled()]);
    let mut plan = ShowPlan::new(&first);
    let mut dice = Dice(11);
    let compared = thrown_in(&plan, &first, 80, &mut dice, "before the edit");
    assert!(compared > 20, "compared {compared} times");
    let longer = entangled().replace(r#"dur="900""#, r#"dur="1300""#);
    let edited = deck(&[longer, entangled()]);
    let timing = |plan: &ShowPlan| plan.timeline(&edited, 0).expect("the slide reads").timing;
    let anew = timing(&ShowPlan::new(&edited));
    assert!(timing(&plan) != anew, "the edit changes the slide");
    plan.update(&edited, 0);
    assert!(timing(&plan) == anew, "the edit is read");
    let compared = thrown_in(&plan, &edited, 80, &mut dice, "after the edit");
    assert!(compared > 20, "compared {compared} times");
}
