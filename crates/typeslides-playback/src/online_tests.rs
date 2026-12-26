//! A sound or a video at an address on the web (`clock.rs`): nothing opens or fetches it but a
//! person's press on it, and the slide goes on as if it had played.

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typeslides_model::deck::{Deck, Slide};

use crate::clock_tests::{call, clock_on, fired, id, player, sounding, timing, video};
use crate::tests::{deck, slide_xml};
use crate::{
    CallPlace, MediaCall, MediaClock, MediaCue, MediaEvent, PlayerCommand, PlayerId, SlideSound,
    TimedCall, TriggerEvent,
};

const PAGE: &str = "https://example.com/watch";

/// A deck of one slide of `tree`, `transition` and `timing`, whose every media relationship leads
/// to [`PAGE`].
fn online(tree: &str, transition: &str, timing: &str) -> Deck {
    let mut deck = deck(&[slide_xml(tree, "FFFFFF", transition, timing)]);
    let mut slide = Slide::clone(&deck.slides[0]);
    for (id, kind) in [
        ("rIdM", RelKind::Media),
        ("rIdV", RelKind::Video),
        ("rIdS", RelKind::Audio),
    ] {
        slide.rels.push(Relationship {
            id: id.into(),
            kind,
            target: RelTarget::External(PAGE.into()),
        });
    }
    deck.slides[0] = slide.shared();
    deck
}

/// How many players the events start.
fn starts(events: &[MediaEvent]) -> usize {
    player(events)
        .iter()
        .filter(|c| matches!(c, PlayerCommand::Start { .. }))
        .count()
}

fn waiting(clock: &MediaClock) -> Vec<&str> {
    clock.waiting().collect()
}

/// A call to medium 4 `at` ms into click `click` of trigger sequence 0.
fn triggered(click: usize, at: f64, call: MediaCall) -> TimedCall {
    TimedCall {
        place: CallPlace::Trigger { sequence: 0, click },
        at,
        spid: "4".into(),
        call,
        length: Some(6000.0),
    }
}

/// A clock on the slide of `d` whose only calls are `calls`.
fn clock_of(d: &Deck, calls: Vec<TimedCall>) -> MediaClock {
    let mut clock = MediaClock::new(false);
    clock.enter(0, SlideSound::read(d, 0), calls, 0);
    clock.step(0, 0);
    clock
}

#[test]
fn a_play_the_slide_calls_leaves_an_online_medium_waiting_and_its_node_goes_on() {
    let clicks = [call(10, 4, "playFrom(0.0)", 6000, "clickEffect")];
    let d = online(&video(4, "", ""), "", &timing(&clicks, ""));
    let mut clock = clock_on(&d, 0);
    let events = clock.advance(0);
    assert!(player(&events).is_empty(), "{events:?}");
    assert_eq!(fired(&events)[0].event, TriggerEvent::MediaBegan);
    assert_eq!(waiting(&clock), ["4"]);
    assert!(clock.states(100).is_empty(), "nothing plays");
    // What waits for its end goes on when it would have played out.
    assert_eq!(clock.next_change(0), Some(6000));
    let events = clock.advance(6000);
    assert!(player(&events).is_empty(), "{events:?}");
    assert_eq!(fired(&events)[0].event, TriggerEvent::MediaEnded);
    assert_eq!(waiting(&clock), ["4"], "it still waits for a press");
}

#[test]
fn an_online_medium_of_no_known_length_is_over_at_once() {
    let d = online(&video(4, "", ""), "", "");
    let call = TimedCall {
        length: None,
        ..triggered(0, 0.0, MediaCall::PlayFrom(0.0))
    };
    let mut clock = clock_of(&d, vec![call]);
    clock.trigger(0, 0, 0);
    let events = clock.advance(0);
    let told: Vec<&TriggerEvent> = fired(&events).into_iter().map(|f| &f.event).collect();
    assert_eq!(told, [&TriggerEvent::MediaBegan, &TriggerEvent::MediaEnded]);
}

#[test]
fn a_press_on_a_waiting_medium_plays_it_and_no_later_call_starts_it_again() {
    let clicks = [
        call(10, 4, "playFrom(0.0)", 6000, "clickEffect"),
        call(20, 4, "playFrom(0.0)", 6000, "clickEffect"),
    ];
    let d = online(&video(4, "", ""), "", &timing(&clicks, ""));
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    clock.toggle("4", 100);
    assert_eq!(starts(&clock.advance(100)), 1);
    assert!(waiting(&clock).is_empty());
    clock.step(2, 200);
    let events = clock.advance(200);
    assert!(player(&events).is_empty(), "it plays on: {events:?}");
    // Stopped, it waits for the next press, and the calls to come start nothing.
    clock.stop_media(&id("4"), 300);
    clock.advance(300);
    assert_eq!(waiting(&clock), ["4"]);
    clock.step(2, 400);
    assert_eq!(starts(&clock.advance(400)), 0);
}

#[test]
fn a_trigger_sequence_plays_an_online_medium_once_and_only_for_a_press_on_it() {
    let d = online(&video(4, "", ""), "", "");
    let calls = vec![
        triggered(0, 0.0, MediaCall::TogglePause),
        triggered(0, 1000.0, MediaCall::Stop),
        triggered(0, 2000.0, MediaCall::PlayFrom(0.0)),
        triggered(1, 0.0, MediaCall::PlayFrom(0.0)),
    ];
    let click = |click: usize| MediaCue::Trigger { sequence: 0, click };
    // A recording, or a press on another shape, starts the sequence.
    for pressed in [None, Some("5")] {
        let mut clock = clock_of(&d, calls.clone());
        if let Some(spid) = pressed {
            clock.pressed(spid);
        }
        clock.cue(click(0), 0, 0);
        assert_eq!(starts(&clock.advance(5000)), 0, "{pressed:?}");
        assert_eq!(waiting(&clock), ["4"]);
    }
    let mut clock = clock_of(&d, calls);
    clock.pressed("4");
    clock.cue(click(0), 0, 0);
    assert_eq!(starts(&clock.advance(500)), 1, "the press plays it");
    assert_eq!(starts(&clock.advance(5000)), 0, "one press, one start");
    // The press is over: the sequence going on by itself plays nothing.
    clock.pressed("4");
    clock.advance(6000);
    clock.cue(click(1), 0, 7000);
    assert_eq!(starts(&clock.advance(7000)), 0);
}

#[test]
fn a_delayed_play_after_a_press_on_the_medium_comes_at_its_time() {
    let d = online(&video(4, "", ""), "", "");
    let calls = vec![triggered(0, 1000.0, MediaCall::PlayFrom(0.0))];
    let mut clock = clock_of(&d, calls);
    clock.pressed("4");
    clock.trigger(0, 0, 0);
    assert_eq!(starts(&clock.advance(500)), 0);
    assert_eq!(starts(&clock.advance(1000)), 1);
}

#[test]
fn a_medium_waits_only_while_its_step_and_its_slide_are_shown() {
    let clicks = [call(10, 4, "playFrom(0.0)", 6000, "clickEffect")];
    let d = online(&video(4, "", ""), "", &timing(&clicks, ""));
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    clock.cue(MediaCue::TakenBack(1), 0, 100);
    assert!(!clock.waits("4"), "its step was taken back");
    clock.step(1, 200);
    clock.advance(200);
    assert!(clock.waits("4"));
    clock.enter(0, SlideSound::read(&d, 0), Vec::new(), 300);
    assert!(!clock.waits("4"), "the slide was left");
    // An edit that takes the medium off the slide takes its wait with it.
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    clock.update(0, SlideSound::default(), Vec::new());
    assert!(!clock.waits("4"));
}

#[test]
fn an_effects_sound_at_a_web_address_never_plays() {
    let looped = r#"<p:transition><p:sndAc><p:stSnd loop="1"><p:snd r:embed="rIdS"/></p:stSnd></p:sndAc></p:transition>"#;
    let link = r#"<a:hlinkClick r:id="" action="ppaction://noaction"><a:snd r:embed="rIdS"/></a:hlinkClick>"#;
    let d = online(
        &video(4, "", link),
        looped,
        &timing(&[sounding(10, false)], ""),
    );
    let sound = SlideSound::read(&d, 0);
    assert!(sound.transition.is_some() && sound.effect_sounds.contains_key("rIdS"));
    let mut clock = clock_on(&d, 0);
    clock.link("4", false, 100);
    clock.link("4", true, 100);
    let events = clock.advance(5000);
    assert!(player(&events).is_empty(), "{events:?}");
    assert!(waiting(&clock).is_empty());
}

#[test]
fn the_player_of_an_online_medium_is_the_mediums() {
    let d = online(&video(4, "", ""), "", "");
    let mut clock = clock_of(&d, Vec::new());
    clock.toggle("4", 0);
    let events = clock.advance(0);
    assert!(matches!(
        player(&events)[..],
        [PlayerCommand::Start { id: PlayerId::Media { slide: 0, spid }, source, .. }]
            if spid == "4" && source.online()
    ));
}
