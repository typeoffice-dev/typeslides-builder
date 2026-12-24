//! The axis of a show against the plan that plays it, and what an edit does to it.

use std::sync::Arc;

use crate::axis::{AxisScale, PieceKind, ShowAxis};
use crate::clips_tests::{opened, root};
use crate::stage_tests::timed_slide;
use crate::tests::{deck, fade, timing, two_boxes};
use crate::timing_tests::{FADE, tagged};
use crate::{Input, Position, Segment, ShowPlan, SlideTimeline, Stretch};

const SCALE: AxisScale = AxisScale {
    second: 36.0,
    wait: 28.0,
    transition: 36.0,
    slide: 144.0,
    gap: 4.0,
};

/// A slide of `clicks` fades of a second, entered by `transition`.
fn slide(clicks: u32, transition: &str) -> String {
    let steps: Vec<Vec<String>> = (0..clicks)
        .map(|k| vec![fade(10 * (k + 1), 2 + k % 2, 1000)])
        .collect();
    two_boxes(transition, &timing(&steps))
}

/// Three slides: one that fades in and leaves by itself 5 s later, one a click leaves, one that
/// leaves by itself after 6 s.
fn three() -> Vec<String> {
    vec![
        slide(2, FADE),
        slide(1, ""),
        two_boxes(r#"<p:transition advClick="0" advTm="6000"/>"#, ""),
    ]
}

fn whole_axis(plan: &ShowPlan, recorded: bool) -> ShowAxis {
    ShowAxis::new(plan, plan.order().iter().copied(), SCALE, recorded)
}

/// The slide the show stands on.
fn slide_of(at: &Position) -> Option<usize> {
    match *at {
        Position::Step { slide, .. } | Position::Transition { slide, .. } => Some(slide),
        Position::End => None,
    }
}

#[test]
fn in_recorded_time_the_axis_is_where_the_show_stands_at_every_millisecond() {
    // Recorded clicks within and past the effects, a transition, steps nobody recorded, and
    // records past the last step (testing/vrt/playback/make_deck.py --timings).
    let deck = opened(&root("testing/vrt/cases/playback-timings/deck.pptx"));
    let plan = ShowPlan::new(&deck);
    let axis = whole_axis(&plan, true);
    let ms = SCALE.second / 1000.0;
    let mut at = plan.start();
    let (mut x, mut clock) = (0.0, 0.0);
    let mut clicks = 0;
    while let Some(slide) = slide_of(&at) {
        let drawn = axis.x(slide, &at).expect("a place on the axis");
        assert!((drawn - x).abs() < 1e-6, "{at:?} is at {drawn}, not {x}");
        let read = axis.clock_at(slide, &at).expect("a time on the ruler");
        assert!(
            (read - clock).abs() < 1e-6,
            "{at:?} is read {read}, not {clock}"
        );
        // In the middle of the millisecond, or of the wait the show stands in.
        assert_eq!(axis.at(x + ms / 2.0), Some((slide, at.clone())));
        let waits = match at {
            Position::Step { slide, step, t, .. } => {
                let summary = plan.slide(slide).expect("a summary");
                step + 1 < summary.step_ends.len()
                    && summary.recorded.len() <= step
                    && summary.step_ends[step].is_none_or(|end| t >= end)
            }
            Position::Transition { .. } | Position::End => false,
        };
        if waits {
            clicks += 1;
            x += SCALE.wait;
            clock = 0.0;
            at = plan.next(&at, Input::Click);
        } else {
            x += ms;
            clock += 1.0;
            at = plan.next(&at, Input::Elapsed(1));
        }
    }
    assert!(
        (axis.width() - x).abs() < 1e-6,
        "{} is not {x}",
        axis.width()
    );
    assert_eq!(clicks, 6, "the clicks nobody recorded");
}

/// Plays `axis` to its end a millisecond at a time beside `plan`, a click at every stop; the
/// clicks.
fn play_through(plan: &ShowPlan, axis: &ShowAxis) -> usize {
    let mut at = plan.start();
    let mut place = 0;
    let mut clicks = 0;
    loop {
        let (to, position, stopped) = axis.passed(place, &at, 1).expect("a position of the part");
        if !stopped {
            assert_eq!(position, plan.next(&at, Input::Elapsed(1)), "after {at:?}");
            (place, at) = (to, position);
            continue;
        }
        let Some((next, clicked)) = axis.clicked(to, &position) else {
            assert_eq!(to + 1, axis.segments().len(), "stopped at {position:?}");
            return clicks;
        };
        assert_eq!(clicked, plan.next(&position, Input::Click));
        (place, at) = (next, clicked);
        clicks += 1;
    }
}

#[test]
fn played_time_goes_where_the_show_goes_and_stops_where_it_waits() {
    let stated = deck(&three());
    let deck = opened(&root("testing/vrt/cases/playback-timings/deck.pptx"));
    let plan = ShowPlan::new(&deck);
    assert!(ShowAxis::records(&plan, plan.order().iter().copied()));
    assert_eq!(play_through(&plan, &whole_axis(&plan, true)), 6);
    let plan = ShowPlan::new(&stated);
    assert!(!ShowAxis::records(&plan, plan.order().iter().copied()));
    assert_eq!(play_through(&plan, &whole_axis(&plan, false)), 4);
}

#[test]
fn a_step_that_starts_by_itself_waits_for_no_click_on_the_axis() {
    let deck = deck(&[timed_slide()]);
    let plan = ShowPlan::new(&deck);
    let axis = whole_axis(&plan, false);
    assert_eq!(play_through(&plan, &axis), 1);
    let rests = |segment: &Segment| -> Vec<(usize, f64)> {
        let rests = segment.pieces.iter().filter(|p| p.kind == PieceKind::Rest);
        rests.map(|p| (p.step, p.length)).collect()
    };
    assert_eq!(rests(&axis.segments()[0]), [(1, 500.0)]);
    // The slide's own steps say the same.
    let clips = SlideTimeline::read(&deck, 0).expect("a timeline").clips();
    let after: Vec<Option<f64>> = clips.steps.iter().map(|step| step.after).collect();
    assert_eq!(after, [None, Some(0.0), Some(500.0), None, Some(0.0)]);
    let steps = clips.steps.iter().map(|step| (step.reach(0.0), step.after));
    assert_eq!(rests(&Segment::of_steps(0, steps, &SCALE)), [(1, 500.0)]);
}

#[test]
fn a_step_without_an_end_reaches_as_far_as_what_has_one() {
    let open = fade(20, 3, 1000)
        .replace("clickEffect", "withEffect")
        .replace(r#"dur="1000""#, r#"dur="1000" repeatCount="indefinite""#);
    let steps = timing(&[vec![fade(10, 2, 1500), open]]);
    let leaves = |ms: u32| two_boxes(&format!(r#"<p:transition advTm="{ms}"/>"#), &steps);
    let deck = deck(&[two_boxes("", &steps), leaves(600), leaves(5000)]);
    let plan = ShowPlan::new(&deck);
    let axis = whole_axis(&plan, false);
    let lengths = |kind: PieceKind| -> Vec<f64> {
        let pieces = axis.segments().iter().map(|segment| {
            let pieces = segment.pieces.iter();
            let own = pieces.filter(|piece| piece.kind == kind && piece.step == 1);
            own.map(|piece| piece.length).sum()
        });
        pieces.collect()
    };
    // What plays on without an end holds no slide back that leaves by itself.
    assert_eq!(lengths(PieceKind::Run), [1500.0, 600.0, 1500.0]);
    assert_eq!(lengths(PieceKind::Rest), [0.0, 0.0, 3500.0]);
    assert!(axis.segments().iter().all(|segment| segment.settles == 0.0));
    assert_eq!(play_through(&plan, &axis), 4);
    // The slide's own steps say the same.
    let clips = SlideTimeline::read(&deck, 0).expect("a timeline").clips();
    assert_eq!(clips.steps[1].reach(0.0), 1500.0);
}

#[test]
fn a_show_that_leaves_its_times_aside_waits_after_every_slide() {
    let timed = r#"<p:transition advTm="5000"/>"#;
    let deck = deck(&[slide(2, timed), slide(1, ""), two_boxes(timed, "")]);
    let mut plan = ShowPlan::new(&deck);
    plan.set_timings_ignored(&deck, true);
    // Asked for recorded time, it has none.
    let axis = whole_axis(&plan, true);
    assert!(!axis.recorded());
    for segment in axis.segments() {
        assert!(segment.pieces.iter().all(|p| p.kind != PieceKind::Rest));
    }
    let clicks = (0..2).filter(|place| {
        let segment = &axis.segments()[*place];
        segment.waits(segment.pieces.last().expect("a piece").step)
    });
    assert_eq!(clicks.count(), 2);
    assert_eq!(play_through(&plan, &axis), 5);
}

#[test]
fn time_played_back_returns_and_stops_at_the_click_before() {
    let plan = ShowPlan::new(&deck(&three()));
    let axis = whole_axis(&plan, false);
    let step = |slide, step, t, shown| Position::Step {
        slide,
        step,
        t,
        shown,
    };
    let into = |t| Position::Transition {
        slide: 1,
        from: Some(0),
        t,
    };
    // The first slide leaves by itself, 5 s after its transition; the second has none.
    let at = step(0, 2, 3900, 4900);
    let (place, over, _) = axis.passed(0, &at, 200).expect("a position");
    assert_eq!(
        (place, &over),
        (1, &step(1, 0, 0, 0)),
        "its start waits for a click"
    );
    assert_eq!(axis.passed(1, &over, -100), Some((0, at, false)));
    // Back from a step a click started.
    assert_eq!(
        axis.passed(1, &step(1, 1, 300, 300), -900),
        Some((1, step(1, 1, 0, 0), true))
    );
    // The step before it, and the slide before that one.
    let before = axis.before(1, &step(1, 1, 300, 300));
    assert_eq!(before, Some((1, step(1, 0, 0, 0))));
    let before = axis.before(1, &step(1, 0, 0, 0));
    assert_eq!(before, Some((0, step(0, 2, 4000, 5000))));
    assert_eq!(axis.before(0, &step(0, 0, 0, 0)), None);
    // The start of the show stops it too, within the transition as on it.
    let first = Position::Transition {
        slide: 0,
        from: None,
        t: 0,
    };
    assert_eq!(
        axis.passed(0, &step(0, 0, 0, 0), -5000),
        Some((0, first, true))
    );
    assert_eq!(
        axis.passed(0, &into(0), 5),
        None,
        "a position of another part"
    );
}

#[test]
fn a_hidden_slide_is_drawn_and_passed_over() {
    let mut slides = three();
    slides[1] = slides[1].replacen("<p:sld ", r#"<p:sld show="0" "#, 1);
    let plan = ShowPlan::new(&deck(&slides));
    let axis = ShowAxis::new(&plan, 0..3, SCALE, false);
    assert!(axis.segments()[1].hidden);
    let last = Position::Step {
        slide: 0,
        step: 2,
        t: 3999,
        shown: 4999,
    };
    let (place, at, stopped) = axis.passed(0, &last, 1).expect("a position");
    assert_eq!((place, stopped), (2, false));
    assert_eq!(at, plan.next(&last, Input::Elapsed(1)));
    let (place, _, _) = axis.passed(2, &at, -2).expect("a position");
    assert_eq!(place, 0);
}

#[test]
fn a_slide_is_its_transition_its_steps_and_what_is_left_of_its_time() {
    let plan = ShowPlan::new(&deck(&three()));
    let axis = whole_axis(&plan, false);
    let kinds = |place: usize| -> Vec<(PieceKind, f64, f64)> {
        axis.segments()[place]
            .pieces
            .iter()
            .map(|p| (p.kind, p.length, p.width))
            .collect()
    };
    assert_eq!(
        kinds(0),
        [
            (PieceKind::Transition, 1000.0, 36.0),
            (PieceKind::Run, 0.0, 0.0),
            (PieceKind::Wait, 0.0, 28.0),
            (PieceKind::Run, 1000.0, 36.0),
            (PieceKind::Wait, 0.0, 28.0),
            (PieceKind::Run, 1000.0, 36.0),
            (PieceKind::Rest, 3000.0, 108.0),
            (PieceKind::Pad, 0.0, 4.0),
        ]
    );
    assert_eq!(
        kinds(1),
        [
            (PieceKind::Run, 0.0, 0.0),
            (PieceKind::Wait, 0.0, 28.0),
            (PieceKind::Run, 1000.0, 36.0),
            (PieceKind::Pad, 0.0, 80.0),
            (PieceKind::Wait, 0.0, 28.0),
        ]
    );
    // Nothing waits after the last slide.
    assert_eq!(
        kinds(2),
        [(PieceKind::Run, 0.0, 0.0), (PieceKind::Rest, 6000.0, 216.0)]
    );
    let bodies: Vec<_> = axis
        .segments()
        .iter()
        .map(|s| (s.body, s.settles))
        .collect();
    assert_eq!(
        bodies,
        [
            ((36.0, 272.0), 2000.0),
            ((0.0, 144.0), 1000.0),
            ((0.0, 216.0), 0.0)
        ]
    );
    assert_eq!(axis.width(), 276.0 + 172.0 + 216.0);
}

#[test]
fn the_ruler_counts_anew_behind_a_wait() {
    let plan = ShowPlan::new(&deck(&three()));
    let axis = whole_axis(&plan, false);
    let ruled = |place: usize| axis.ruled(place).map(|(at, _)| at).collect::<Vec<_>>();
    assert_eq!(
        ruled(0),
        [0.0, 1000.0, 1000.0, 0.0, 1000.0, 0.0, 1000.0, 4000.0]
    );
    // The first slide leaves by itself: the ruler runs on into the second.
    assert_eq!(ruled(1), [4000.0, 4000.0, 0.0, 1000.0, 1000.0]);
    assert_eq!(ruled(2), [0.0, 0.0]);
    let clock = |place: usize, slide: usize, step: usize, t: u32| {
        axis.clock_at(
            place,
            &Position::Step {
                slide,
                step,
                t,
                shown: 0,
            },
        )
    };
    assert_eq!(clock(0, 0, 1, 250), Some(250.0), "a quarter second behind");
    assert_eq!(clock(0, 0, 1, 9000), Some(1000.0), "past the step's end");
    assert_eq!(clock(0, 0, 2, 2500), Some(2500.0), "in what is left of it");
    assert_eq!(clock(1, 1, 0, 0), Some(4000.0));
    assert_eq!(clock(1, 0, 0, 0), None, "a position of another slide");
}

#[test]
fn a_click_recorded_before_the_effects_end_cuts_them_short() {
    // Clicks 400 ms and 900 ms into the slide, on effects of a second.
    let deck = tagged("|.4|.5", 2, "");
    let plan = ShowPlan::new(&deck);
    let recorded = whole_axis(&plan, true);
    let pieces: Vec<_> = recorded.segments()[0]
        .pieces
        .iter()
        .map(|p| (p.kind, p.step, p.length, p.shown))
        .collect();
    assert_eq!(
        pieces,
        [
            (PieceKind::Run, 0, 0.0, 0.0),
            (PieceKind::Wait, 0, 400.0, 0.0),
            (PieceKind::Run, 1, 500.0, 400.0),
            (PieceKind::Run, 2, 1000.0, 900.0),
        ]
    );
    // As the slide states it, each click waits and each effect plays through.
    assert_eq!(whole_axis(&plan, false).segments()[0].settles, 2000.0);
}

#[test]
fn an_edit_reads_the_edited_slide_and_moves_what_follows() {
    let mut slides = three();
    let mut plan = ShowPlan::new(&deck(&slides));
    let mut kept = [whole_axis(&plan, false), whole_axis(&plan, true)];
    // A second click on the slide in the middle, a longer stay on the first, then both back.
    let edits = [
        (1, slide(2, "")),
        (0, slide(2, &FADE.replace("5000", "9000"))),
        (1, slide(1, "")),
        (2, two_boxes("", "")),
    ];
    for (index, xml) in edits {
        slides[index] = xml;
        let edited = deck(&slides);
        plan.update(&edited, index);
        for (axis, recorded) in kept.iter_mut().zip([false, true]) {
            axis.update(&plan, index);
            let fresh = whole_axis(&plan, recorded);
            assert_eq!(axis.segments(), fresh.segments());
            for place in 0..=slides.len() {
                assert!((axis.left(place) - fresh.left(place)).abs() < 1e-9);
                assert_eq!(
                    axis.ruled(place).collect::<Vec<_>>(),
                    fresh.ruled(place).collect::<Vec<_>>()
                );
            }
        }
    }
}

#[test]
fn a_slide_a_custom_show_plays_twice_is_read_at_both_places() {
    let mut slides = three();
    let mut plan = ShowPlan::new(&deck(&slides));
    let mut axis = ShowAxis::new(&plan, [1, 0, 1], SCALE, false);
    let before = axis.width();
    slides[1] = slide(3, "");
    plan.update(&deck(&slides), 1);
    axis.update(&plan, 1);
    assert_eq!(axis.segments()[0].pieces.len(), 8);
    assert_eq!(
        axis.segments()[2].pieces.len(),
        7,
        "nothing waits after the last"
    );
    assert!(axis.width() > before);
    // Each place answers with the place before it as where the transition comes from.
    let into = axis.left(1) + 1.0;
    assert_eq!(
        axis.at(into),
        Some((
            1,
            Position::Transition {
                slide: 0,
                from: Some(1),
                t: 27
            }
        ))
    );
}

#[test]
fn a_view_is_given_the_slides_it_shows() {
    let slides: Vec<String> = (0..40).map(|_| slide(1, "")).collect();
    let plan = ShowPlan::new(&deck(&slides));
    let axis = whole_axis(&plan, false);
    // Each slide takes 172.
    let shown: Vec<_> = axis
        .visible(1000.0, 1400.0)
        .map(|(place, left, _)| (place, left))
        .collect();
    assert_eq!(shown, [(5, 860.0), (6, 1032.0), (7, 1204.0), (8, 1376.0)]);
    assert_eq!(axis.visible(-50.0, 10.0).count(), 1);
    assert_eq!(axis.visible(1e6, 2e6).count(), 0);
}

#[test]
fn a_position_of_another_slide_has_no_place() {
    let plan = ShowPlan::new(&deck(&three()));
    let axis = whole_axis(&plan, false);
    let at = Position::Step {
        slide: 1,
        step: 1,
        t: 500,
        shown: 500,
    };
    assert_eq!(axis.x(1, &at), Some(276.0 + 28.0 + 18.0));
    assert_eq!(axis.x(0, &at), None);
    assert_eq!(axis.x(1, &Position::End), None);
    assert_eq!(axis.x(9, &at), None);
}

/// Six slides of `ms` each, the third passed over, the fifth left by a click.
fn sounding(ms: u32) -> ShowPlan {
    let timed = format!(r#"<p:transition advClick="0" advTm="{ms}"/>"#);
    let slides = [&timed, &timed, &timed, &timed, "", &timed].map(|t| two_boxes(t, ""));
    let mut deck = deck(&slides);
    Arc::make_mut(&mut deck.slides[2]).slide.show = Some(false);
    let mut plan = ShowPlan::new(&deck);
    plan.set_hidden_shown(&deck, true);
    plan
}

#[test]
fn a_sound_plays_across_the_slides_the_show_plays() {
    let plan = sounding(2000);
    let axis = ShowAxis::new(&plan, 0..6, SCALE, true);
    let whole = (0.0, axis.width());
    let second = SCALE.second;
    // Three slides: the hidden one is not counted, and takes none of its time.
    let run = axis.media(0, (0, 500.0), None, 3, whole).expect("a place");
    let edge = axis.left(3) + 2.0 * second;
    assert_eq!((run.from, run.to, run.ended), (0.5 * second, edge, false));
    let from: Vec<f64> = run.stretches.iter().map(|s| s.from).collect();
    assert_eq!(from, [0.0, 1500.0, 3500.0]);
    assert_eq!(run.unknown, None);
    // It plays out in the slide after the hidden one.
    let run = axis
        .media(0, (0, 0.0), Some(5000.0), 6, whole)
        .expect("a place");
    assert_eq!((run.to, run.ended), (axis.left(3) + second, true));
    let ends: Vec<f64> = axis.ends_from(0).take(3).collect();
    assert_eq!(ends[2], edge, "the third slide played");
    assert_eq!((axis.places(3), axis.places(9)), (&[3][..], &[][..]));
    // One that goes on stops being known at the click nobody recorded.
    let run = axis.media(0, (0, 0.0), None, 999, whole).expect("a place");
    let (x, played) = run.unknown.expect("a wait");
    assert_eq!(played, 6000.0);
    assert!((axis.left(4)..axis.left(5)).contains(&x));
    assert_eq!((run.to, run.waits.len()), (axis.left(5) + 2.0 * second, 1));
}

#[test]
fn a_part_of_a_sound_asked_for_is_the_same_part_of_the_whole() {
    let plan = sounding(2000);
    let axis = ShowAxis::new(&plan, 0..6, SCALE, true);
    let whole = axis.media(1, (0, 250.0), None, 999, (0.0, axis.width()));
    let whole = whole.expect("a place");
    for place in 0..6 {
        let sight = (axis.left(place) + 1.0, axis.left(place) + 2.0);
        let part = axis
            .media(1, (0, 250.0), None, 999, sight)
            .expect("a place");
        assert_eq!((part.from, part.to), (whole.from, whole.to));
        assert_eq!(part.unknown, whole.unknown);
        assert!(part.stretches.iter().all(|s| whole.stretches.contains(s)));
        assert!(part.waits.iter().all(|x| whole.waits.contains(x)));
        let seen = |s: &&Stretch| s.x < sight.1 && s.x + s.width > sight.0;
        let asked: Vec<_> = whole.stretches.iter().filter(seen).collect();
        assert_eq!(
            part.stretches.iter().filter(seen).collect::<Vec<_>>(),
            asked
        );
    }
}
