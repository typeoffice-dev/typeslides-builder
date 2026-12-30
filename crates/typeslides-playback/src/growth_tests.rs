//! Slides on which many things wait for many others: the work grows with their number, not with its
//! square.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::clock::MAX_VIDEOS;
use crate::clock_tests::{media_deck, video};
use crate::stage_tests::{
    NEXT, NOW, ON_CLICK, Running, Tree, WITH_SLIDE, after, dials, of_node, on, running,
};
use crate::tests::deck;
use crate::timing_tests::with_events;
use crate::{CallPlace, MediaCall, MediaClock, SlideSound, SlideSummary, SlideTimeline, TimedCall};

/// Measures something and three times as much of it in several rounds: it takes three times as long,
/// where work that grows with the square takes nine times. The least of each is compared, since a busy
/// machine only adds to a time, and not before a second round, since the first starts cold. On a busy
/// machine the larger seldom runs undisturbed, so there are rounds enough for one that does.
pub(crate) fn grows_with_its_size(mut measure: impl FnMut(u32) -> [Duration; 2]) {
    let mut rounds = Vec::new();
    let mut least = [Duration::MAX; 2];
    for round in 0..30 {
        let took = measure(round);
        rounds.push(took);
        least = [least[0].min(took[0]), least[1].min(took[1])];
        if round > 0 && least[1] < least[0] * 5 {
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

/// Each step is over after a millisecond and the next one starts by itself; something on the slide
/// waits for a click.
#[test]
fn steps_that_follow_one_another_while_time_passes_do_not_each_read_the_slide() {
    let decks = [1000, 3000].map(|count| {
        let tree = Tree::default();
        let first = tree.step(WITH_SLIDE, &tree.turn(4, 1, "", ""));
        let steps: String = (0..count)
            .map(|_| tree.step(&after(0), &tree.turn(3, 1, "", "")))
            .collect();
        let last = tree.step(&after(0), &tree.turn(2, 1000, "", ""));
        let waiting = tree.node(
            "par",
            &on("onClick", 6, 0),
            "",
            "",
            &tree.turn(5, 1, "", ""),
        );
        (count, deck(&[dials(&(first + &steps + &last), &waiting)]))
    });
    grows_with_its_size(|_| {
        decks.each_ref().map(|(count, deck)| {
            let mut show = Running::on(deck);
            let from = Instant::now();
            show.wait(count + 1 + 500);
            let took = from.elapsed();
            assert_eq!(show.angles([2, 5]), [25.0, 0.0]);
            took
        })
    });
}

/// The click ends nothing and starts a step that is over at once. The one after it starts at the time of
/// that click and holds a turn that waits for a click, which this one is; the step after that starts
/// once the turn has ended.
#[test]
fn a_step_that_starts_at_the_time_of_a_click_hears_it() {
    let tree = Tree::default();
    let turn = tree.turn(3, 100, "", "").replacen(NOW, NEXT, 1);
    let steps = tree.step(WITH_SLIDE, &tree.turn(2, 100, "", ""))
        + &tree.step(ON_CLICK, &tree.turn(4, 0, "", ""))
        + &tree.step(&after(0), &turn)
        + &tree.step(&after(0), &tree.turn(5, 1000, "", ""));
    let mut show = running(&steps, "");
    show.wait(300);
    show.click();
    show.wait(600);
    assert_eq!(show.angles([2, 3, 5]), [5.0, 5.0, 25.0]);
}

/// `pairs` of steps, the first of each a turn of 10 ms and the second one that starts 5 ms after that turn
/// has ended, 25 ms together.
fn paired(pairs: u32) -> String {
    let tree = Tree::default();
    let mut steps = tree.step(WITH_SLIDE, &tree.turn(4, 10, "", ""));
    for _ in 0..pairs {
        let turn = tree.turn(3, 10, "", "");
        let id = turn.split('"').nth(1).and_then(|id| id.parse().ok());
        let start = of_node("end", id.expect("the effect's id"), 5);
        let next = tree.turn(3, 10, "", "").replacen(NOW, &start, 1);
        steps += &(tree.step(&after(0), &turn) + &tree.step(&after(0), &next));
    }
    dials(&steps, "")
}

/// When the steps of `show` started.
pub(crate) fn starts(show: &Running) -> Vec<Option<i64>> {
    let course = show.place().course.expect("a course");
    course.steps.iter().map(|run| run.start).collect()
}

#[test]
fn steps_timed_by_one_another_start_at_their_times_in_one_go() {
    let deck = deck(&[paired(20)]);
    let mut show = Running::on(&deck);
    show.wait(600);
    let pairs = (0..20).flat_map(|k| [10 + 25 * k, 20 + 25 * k]);
    let expected: Vec<_> = [0].into_iter().chain(pairs).map(Some).collect();
    assert_eq!(starts(&show), expected);
    // Millisecond after millisecond, each reading the slide anew.
    let mut slowly = Running::on(&deck);
    for _ in 0..600 {
        slowly.wait(1);
    }
    assert_eq!(slowly.place(), show.place());
}

/// The readings of one frame are bounded: past the bound the steps go by the last one, none is left out,
/// and the slide says so.
#[test]
fn many_steps_timed_by_one_another_do_not_each_read_the_slide() {
    let decks = [500, 1500].map(|pairs| (pairs, deck(&[paired(pairs)])));
    grows_with_its_size(|_| {
        decks.each_ref().map(|(pairs, deck)| {
            let mut show = Running::on(deck);
            let from = Instant::now();
            show.wait(25 * pairs + 10);
            let took = from.elapsed();
            assert_eq!(starts(&show).len(), 2 * *pairs as usize + 1);
            let read = show.timeline.timing.at(show.place().course.as_ref());
            let said: Vec<_> = read.unplayed.iter().map(|unplayed| unplayed.what).collect();
            assert_eq!(said, ["effects started more often than a slide plays them"]);
            took
        })
    });
}

/// A slide of `count` effects beside a node that waits for a click on shape 6, and of a step that starts
/// by itself after the one the clicks come in, with `count` such clicks recorded, one each millisecond, and
/// as many calls of its media where `media` says so.
fn recorded(count: u32, media: bool) -> String {
    let tree = Tree::default();
    let step = tree.step(WITH_SLIDE, &tree.turn(4, 1000, "", ""))
        + &tree.step(&after(0), &tree.turn(5, 1, "", ""));
    let mut beside = tree.node(
        "par",
        &on("onClick", 6, 0),
        "",
        "",
        &tree.turn(2, 1, "", ""),
    );
    for _ in 0..count {
        beside += &tree.turn(3, 1, "", "");
    }
    let mut records = String::new();
    for at in 1..=count {
        records += &format!(r#"<p14:triggerEvt type="onClick" time="{at}" objId="6"/>"#);
        if media {
            records += &format!(r#"<p14:playEvt time="{at}" objId="7"/>"#);
        }
    }
    with_events(&dials(&step, &beside), &records)
}

#[test]
fn recorded_inputs_replayed_in_one_go_come_as_they_do_one_after_another() {
    let deck = deck(&[recorded(30, false)]);
    let mut show = Running::on(&deck);
    show.wait(100);
    let mut slowly = Running::on(&deck);
    for _ in 0..100 {
        slowly.wait(1);
    }
    let place = show.place();
    assert_eq!(slowly.place(), place);
    assert_eq!(place.course.expect("a course").events.len(), 30);
    assert_eq!(show.angles([2]), [0.05]);
    assert!(
        show.timeline
            .timing
            .at(slowly.place().course.as_ref())
            .unplayed
            .is_empty()
    );
}

#[test]
fn many_recorded_inputs_do_not_each_read_the_slide() {
    let decks = [500, 1500].map(|count| (count, deck(&[recorded(count, false)])));
    grows_with_its_size(|_| {
        decks.each_ref().map(|(count, deck)| {
            let mut show = Running::on(deck);
            let from = Instant::now();
            show.wait(count + 1000);
            let took = from.elapsed();
            assert_eq!(show.angles([2, 4]), [0.05, 50.0]);
            took
        })
    });
}

#[test]
fn many_recorded_inputs_do_not_each_read_the_slide_where_its_media_is_recorded_too() {
    let decks = [500, 1500].map(|count| (count, deck(&[recorded(count, true)])));
    grows_with_its_size(|_| {
        decks.each_ref().map(|(count, deck)| {
            let from = Instant::now();
            let read = SlideSummary::of(deck, 0).expect("the slide reads");
            let took = from.elapsed();
            assert_eq!(read.recorded_media.len(), *count as usize);
            let said: Vec<_> = read.unplayed.iter().map(|unplayed| unplayed.what).collect();
            assert_eq!(said, ["more recorded inputs than a slide follows"]);
            took
        })
    });
}

#[test]
fn recorded_inputs_do_not_each_go_through_those_before_them() {
    let decks = [4000, 12000].map(|count| {
        let tree = Tree::default();
        let step = tree.step(WITH_SLIDE, &tree.turn(4, 1000, "", ""));
        let records: String = (1..=count)
            .map(|at| format!(r#"<p14:triggerEvt type="onClick" time="{at}" objId="6"/>"#))
            .collect();
        (count, deck(&[with_events(&dials(&step, ""), &records)]))
    });
    grows_with_its_size(|_| {
        decks.each_ref().map(|(count, deck)| {
            let mut show = Running::on(deck);
            let from = Instant::now();
            show.wait(count + 1000);
            let took = from.elapsed();
            assert_eq!(show.angles([4]), [50.0]);
            took
        })
    });
}

/// A recorded lecture on one slide: a step of three effects for each other of its `inputs`, which
/// are 7.2 s apart, `waiting` nodes that wait for clicks on shapes, and ten trigger sequences that show and hide
/// something. A click on such a shape or on what starts a sequence comes between two of the steps, and a
/// sound plays with every input.
fn lecture(inputs: u32, waiting: u32) -> String {
    let tree = Tree::default();
    let steps: String = (0..inputs / 2)
        .map(|_| {
            let turns = [3, 4, 5].map(|spid| tree.turn(spid, 500, "", ""));
            tree.step(ON_CLICK, &turns.concat())
        })
        .collect();
    let mut beside: String = (0..waiting)
        .map(|k| {
            let clicked = on("onClick", 2 + k % 6, 0);
            tree.node("par", &clicked, "", "", &tree.turn(2, 400, "", ""))
        })
        .collect();
    for k in 0..10 {
        let steps = [(NOW, 6), (ON_CLICK, 7)]
            .map(|(starts, spid)| tree.step(starts, &tree.turn(spid, 300, "", "")));
        beside += &tree.trigger(100 + k, r#" restart="whenNotActive""#, &steps.concat());
    }
    let records: String = (0..inputs)
        .map(|k| {
            let at = 7200 * k + 1;
            let input = match k % 4 {
                1 => format!(r#"type="onClick" time="{at}" objId="{}""#, 2 + k % 6),
                3 => format!(
                    r#"type="onClick" time="{at}" objId="{}""#,
                    100 + k / 40 % 10
                ),
                _ => format!(r#"type="onNext" time="{at}" objId="2""#),
            };
            format!(r#"<p14:triggerEvt {input}/><p14:playEvt time="{at}" objId="7"/>"#)
        })
        .collect();
    with_events(&dials(&steps, &beside), &records)
}

#[test]
fn a_jump_in_a_lecture_comes_to_where_showing_it_does() {
    let deck = deck(&[lecture(60, 10)]);
    let mut show = Running::on(&deck);
    show.wait(60 * 7200);
    let mut slowly = Running::on(&deck);
    for _ in 0..60 * 8 {
        slowly.wait(900);
    }
    assert_eq!(slowly.place(), show.place());
    assert_eq!(
        slowly.angles([2, 3, 4, 5, 6, 7]),
        show.angles([2, 3, 4, 5, 6, 7])
    );
}

#[test]
fn a_lecture_of_two_hours_on_one_slide_is_followed_input_by_input() {
    let deck = deck(&[lecture(1000, 50)]);
    let read = SlideSummary::of(&deck, 0).expect("the slide reads");
    assert_eq!(read.recorded_media.len(), 1000);
    assert!(read.unplayed.is_empty(), "{:?}", read.unplayed);
    for hours in [1, 2] {
        let mut show = Running::on(&deck);
        show.wait(hours * 3_600_000);
        let place = show.place();
        assert_eq!(place.step, 250 * hours as usize);
        let course = place.course.expect("a course");
        assert_eq!(course.events.len(), 125 * hours as usize);
        assert!(!course.hurried);
    }
}

/// A slide of `count` trigger sequences on shapes of their own, each of a step that another one follows by
/// itself, and `clicks` recorded on them, one each millisecond.
fn sequences(count: u32, clicks: u32) -> String {
    let tree = Tree::default();
    let held: String = (0..count)
        .map(|k| {
            let steps = tree.step(NOW, &tree.turn(2 + k % 4, 20, "", ""))
                + &tree.step(&after(k % 5), &tree.turn(2 + k % 3, 30, "", ""));
            tree.trigger(100 + k, "", &steps)
        })
        .collect();
    let records: String = (0..clicks)
        .map(|at| {
            let shape = 100 + at * 7 % count;
            format!(r#"<p14:triggerEvt type="onClick" time="{at}" objId="{shape}"/>"#)
        })
        .collect();
    with_events(&dials("", &held), &records)
}

#[test]
fn sequences_started_in_one_go_move_on_as_they_do_one_after_another() {
    let deck = deck(&[sequences(11, 200)]);
    let mut show = Running::on(&deck);
    show.wait(300);
    let mut slowly = Running::on(&deck);
    for _ in 0..300 {
        slowly.wait(1);
    }
    let place = show.place();
    assert_eq!(slowly.place(), place);
    assert_eq!(place.triggers.len(), 11);
    assert!(place.triggers.iter().all(|started| started.click == 1));
}

#[test]
fn clicks_on_many_sequences_do_not_each_go_through_all_of_them() {
    let decks = [1000, 3000].map(|count| (count, deck(&[sequences(count, count)])));
    grows_with_its_size(|_| {
        decks.each_ref().map(|(count, deck)| {
            let mut show = Running::on(deck);
            let from = Instant::now();
            show.wait(count + 1000);
            let took = from.elapsed();
            assert_eq!(show.place().triggers.len(), *count as usize);
            took
        })
    });
}

/// The calls of `media` that come with the slide's first step, each `ms` after the one before it.
fn calls(ms: f64, media: impl Iterator<Item = (String, MediaCall)>) -> Vec<TimedCall> {
    (0..)
        .zip(media)
        .map(|(nth, (spid, call))| TimedCall {
            place: CallPlace::Step(0),
            at: f64::from(nth) * ms,
            spid,
            call,
            length: None,
        })
        .collect()
}

#[test]
fn recorded_plays_do_not_each_go_through_all_calls_for_the_length_of_their_medium() {
    let sound = SlideSound::read(&media_deck(&video(7, "", ""), "", ""), 0);
    let calls = [4000, 12000].map(|count| {
        let mut calls = calls(
            1.0,
            (0..count).map(|_| ("7".to_owned(), MediaCall::PlayFrom(0.0))),
        );
        calls.last_mut().expect("a call").length = Some(500.0);
        calls
    });
    grows_with_its_size(|_| {
        calls.each_ref().map(|calls| {
            let mut clock = MediaClock::new(false);
            clock.enter(0, sound.clone(), calls.clone(), 0);
            let from = Instant::now();
            clock.step(0, 0);
            clock.advance(calls.len() as u64);
            let took = from.elapsed();
            let states = clock.states(calls.len() as u64);
            assert_eq!(states[0].span, (0.0, Some(500.0)));
            took
        })
    });
}

#[test]
fn stops_of_the_sounds_do_not_each_go_through_all_media_playing() {
    let sound = SlideSound::read(&media_deck(&video(7, "", ""), "", ""), 0);
    let shows = [1000, 3000].map(|count| {
        let mut sound = sound.clone();
        let medium = sound.media["7"].clone();
        sound.media = (0..count)
            .map(|k| (k.to_string(), medium.clone()))
            .collect();
        let first = sound.media.get_mut("0").expect("a medium");
        Arc::make_mut(first).ends.sounds_stopped = true;
        let plays = (0..count).map(|k| (k.to_string(), MediaCall::PlayFrom(0.0)));
        let stops = (0..count).flat_map(|_| {
            [
                ("0".to_owned(), MediaCall::StopSounds),
                ("0".to_owned(), MediaCall::PlayFrom(0.0)),
            ]
        });
        (sound, calls(0.0, plays.chain(stops)))
    });
    grows_with_its_size(|_| {
        shows.each_ref().map(|(sound, calls)| {
            let mut clock = MediaClock::new(false);
            clock.enter(0, sound.clone(), calls.clone(), 0);
            let from = Instant::now();
            clock.step(0, 0);
            clock.advance(0);
            let took = from.elapsed();
            assert_eq!(clock.states(0).len(), MAX_VIDEOS);
            took
        })
    });
}
