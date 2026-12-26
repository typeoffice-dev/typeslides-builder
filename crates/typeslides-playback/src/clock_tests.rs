//! Media (`sound.rs`, `clock.rs`): the media objects and nodes a slide states, the media calls
//! of its timing, and the clock that plays them on the show clock.

use std::iter;
use std::sync::Arc;

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typeslides_model::deck::{Deck, Slide};

use crate::clock::{MAX_SOUNDS, MAX_VIDEOS};
use crate::media_length::wav_length_ms;
use crate::stage_tests::Running;
use crate::tests::{deck, effect, slide_xml};
use crate::{
    At, CallPlace, Cues, EffectSound, Fired, Heard, LONGEST_MS, MediaCall, MediaClock, MediaCue,
    MediaEnds, MediaEvent, MediaKind, MediaObject, MediaSource, PlannedSound, PlayerCommand,
    PlayerId, ShowPlan, SlideSound, SlideTimeline, SoundPlan, TimedCall, TransitionSound,
    TriggerEvent, narration_end,
};

/// A video picture `spid` whose media is `rIdM` and whose poster is `rIdP`, with `media`
/// inside `p14:media` and `link` the hyperlink of its `p:cNvPr`.
pub(crate) fn video(spid: u32, media: &str, link: &str) -> String {
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="{spid}" name="Clip {spid}">{link}</p:cNvPr><p:cNvPicPr/><p:nvPr><a:videoFile r:link="rIdV"/><p:extLst><p:ext uri="{{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}}"><p14:media r:embed="rIdM">{media}</p14:media></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="2540000" cy="1905000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    )
}

/// A `p:cmd` effect playing media `spid` with `cmd`, its node lasting `dur` ms.
pub(crate) fn call(id: u32, spid: u32, cmd: &str, dur: u32, node_type: &str) -> String {
    effect(
        id,
        1,
        "mediacall",
        node_type,
        &format!(
            r#"<p:cmd type="call" cmd="{cmd}"><p:cBhvr><p:cTn id="{}" dur="{dur}" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd>"#,
            id + 1
        ),
    )
}

/// A slide timing of main sequence clicks `clicks` (each the effects of one click) and the
/// media nodes `nodes` under the root.
pub(crate) fn timing(clicks: &[String], nodes: &str) -> String {
    let mut body = String::new();
    for (i, effects) in clicks.iter().enumerate() {
        let id = 100 + i * 10;
        body.push_str(&format!(
            r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
            id + 1
        ));
    }
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{body}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>{nodes}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
    )
}

fn node(spid: u32, attrs: &str, repeat: &str) -> String {
    format!(
        r#"<p:video><p:cMediaNode {attrs}><p:cTn id="90" fill="hold" display="0" {repeat}><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:video>"#
    )
}

/// `deck` with the media relationships of slide `index`: `rIdM` the clip, `rIdV` its link,
/// `rIdS` a sound, `rIdT` a caption track.
fn with_rels(mut deck: Deck, index: usize) -> Deck {
    let mut slide = Slide::clone(&deck.slides[index]);
    for (id, kind, target) in [
        ("rIdM", RelKind::Media, "ppt/media/media1.mp4"),
        ("rIdV", RelKind::Video, "ppt/media/media1.mp4"),
        ("rIdS", RelKind::Audio, "ppt/media/audio1.wav"),
        ("rIdT", RelKind::Track, "ppt/media/track1.vtt"),
    ] {
        slide.rels.push(Relationship {
            id: id.into(),
            kind,
            target: RelTarget::Asset(target.into()),
        });
    }
    deck.slides[index] = slide.shared();
    deck
}

pub(crate) fn media_deck(tree: &str, transition: &str, timing: &str) -> Deck {
    with_rels(deck(&[slide_xml(tree, "FFFFFF", transition, timing)]), 0)
}

const CLIP: &str = "ppt/media/media1.mp4";

pub(crate) fn id(spid: &str) -> PlayerId {
    PlayerId::Media {
        slide: 0,
        spid: spid.into(),
    }
}

#[test]
fn a_media_call_is_read_into_the_timeline_and_reported_nowhere() {
    let d = media_deck(
        &video(4, "", ""),
        "",
        &timing(&[call(10, 4, "playFrom(1.5)", 6000, "clickEffect")], ""),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    assert_eq!(
        tl.media_calls(),
        vec![TimedCall {
            place: CallPlace::Step(1),
            at: 0.0,
            spid: "4".into(),
            call: MediaCall::PlayFrom(1500.0),
            length: Some(6000.0),
        }]
    );
    assert_eq!(tl.steps(), 2);
    assert_eq!(
        tl.step_end(1),
        Some(6000),
        "the step lasts as long as the file plays"
    );
}

#[test]
fn every_media_call_reads_and_another_command_is_reported() {
    assert_eq!(MediaCall::parse("play"), Some(MediaCall::PlayFrom(0.0)));
    assert_eq!(
        MediaCall::parse("playFrom(0.0)"),
        Some(MediaCall::PlayFrom(0.0))
    );
    assert_eq!(
        MediaCall::parse("togglePause"),
        Some(MediaCall::TogglePause)
    );
    assert_eq!(MediaCall::parse("pause"), Some(MediaCall::Pause));
    assert_eq!(MediaCall::parse("resume"), Some(MediaCall::Resume));
    assert_eq!(MediaCall::parse("stop"), Some(MediaCall::Stop));
    assert_eq!(
        MediaCall::parse("playFromBookmark(Part (2))"),
        Some(MediaCall::PlayFromBookmark("Part (2)".into()))
    );
    assert_eq!(MediaCall::parse("playFromBookmark(two"), None);
    assert_eq!(MediaCall::parse("playFrom(-1)"), None);
    assert_eq!(MediaCall::parse("seek(3)"), None);
    let verb = effect(
        10,
        1,
        "verb",
        "clickEffect",
        r#"<p:cmd type="verb" cmd="0"><p:cBhvr><p:cTn id="11" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="4"/></p:tgtEl></p:cBhvr></p:cmd>"#,
    );
    let d = media_deck(&video(4, "", ""), "", &timing(&[verb], ""));
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.media_calls().is_empty());
    assert_eq!(tl.unplayed().len(), 1, "{:?}", tl.unplayed());
}

#[test]
fn the_sound_of_a_slide_reads_its_media_object_and_node() {
    let media = r#"<p14:trim st="1s" end="500"/><p14:fade in="250" out="0.5s"/><p14:bmkLst><p14:bmk name="Late" time="3000"/><p14:bmk name="Early" time="1.2s"/></p14:bmkLst><p14:extLst><p:ext uri="{3AFAAA56-56D3-431D-BCD4-E75A35582382}"><p173:tracksInfo xmlns:p173="http://schemas.microsoft.com/office/powerpoint/2017/3/main" displayLoc="media"><p173:trackLst><p173:track id="{6F9619FF-8B86-D011-B42D-00C04FC964FF}" label="English" lang="en-US" r:embed="rIdT"/></p173:trackLst></p173:tracksInfo></p:ext></p14:extLst>"#;
    let d = media_deck(
        &video(4, media, ""),
        "",
        &timing(
            &[],
            &node(
                4,
                r#"vol="80000" mute="1" numSld="3" showWhenStopped="0""#,
                r#"repeatCount="indefinite""#,
            )
            .replace("<p:video>", r#"<p:video fullScrn="1">"#),
        ),
    );
    let sound = SlideSound::read(&d, 0);
    let clip = &sound.media["4"];
    assert_eq!(clip.kind, MediaKind::Video);
    assert_eq!(clip.source, MediaSource::Embedded(CLIP.into()));
    assert_eq!(clip.trim, (1000.0, 500.0));
    assert_eq!(clip.fade, (250.0, 500.0));
    let names: Vec<(&str, f64)> = clip
        .bookmarks
        .iter()
        .map(|b| (b.name.as_str(), b.at))
        .collect();
    assert_eq!(names, vec![("Early", 1200.0), ("Late", 3000.0)]);
    assert_eq!(clip.captions.len(), 1);
    assert_eq!(clip.captions[0].label, "English");
    assert_eq!(clip.captions[0].lang.as_deref(), Some("en-US"));
    assert_eq!(
        clip.captions[0].source,
        MediaSource::Embedded("ppt/media/track1.vtt".into())
    );
    assert!((clip.volume - 0.8).abs() < 1e-9);
    assert!(clip.mute);
    assert_eq!(clip.slides, 3);
    assert!(!clip.shown_when_stopped);
    assert!(clip.full_screen);
    assert_eq!(clip.plays, None);
}

#[test]
fn a_media_node_stating_nothing_takes_the_schema_defaults() {
    let d = media_deck(&video(4, "", ""), "", &timing(&[], &node(4, "", "")));
    let clip = &SlideSound::read(&d, 0).media["4"];
    assert!((clip.volume - 0.5).abs() < 1e-9, "vol defaults to 50%");
    assert!(!clip.mute);
    assert_eq!(clip.slides, 1);
    assert!(clip.shown_when_stopped);
    assert_eq!(clip.plays, Some(1.0));
    assert_eq!(clip.trim, (0.0, 0.0));
}

#[test]
fn the_transition_sound_and_the_hyperlink_feedback_are_read() {
    let link = r#"<a:hlinkClick r:id="" action="ppaction://media" highlightClick="1"><a:snd r:embed="rIdS" name="click.wav"/></a:hlinkClick><a:hlinkHover r:id="" action="ppaction://noaction" endSnd="1"/>"#;
    let transition = r#"<p:transition><p:sndAc><p:stSnd loop="1"><p:snd r:embed="rIdS" name="chime.wav"/></p:stSnd></p:sndAc></p:transition>"#;
    let d = media_deck(&video(4, "", link), transition, "");
    let sound = SlideSound::read(&d, 0);
    match &sound.transition {
        Some(TransitionSound::Start(s)) => {
            assert!(s.looped);
            assert_eq!(s.name.as_deref(), Some("chime.wav"));
            assert_eq!(
                s.source,
                MediaSource::Embedded("ppt/media/audio1.wav".into())
            );
        }
        other => panic!("a start sound, not {other:?}"),
    }
    let click = &sound.clicks["4"];
    assert!(click.highlight && click.media && !click.stops_sound);
    assert_eq!(
        click.sound.as_ref().map(|s| &s.source),
        Some(&MediaSource::Embedded("ppt/media/audio1.wav".into()))
    );
    assert!(sound.hovers["4"].stops_sound);
    let stop = r#"<p:transition><p:sndAc><p:endSnd/></p:sndAc></p:transition>"#;
    let d = media_deck(&video(4, "", ""), stop, "");
    assert_eq!(
        SlideSound::read(&d, 0).transition,
        Some(TransitionSound::Stop)
    );
}

#[test]
fn a_cameo_placeholder_is_read_as_a_camera_feed() {
    let cameo = r#"<p:pic><p:nvPicPr><p:cNvPr id="7" name="Camera 6"/><p:cNvPicPr/><p:nvPr><p:ph idx="13"><p:extLst><p:ext uri="{36D7E6B4-6F1F-4D5E-8C1D-7D9F0D0A7F14}"><p232:phTypeExt xmlns:p232="http://schemas.microsoft.com/office/powerpoint/2023/02/main"><p232:type><p232:cameo/></p232:type></p232:phTypeExt></p:ext></p:extLst></p:ph></p:nvPr></p:nvPicPr><p:blipFill/><p:spPr/></p:pic>"#;
    let d = media_deck(cameo, "", "");
    assert_eq!(SlideSound::read(&d, 0).cameos, vec!["7".to_string()]);
}

/// A clock on slide 0 of `d` at show time `now`, step 1 started at `now`.
pub(crate) fn clock_on(d: &Deck, now: u64) -> MediaClock {
    let tl = SlideTimeline::read(d, 0).expect("reads");
    let mut clock = MediaClock::new(false);
    clock.enter(0, SlideSound::read(d, 0), tl.media_calls(), now);
    clock.step(0, now);
    clock.step(1, now);
    clock
}

pub(crate) fn player(events: &[MediaEvent]) -> Vec<&PlayerCommand> {
    events
        .iter()
        .filter_map(|e| match e {
            MediaEvent::Player(c) => Some(c),
            MediaEvent::Fired { .. } | MediaEvent::GaveWay => None,
        })
        .collect()
}

pub(crate) fn fired(events: &[MediaEvent]) -> Vec<&Fired> {
    events
        .iter()
        .filter_map(|e| match e {
            MediaEvent::Fired { fired, .. } => Some(fired),
            MediaEvent::Player(_) | MediaEvent::GaveWay => None,
        })
        .collect()
}

#[test]
fn a_play_call_starts_at_the_trim_with_the_faded_volume_and_stops_at_the_trimmed_end() {
    let media = r#"<p14:trim st="1000" end="1000"/><p14:fade in="1000" out="1000"/>"#;
    let d = media_deck(
        &video(4, media, ""),
        "",
        &timing(
            &[call(10, 4, "playFrom(0.0)", 6000, "clickEffect")],
            &node(4, r#"vol="80000""#, ""),
        ),
    );
    let mut clock = clock_on(&d, 10_000);
    let start = clock.advance(10_000);
    assert_eq!(
        player(&start),
        vec![&PlayerCommand::Start {
            id: id("4"),
            source: MediaSource::Embedded(CLIP.into()),
            kind: MediaKind::Video,
            from: 1000.0,
            gain: 0.0,
            looped: false,
            full_screen: false,
            captions: Arc::default(),
        }],
        "the file plays from the trim's start, silent at the fade's start"
    );
    // Halfway through the fade in: 80% of the file's amplitude times one half.
    let half = clock.advance(10_500);
    assert_eq!(
        player(&half),
        vec![&PlayerCommand::Gain {
            id: id("4"),
            gain: 0.4
        }]
    );
    let states = clock.states(12_000);
    assert_eq!(states[0].at, 3000.0);
    assert_eq!(states[0].span, (1000.0, Some(5000.0)));
    assert!((states[0].gain - 0.8).abs() < 1e-9);
    // The span is 4 s: it ends at 14 s, and so does its media node.
    assert_eq!(
        clock.next_change(13_100),
        Some(13_140),
        "the fade out asks for frames"
    );
    let end = clock.advance(14_000);
    assert!(player(&end).contains(&&PlayerCommand::Stop { id: id("4") }));
    assert_eq!(
        fired(&end),
        vec![&Fired {
            spid: "4".into(),
            event: TriggerEvent::MediaEnded
        }]
    );
    assert!(clock.states(14_000).is_empty());
}

#[test]
fn a_bookmark_fires_once_when_the_file_passes_it_and_again_after_a_repeat() {
    let media = r#"<p14:bmkLst><p14:bmk name="Here" time="1500"/></p14:bmkLst>"#;
    let d = media_deck(
        &video(4, media, ""),
        "",
        &timing(
            &[call(10, 4, "playFrom(0.0)", 2000, "clickEffect")],
            &node(4, "", r#"repeatCount="indefinite""#),
        ),
    );
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    assert_eq!(clock.next_change(0), Some(1500));
    assert!(fired(&clock.advance(1000)).is_empty());
    let here = Fired {
        spid: "4".into(),
        event: TriggerEvent::MediaBookmark("Here".into()),
    };
    assert_eq!(fired(&clock.advance(1600)), vec![&here]);
    assert!(fired(&clock.advance(1900)).is_empty(), "once per pass");
    let again = clock.advance(3600);
    assert_eq!(fired(&again), vec![&here], "the repeat passes it again");
    // An untrimmed file repeating without end is repeated by the player itself.
    assert!(
        !player(&again)
            .iter()
            .any(|c| matches!(c, PlayerCommand::Seek { .. })),
        "{again:?}"
    );
}

#[test]
fn a_media_nodes_beginning_and_end_are_told() {
    let d = media_deck(
        &video(4, "", ""),
        "",
        &timing(&[call(10, 4, "playFrom(0.0)", 2000, "clickEffect")], ""),
    );
    let told = |event: TriggerEvent| Fired {
        spid: "4".into(),
        event,
    };
    let mut clock = clock_on(&d, 0);
    assert_eq!(
        fired(&clock.advance(0)),
        vec![&told(TriggerEvent::MediaBegan)]
    );
    assert!(fired(&clock.advance(1999)).is_empty());
    assert_eq!(
        fired(&clock.advance(2000)),
        vec![&told(TriggerEvent::MediaEnded)]
    );
}

#[test]
fn a_media_node_ends_at_the_events_of_the_slide_it_names() {
    // PowerPoint writes these three for 「재생 중지: 클릭할 때」.
    let ends = |evts: &[&str]| {
        let conds: String = evts
            .iter()
            .map(|evt| {
                format!(r#"<p:cond evt="{evt}" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>"#)
            })
            .collect();
        node(4, "", "").replace(
            "</p:stCondLst></p:cTn>",
            &format!("</p:stCondLst><p:endCondLst>{conds}</p:endCondLst></p:cTn>"),
        )
    };
    let stops = |nodes: &str, cue: MediaCue| {
        let clicks = [call(10, 4, "playFrom(0.0)", 9000, "clickEffect")];
        let d = media_deck(&video(4, "", ""), "", &timing(&clicks, nodes));
        let mut clock = clock_on(&d, 0);
        clock.advance(0);
        clock.cue(cue, 0, 1000);
        let events = clock.advance(1000);
        player(&events).contains(&&PlayerCommand::Stop { id: id("4") })
    };
    let on_click = ends(&["onNext", "onPrev", "onStopAudio"]);
    assert!(stops(&on_click, MediaCue::Next));
    assert!(stops(&on_click, MediaCue::Previous));
    let after_slide = ends(&["onStopAudio"]);
    assert!(!stops(&after_slide, MediaCue::Next));
    assert!(!stops(&after_slide, MediaCue::Previous));
    assert!(!stops("", MediaCue::Next), "a node that states no end");
}

/// A clip of 4 s played by the slide's first click, whose media node ends when an effect stops the
/// sounds playing, and `call` 1500 ms into its step.
fn stopped_by(call: MediaCall) -> MediaClock {
    let conds = r#"<p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst>"#;
    let nodes = node(4, "", "").replace("</p:stCondLst>", &format!("</p:stCondLst>{conds}"));
    let clicks = [self::call(10, 4, "playFrom(0.0)", 4000, "clickEffect")];
    let d = media_deck(&video(4, "", ""), "", &timing(&clicks, &nodes));
    let mut calls = SlideTimeline::read(&d, 0).expect("reads").media_calls();
    calls.push(TimedCall {
        place: CallPlace::Step(1),
        at: 1500.0,
        spid: "4".into(),
        call,
        length: None,
    });
    let mut clock = MediaClock::new(false);
    clock.enter(0, SlideSound::read(&d, 0), calls, 0);
    clock.step(0, 0);
    clock.step(1, 0);
    clock.advance(0);
    clock
}

#[test]
fn a_media_a_command_stops_keeps_its_node_until_it_would_have_played_out() {
    let ended = Fired {
        spid: "4".into(),
        event: TriggerEvent::MediaEnded,
    };
    let silent = PlayerCommand::Stop { id: id("4") };
    for call in [MediaCall::Stop, MediaCall::StopSounds] {
        let mut clock = stopped_by(call.clone());
        let events = clock.advance(1500);
        assert_eq!(player(&events), vec![&silent], "{call:?}");
        assert!(fired(&events).is_empty(), "{call:?}");
        assert!(clock.states(1500).is_empty(), "{call:?}: it does not play");
        assert_eq!(clock.next_change(1500), Some(4000), "{call:?}");
        assert_eq!(fired(&clock.advance(4000)), vec![&ended], "{call:?}");
        assert_eq!(clock.next_change(4000), None, "{call:?}");
        // Played again meanwhile, it ends with that play.
        let mut again = stopped_by(call.clone());
        again.advance(1500);
        again.toggle("4", 2000);
        assert!(fired(&again.advance(5999)).iter().all(|f| **f != ended));
        assert_eq!(fired(&again.advance(6000)), vec![&ended], "{call:?}");
    }
    // A stop of the media controls, recorded, ends the node.
    let mut clock = stopped_by(MediaCall::End);
    let events = clock.advance(1500);
    assert_eq!(player(&events), vec![&silent]);
    assert_eq!(fired(&events), vec![&ended]);
}

#[test]
fn going_back_stops_the_media_of_the_steps_taken_back_alone() {
    let play = |id: u32, spid: u32| call(id, spid, "playFrom(0.0)", 9000, "clickEffect");
    let clips = video(4, "", "") + &video(5, "", "");
    let d = media_deck(&clips, "", &timing(&[play(10, 4), play(20, 5)], ""));
    let mut clock = clock_on(&d, 0);
    clock.cue(MediaCue::Step(2), 0, 1000);
    clock.advance(1000);
    assert_eq!(clock.states(1500).len(), 2);
    clock.cue(MediaCue::Previous, 0, 2000);
    clock.cue(MediaCue::TakenBack(2), 0, 2000);
    assert_eq!(
        player(&clock.advance(2000)),
        vec![&PlayerCommand::Stop { id: id("5") }]
    );
    let states = clock.states(2500);
    assert_eq!(states.len(), 1);
    assert_eq!((&states[0].id, states[0].at), (&id("4"), 2500.0));
    // The step played again calls its media anew.
    clock.cue(MediaCue::Step(2), 0, 3000);
    assert!(matches!(
        player(&clock.advance(3000))[..],
        [PlayerCommand::Start { from, .. }] if *from == 0.0
    ));
}

#[test]
fn a_step_the_show_comes_to_late_plays_its_media_from_where_it_has_come() {
    let play = call(10, 4, "playFrom(0.0)", 9000, "clickEffect");
    let d = media_deck(&video(4, "", ""), "", &timing(&[play], ""));
    let come_to = |ago: u32, now: u64| {
        let calls = SlideTimeline::read(&d, 0).expect("reads").media_calls();
        let mut clock = MediaClock::new(false);
        clock.enter(0, SlideSound::read(&d, 0), calls, now - u64::from(ago));
        clock.cue(MediaCue::Stands(1), ago, now);
        let events = clock.advance(now);
        let starts: Vec<f64> = player(&events)
            .into_iter()
            .filter_map(|command| match command {
                PlayerCommand::Start { from, .. } => Some(*from),
                _ => None,
            })
            .collect();
        let at: Vec<f64> = clock.states(now).iter().map(|state| state.at).collect();
        (starts, at)
    };
    assert_eq!(come_to(2000, 5000), (vec![2000.0], vec![2000.0]));
    // One that has played out by then would start at its end and stop at once: no player is opened.
    assert_eq!(come_to(9500, 10_000), (vec![], vec![]));
}

#[test]
fn a_call_beside_the_sequences_comes_from_the_slides_start_through_its_steps() {
    let beside = format!(
        r#"<p:par><p:cTn id="80" fill="hold"><p:stCondLst><p:cond delay="1500"/></p:stCondLst><p:childTnLst>{}</p:childTnLst></p:cTn></p:par>"#,
        call(82, 4, "playFrom(0.0)", 2000, "withEffect")
    );
    let step = effect(10, 1, "mediacall", "clickEffect", "");
    let d = media_deck(&video(4, "", ""), "", &timing(&[step], &beside));
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let calls = tl.media_calls();
    assert_eq!(
        calls.iter().map(|c| (c.place, c.at)).collect::<Vec<_>>(),
        vec![(CallPlace::Slide, 1500.0)]
    );
    let mut clock = MediaClock::new(false);
    clock.enter(0, SlideSound::read(&d, 0), calls, 0);
    clock.cue(MediaCue::Step(0), 0, 0);
    clock.cue(MediaCue::Step(1), 0, 1000);
    assert!(player(&clock.advance(1499)).is_empty());
    assert!(matches!(
        player(&clock.advance(1500))[..],
        [PlayerCommand::Start { .. }]
    ));
}

#[test]
fn toggle_pause_plays_pauses_and_resumes_where_it_stopped() {
    let d = media_deck(&video(4, "", ""), "", &timing(&[], ""));
    let mut clock = clock_on(&d, 0);
    clock.toggle("4", 100);
    assert!(matches!(
        player(&clock.advance(100))[..],
        [PlayerCommand::Start { from, .. }] if *from == 0.0
    ));
    clock.toggle("4", 1100);
    assert_eq!(
        player(&clock.advance(1100)),
        vec![&PlayerCommand::Pause {
            id: id("4"),
            at: 1000.0
        }]
    );
    assert!(clock.states(5000)[0].paused);
    clock.toggle("4", 5000);
    assert_eq!(
        player(&clock.advance(5000)),
        vec![&PlayerCommand::Resume {
            id: id("4"),
            from: 1000.0
        }]
    );
    assert_eq!(clock.states(5500)[0].at, 1500.0);
}

#[test]
fn a_command_to_a_bookmark_plays_the_medium_from_there() {
    let media = r#"<p14:bmkLst><p14:bmk name="two" time="2000"/><p14:bmk name="six" time="6000"/></p14:bmkLst>"#;
    // One command a click, a second after the other; what the last one makes the player do, and
    // where the medium is half a second later.
    let after = |commands: &[&str]| {
        let clicks: Vec<String> = commands
            .iter()
            .zip((10..).step_by(10))
            .map(|(cmd, id)| {
                let ms = if cmd.starts_with("playFrom(") {
                    10_000
                } else {
                    1
                };
                call(id, 4, cmd, ms, "clickEffect")
            })
            .collect();
        let d = media_deck(&video(4, media, ""), "", &timing(&clicks, ""));
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
        let mut clock = clock_on(&d, 0);
        let mut now = 0;
        for step in 2..=commands.len() {
            now += 1000;
            clock.advance(now);
            clock.step(step, now);
        }
        let sent: Vec<PlayerCommand> = player(&clock.advance(now)).into_iter().cloned().collect();
        let at = clock.states(now + 500).first().map(|s| (s.at, s.paused));
        (sent, at)
    };
    let to = |to: f64| PlayerCommand::Seek { id: id("4"), to };

    let (silent, at) = after(&["playFromBookmark(two)"]);
    assert!(matches!(silent[..], [PlayerCommand::Start { from, .. }] if from == 2000.0));
    assert_eq!(at, Some((2500.0, false)));

    let (playing, at) = after(&["playFrom(0.0)", "playFromBookmark(six)"]);
    assert_eq!(playing, [to(6000.0)]);
    assert_eq!(at, Some((6500.0, false)));

    let (paused, at) = after(&["playFrom(0.0)", "togglePause", "playFromBookmark(six)"]);
    let resumed = PlayerCommand::Resume {
        id: id("4"),
        from: 6000.0,
    };
    assert_eq!(paused, [to(6000.0), resumed]);
    assert_eq!(at, Some((6500.0, false)));

    // It has played out by then: the file is 10 s long.
    let (over, at) = after(&["playFrom(9.5)", "playFromBookmark(two)"]);
    assert!(matches!(over[..], [PlayerCommand::Start { from, .. }] if from == 2000.0));
    assert_eq!(at, Some((2500.0, false)));

    // A name is a bookmark's only as it is written, letter case included.
    for unknown in ["nine", "TWO", ""] {
        let unknown = format!("playFromBookmark({unknown})");
        let (unnamed, at) = after(&["playFrom(0.0)", &unknown]);
        assert!(unnamed.is_empty(), "{unknown}: {unnamed:?}");
        assert_eq!(at, Some((1500.0, false)), "{unknown}: it plays on");
        assert_eq!(after(&[&unknown]).1, None, "{unknown}: it stays silent");
    }
}

#[test]
fn media_plays_across_its_slides_and_stops_on_the_slide_after() {
    let slide = |nodes: &str, clicks: &[String]| {
        slide_xml(&video(4, "", ""), "FFFFFF", "", &timing(clicks, nodes))
    };
    let d = deck(&[
        slide(
            &node(4, r#"numSld="2""#, ""),
            &[call(10, 4, "playFrom(0.0)", 60_000, "clickEffect")],
        ),
        slide("", &[]),
        slide("", &[]),
    ]);
    let d = with_rels(with_rels(with_rels(d, 0), 1), 2);
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    clock.enter(1, SlideSound::read(&d, 1), Vec::new(), 1000);
    assert!(
        player(&clock.advance(1000)).is_empty(),
        "the second slide plays on"
    );
    assert_eq!(clock.states(1000).len(), 1);
    clock.enter(2, SlideSound::read(&d, 2), Vec::new(), 2000);
    assert_eq!(
        player(&clock.advance(2000)),
        vec![&PlayerCommand::Stop { id: id("4") }],
        "stopped, without a fade, as the third slide starts"
    );
}

#[test]
fn a_transition_sound_starts_with_the_transition_and_a_looping_one_stops_at_the_next_sound_event() {
    let looped = r#"<p:transition><p:sndAc><p:stSnd loop="1"><p:snd r:embed="rIdS"/></p:stSnd></p:sndAc></p:transition>"#;
    let stop = r#"<p:transition><p:sndAc><p:endSnd/></p:sndAc></p:transition>"#;
    let d = deck(&[
        slide_xml("", "FFFFFF", looped, ""),
        slide_xml("", "FFFFFF", "", ""),
        slide_xml("", "FFFFFF", stop, ""),
    ]);
    let d = with_rels(with_rels(with_rels(d, 0), 1), 2);
    let mut clock = MediaClock::new(false);
    clock.enter(0, SlideSound::read(&d, 0), Vec::new(), 0);
    let sound = PlayerId::Transition { slide: 0 };
    assert!(matches!(
        player(&clock.advance(0))[..],
        [PlayerCommand::Start { id, looped: true, .. }] if *id == sound
    ));
    clock.enter(1, SlideSound::read(&d, 1), Vec::new(), 1000);
    assert!(
        player(&clock.advance(1000)).is_empty(),
        "a transition without a sound plays it on"
    );
    clock.enter(2, SlideSound::read(&d, 2), Vec::new(), 2000);
    assert_eq!(
        player(&clock.advance(2000)),
        vec![&PlayerCommand::Stop { id: sound }]
    );
}

#[test]
fn a_hyperlink_sound_plays_on_the_click() {
    let link = r#"<a:hlinkClick r:id="" action="ppaction://noaction"><a:snd r:embed="rIdS"/></a:hlinkClick>"#;
    let d = media_deck(&video(4, "", link), "", "");
    let mut clock = clock_on(&d, 0);
    clock.link("4", false, 50);
    assert!(matches!(
        player(&clock.advance(50))[..],
        [PlayerCommand::Start {
            id: PlayerId::Link { .. },
            looped: false,
            ..
        }]
    ));
}

#[test]
fn a_narration_plays_only_when_the_show_plays_narrations() {
    let tree = video(4, "", "");
    let nodes = r#"<p:audio isNarration="1"><p:cMediaNode vol="80000" showWhenStopped="0"><p:cTn id="90" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="4"/></p:tgtEl></p:cMediaNode></p:audio>"#;
    let d = media_deck(
        &tree,
        "",
        &timing(&[call(10, 4, "playFrom(0.0)", 5000, "clickEffect")], nodes),
    );
    let mut off = clock_on(&d, 0);
    assert!(player(&off.advance(0)).is_empty());
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let mut on = MediaClock::new(true);
    on.enter(0, SlideSound::read(&d, 0), tl.media_calls(), 0);
    on.step(1, 0);
    assert_eq!(player(&on.advance(0)).len(), 1);
}

#[test]
fn a_narration_whose_play_command_states_a_millisecond_plays_to_the_end_of_its_file() {
    // The play command PowerPoint for Mac writes for a recording.
    let nodes = r#"<p:audio isNarration="1"><p:cMediaNode vol="80000" showWhenStopped="0"><p:cTn id="90" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="4"/></p:tgtEl></p:cMediaNode></p:audio>"#;
    let play = call(10, 4, "playFrom(0.0)", 1, "afterEffect");
    let d = media_deck(
        &video(4, r#"<p14:trim end="500"/>"#, ""),
        "",
        &timing(&[play], nodes),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let playing = || {
        let mut clock = MediaClock::new(true);
        clock.enter(0, SlideSound::read(&d, 0), tl.media_calls(), 0);
        clock.step(1, 0);
        assert!(
            matches!(
                player(&clock.advance(100))[..],
                [PlayerCommand::Start { .. }]
            ),
            "it starts, and nothing stops it"
        );
        clock
    };
    // Its file ends where its player says.
    let mut clock = playing();
    assert!(player(&clock.advance(3000)).is_empty());
    clock.ended(&id("4"), 3400);
    assert!(clock.states(3400).is_empty());
    // The length the player reports ends it less its trim.
    let mut clock = playing();
    clock.set_length(&id("4"), 4000.0);
    assert!(player(&clock.advance(3400)).is_empty());
    assert!(matches!(
        player(&clock.advance(3500))[..],
        [PlayerCommand::Stop { .. }]
    ));
}

#[test]
fn a_media_object_hidden_while_stopped_is_drawn_while_its_play_command_plays() {
    let d = media_deck(
        &video(4, "", ""),
        "",
        &timing(
            &[call(10, 4, "playFrom(0.0)", 2000, "clickEffect")],
            &node(4, r#"showWhenStopped="0""#, ""),
        ),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(!tl.state(&At::step(0, 0)).shapes["4"].visible);
    assert!(tl.state(&At::step(1, 500)).shapes["4"].visible);
    assert!(!tl.state(&At::step(1, 2500)).shapes["4"].visible);
}

#[test]
fn a_bookmark_trigger_fired_by_the_clock_starts_its_sequence() {
    let media = r#"<p14:bmkLst><p14:bmk name="B" time="500"/></p14:bmkLst>"#;
    let trigger = r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="50" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onMediaBookmark" delay="0"><p:tgtEl><p14:bmkTgt spid="4" bmkName="B"/></p:tgtEl></p:cond></p:stCondLst><p:childTnLst><p:par><p:cTn id="51" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>"#;
    let d = media_deck(
        &video(4, media, ""),
        "",
        &timing(
            &[call(10, 4, "playFrom(0.0)", 2000, "clickEffect")],
            trigger,
        ),
    );
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    let events = clock.advance(600);
    let mut show = Running::on(&d);
    let heard: Vec<Heard> = fired(&events)
        .into_iter()
        .map(|f| show.plan.fire(&show.at, &mut show.route, f))
        .collect();
    assert_eq!(heard, [Heard::Taken], "the bookmark starts the sequence");
}

#[test]
fn the_controls_set_the_volume_and_mute_and_an_edit_keeps_what_plays() {
    let d = media_deck(
        &video(4, "", ""),
        "",
        &timing(
            &[call(10, 4, "playFrom(0.0)", 9000, "clickEffect")],
            &node(4, r#"vol="80000""#, ""),
        ),
    );
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    clock.set_volume(&id("4"), 0.25, 100);
    assert_eq!(
        player(&clock.advance(100)),
        vec![&PlayerCommand::Gain {
            id: id("4"),
            gain: 0.25
        }]
    );
    clock.set_mute(&id("4"), true, 200);
    assert_eq!(
        player(&clock.advance(200)),
        vec![&PlayerCommand::Gain {
            id: id("4"),
            gain: 0.0
        }]
    );
    let state = &clock.states(200)[0];
    assert!(state.mute && (state.volume - 0.25).abs() < 1e-9);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    clock.update(0, SlideSound::read(&d, 0), tl.media_calls());
    assert!(
        player(&clock.advance(300)).is_empty(),
        "an edit stops nothing"
    );
    assert_eq!(clock.states(300).len(), 1);
}

#[test]
fn a_toggle_command_lasting_a_ms_plays_the_media_on_without_a_length() {
    // PowerPoint writes a video's togglePause with dur="1": a ms, not the file's length.
    let d = media_deck(
        &video(4, "", ""),
        "",
        &timing(
            &[call(10, 4, "togglePause", 1, "clickEffect")],
            &node(4, "", ""),
        ),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(tl.media_calls()[0].length, None);
    let mut clock = clock_on(&d, 0);
    assert_eq!(player(&clock.advance(0)).len(), 1, "it starts");
    assert!(player(&clock.advance(5000)).is_empty(), "and plays on");
    assert_eq!(clock.states(5000)[0].at, 5000.0);
}

#[test]
fn a_length_the_player_reports_trims_a_media_no_play_command_measured() {
    let media = r#"<p14:trim st="0" end="1000"/>"#;
    let d = media_deck(
        &video(4, media, ""),
        "",
        &timing(
            &[call(10, 4, "togglePause", 1, "clickEffect")],
            &node(4, "", ""),
        ),
    );
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    assert_eq!(clock.states(0)[0].span, (0.0, None));
    clock.set_length(&id("4"), 4000.0);
    assert_eq!(clock.states(0)[0].span, (0.0, Some(3000.0)));
    let end = clock.advance(3000);
    assert!(
        player(&end).contains(&&PlayerCommand::Stop { id: id("4") }),
        "{end:?}"
    );
}

#[test]
fn media_times_a_crafted_deck_states_out_of_range_are_bounded_and_the_clock_never_overflows() {
    // A number too long to hold reads as infinity; a large number of hours is finite but past
    // what the clock keeps.
    let endless = "9".repeat(400);
    let media = format!(
        r#"<p14:trim st="{endless}" end="{endless}h"/><p14:fade in="{endless}" out="99999999999h"/><p14:bmkLst><p14:bmk name="Never" time="{endless}"/><p14:bmk name="Far" time="99999999999h"/></p14:bmkLst>"#
    );
    let d = media_deck(
        &video(4, &media, ""),
        "",
        &timing(
            &[call(10, 4, "playFrom(0.0)", 6000, "clickEffect")],
            &node(4, "", r#"repeatCount="indefinite""#),
        ),
    );
    let sound = SlideSound::read(&d, 0);
    let object = &sound.media["4"];
    assert_eq!(object.trim, (0.0, 0.0), "a time that does not read is 0");
    assert_eq!(object.fade, (0.0, LONGEST_MS));
    let bookmarks: Vec<(&str, f64)> = object
        .bookmarks
        .iter()
        .map(|b| (b.name.as_str(), b.at))
        .collect();
    assert_eq!(bookmarks, vec![("Far", LONGEST_MS)]);

    let now = u64::MAX - 1000;
    let mut clock = clock_on(&d, now);
    clock.advance(now);
    let next = clock.next_change(now).expect("the fade asks for frames");
    assert!(next > now);
    clock.advance(u64::MAX);
    assert_eq!(clock.next_change(u64::MAX), Some(u64::MAX));

    assert_eq!(
        MediaCall::parse("playFrom(1e306)"),
        Some(MediaCall::PlayFrom(LONGEST_MS))
    );
    let cues =
        Cues::parse("WEBVTT\n\ninf:00:00.000 --> 00:00:01.000\nx\n\n00:00.000 --> 00:01.000\ny");
    assert_eq!(
        cues.0.len(),
        1,
        "a cue timed `inf` is passed over: {cues:?}"
    );
}

#[test]
fn the_end_of_the_file_a_repeating_media_reports_does_not_stop_it() {
    // Two plays of the whole file: the clock repeats it.
    let d = media_deck(
        &video(4, "", ""),
        "",
        &timing(
            &[call(10, 4, "playFrom(0.0)", 1000, "clickEffect")],
            &node(4, "", r#"repeatCount="2000""#),
        ),
    );
    let mut clock = clock_on(&d, 0);
    clock.advance(0);
    clock.advance(900);
    // The player reaches the file's end before the clock's repeat.
    clock.ended(&id("4"), 990);
    assert_eq!(clock.states(990).len(), 1, "it plays on");
    let again = clock.advance(1010);
    assert!(
        player(&again)
            .iter()
            .any(|c| matches!(c, PlayerCommand::Seek { to, .. } if (*to - 10.0).abs() < 1e-9)),
        "the repeat jumps back: {again:?}"
    );
    assert!(fired(&again).is_empty(), "no onStopAudio");

    // Played once, the same report ends it.
    let once = media_deck(
        &video(4, "", ""),
        "",
        &timing(
            &[call(10, 4, "playFrom(0.0)", 1000, "clickEffect")],
            &node(4, "", ""),
        ),
    );
    let mut clock = clock_on(&once, 0);
    clock.advance(0);
    clock.ended(&id("4"), 990);
    assert!(clock.states(990).is_empty());
}

#[test]
fn a_file_repeating_without_end_loops_in_the_player_and_a_trimmed_span_repeats_by_seeks() {
    let start = |media: &str| {
        let d = media_deck(
            &video(4, media, ""),
            "",
            &timing(
                &[call(10, 4, "playFrom(0.0)", 1000, "clickEffect")],
                &node(4, "", r#"repeatCount="indefinite""#),
            ),
        );
        let mut clock = clock_on(&d, 0);
        let events = clock.advance(0);
        let looped = player(&events).iter().find_map(|c| match c {
            PlayerCommand::Start { looped, .. } => Some(*looped),
            _ => None,
        });
        clock.advance(800);
        // Both pass their span's end between these frames.
        (looped, player(&clock.advance(1000)).len())
    };
    assert_eq!(start(""), (Some(true), 0), "the player loops the file");
    let (looped, after) = start(r#"<p14:trim st="100" end="0"/>"#);
    assert_eq!(looped, Some(false));
    assert!(after > 0, "the clock seeks the trimmed span's start");
}

/// A click effect `id` showing shape 4 that also plays the sound `rIdS` from its start, as
/// PowerPoint 16.114 writes an effect's sound (`p:audio` aimed at `p:sndTgt` in the effect's
/// `p:subTnLst`), or, with `stop`, stops the sound playing (「이전 소리 중지」).
pub(crate) fn sounding(id: u32, stop: bool) -> String {
    sounding_with(id, stop, "rIdS")
}

/// [`sounding`] with the sound `rel`.
fn sounding_with(id: u32, stop: bool, rel: &str) -> String {
    let after = if stop {
        format!(
            r#"<p:cmd type="evt" cmd="onstopaudio"><p:cBhvr><p:cTn display="0" masterRel="sameClick"><p:stCondLst><p:cond evt="begin" delay="0"><p:tn val="{id}"/></p:cond></p:stCondLst></p:cTn><p:tgtEl><p:sldTgt/></p:tgtEl></p:cBhvr></p:cmd>"#
        )
    } else {
        format!(
            r#"<p:audio><p:cMediaNode><p:cTn display="0" masterRel="sameClick"><p:stCondLst><p:cond evt="begin" delay="0"><p:tn val="{id}"/></p:cond></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:sndTgt r:embed="{rel}" name="tone.wav"/></p:tgtEl></p:cMediaNode></p:audio>"#
        )
    };
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="200"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="499"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="4"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst><p:subTnLst>{after}</p:subTnLst></p:cTn></p:par>"#,
        id + 1
    )
}

#[test]
fn an_effects_sound_plays_from_the_effects_start_and_a_later_effect_stops_it() {
    let d = media_deck(
        &video(4, "", ""),
        "",
        &timing(&[sounding(10, false), sounding(20, true)], ""),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let calls: Vec<(CallPlace, f64, String, MediaCall)> = tl
        .media_calls()
        .into_iter()
        .map(|c| (c.place, c.at, c.spid, c.call))
        .collect();
    assert_eq!(
        calls,
        vec![
            (CallPlace::Step(1), 200.0, "rIdS".into(), MediaCall::Sound),
            (
                CallPlace::Step(2),
                200.0,
                String::new(),
                MediaCall::StopSounds
            ),
        ],
        "each at its effect's start, not at the 499 ms its shape appears"
    );
    assert_eq!(
        SlideSound::read(&d, 0).effect_sounds["rIdS"].source,
        MediaSource::Embedded("ppt/media/audio1.wav".into())
    );
    let mut clock = clock_on(&d, 10_000);
    assert!(
        player(&clock.advance(10_100)).is_empty(),
        "not before 200 ms"
    );
    let sound = PlayerId::Effect {
        slide: 0,
        sound: "rIdS".into(),
        play: 1,
    };
    assert_eq!(
        player(&clock.advance(10_200)),
        vec![&PlayerCommand::Start {
            id: sound.clone(),
            source: MediaSource::Embedded("ppt/media/audio1.wav".into()),
            kind: MediaKind::Audio,
            from: 0.0,
            gain: 1.0,
            looped: false,
            full_screen: false,
            captions: Arc::default(),
        }]
    );
    clock.step(2, 11_000);
    assert_eq!(
        player(&clock.advance(11_200)),
        vec![&PlayerCommand::Stop { id: sound }],
        "「이전 소리 중지」 stops it"
    );
}

#[test]
fn a_second_effect_sound_plays_beside_the_first() {
    let both = format!(
        "{}{}",
        sounding(10, false),
        sounding_with(20, false, "rIdS2")
    );
    let mut d = media_deck(&video(4, "", ""), "", &timing(&[both], ""));
    let mut slide = Slide::clone(&d.slides[0]);
    slide.rels.push(Relationship {
        id: "rIdS2".into(),
        kind: RelKind::Audio,
        target: RelTarget::Asset("ppt/media/audio2.wav".into()),
    });
    d.slides[0] = slide.shared();
    let mut clock = clock_on(&d, 10_000);
    let events = clock.advance(10_200);
    let started: Vec<&PlayerId> = player(&events)
        .into_iter()
        .map(|c| match c {
            PlayerCommand::Start { id, .. } => id,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(started.len(), 2, "both sound, none stopped: {started:?}");
}

#[test]
fn a_recorded_seek_moves_the_media_playing() {
    let d = media_deck(
        &video(4, "", ""),
        "",
        &timing(&[call(10, 4, "playFrom(0.0)", 6000, "clickEffect")], ""),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let mut calls = tl.media_calls();
    calls.push(TimedCall {
        place: CallPlace::Step(1),
        at: 100.0,
        spid: "4".into(),
        call: MediaCall::Seek(500.0),
        length: None,
    });
    let mut clock = MediaClock::new(false);
    clock.enter(0, SlideSound::read(&d, 0), calls, 10_000);
    clock.step(0, 10_000);
    clock.step(1, 10_000);
    clock.advance(10_000);
    let seeks: Vec<f64> = player(&clock.advance(10_100))
        .into_iter()
        .filter_map(|c| match c {
            PlayerCommand::Seek { to, .. } => Some(*to),
            _ => None,
        })
        .collect();
    assert_eq!(seeks, vec![500.0]);
}

/// A mono 16-bit WAV file of `ms` of silence at 8000 samples a second.
fn wav(ms: u32) -> Vec<u8> {
    let data = ms * 16;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&8000u32.to_le_bytes());
    out.extend_from_slice(&16_000u32.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.resize(out.len() + data as usize, 0);
    out
}

#[test]
fn a_narration_ends_with_its_file_or_where_its_play_command_says_less_its_trims() {
    let nodes = r#"<p:audio isNarration="1"><p:cMediaNode vol="80000" showWhenStopped="0"><p:cTn id="90" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="4"/></p:tgtEl></p:cMediaNode></p:audio>"#;
    let recorded = |trim: &str, stated: u32| {
        let play = call(10, 4, "playFrom(0.0)", stated, "afterEffect");
        media_deck(&video(4, trim, ""), "", &timing(&[play], nodes))
    };
    let trim = r#"<p14:trim st="500" end="250"/>"#;
    // PowerPoint for Mac states 1 ms whatever the recording's length.
    let mut d = recorded(trim, 1);
    assert_eq!(narration_end(&d, 0), None);
    assert_eq!(narration_end(&recorded(trim, 5000), 0), Some(4250));
    d.assets.insert(CLIP.into(), wav(4000));
    assert_eq!(narration_end(&d, 0), Some(3250));
    let mut d = recorded("", 5000);
    d.assets.insert(CLIP.into(), wav(4000));
    assert_eq!(narration_end(&d, 0), Some(4000), "the file tells first");
    // A sound the slide plays is no narration, and the deck has one slide.
    let play = call(10, 4, "playFrom(0.0)", 5000, "afterEffect");
    let sound = media_deck(&video(4, "", ""), "", &timing(&[play], &node(4, "", "")));
    assert_eq!(narration_end(&sound, 0), None);
    assert_eq!(narration_end(&d, 1), None);
}

#[test]
fn a_step_holds_until_its_effect_sound_has_played_out() {
    // PowerPoint 16.114's movie held a click step and a slide past its advTm until the effect
    // sound had played (testing/powerpoint-probes/effect-sound).
    assert_eq!(wav_length_ms(&wav(4000)), Some(4000.0));
    assert_eq!(wav_length_ms(b"RIFF\0\0\0\0AVI "), None);
    let mut d = media_deck(&video(4, "", ""), "", &timing(&[sounding(10, false)], ""));
    let quiet = SlideTimeline::read(&d, 0).expect("reads").step_end(1);
    d.assets.insert("ppt/media/audio1.wav".into(), wav(4000));
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(
        tl.step_end(1),
        Some(4200),
        "the sound starts 200 ms in and plays 4 s"
    );
    assert!(
        quiet < Some(4200),
        "{quiet:?}: a sound of no known length holds nothing"
    );
    let plan = ShowPlan::new(&d);
    assert_eq!(plan.slide(0).expect("a slide").step_ends[1], Some(4200));
}

#[test]
fn the_same_effect_sound_started_twice_plays_twice() {
    // PowerPoint 16.114's movie sounded a sound's first and later parts together when the same
    // file started again a second after it (testing/powerpoint-probes/effect-sound, same.py).
    let both = format!("{}{}", sounding(10, false), sounding(20, false));
    let d = media_deck(&video(4, "", ""), "", &timing(&[both], ""));
    let mut clock = clock_on(&d, 10_000);
    let started: Vec<PlayerId> = player(&clock.advance(10_200))
        .into_iter()
        .filter_map(|c| match c {
            PlayerCommand::Start { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(started.len(), 2);
    assert_ne!(started[0], started[1], "two players, not one started again");
}

/// A deck of three slides whose first plays sound 4 half a second into its first click, trimmed
/// and repeated across three slides.
fn sounding_deck() -> Deck {
    let sound = |spid: u32, media: &str| {
        video(spid, media, "").replace(
            r#"<a:videoFile r:link="rIdV"/>"#,
            r#"<a:audioFile r:link="rIdV"/>"#,
        )
    };
    let audio = |spid: u32, attrs: &str, repeat: &str| {
        node(spid, attrs, repeat).replace("p:video>", "p:audio>")
    };
    let late = call(10, 4, "playFrom(0.0)", 10_000, "clickEffect")
        .replace(r#"<p:cond delay="0"/>"#, r#"<p:cond delay="500"/>"#);
    let tree = sound(4, r#"<p14:trim st="1000" end="2000"/>"#) + &sound(5, "");
    let nodes = audio(4, r#"numSld="3""#, r#"repeatCount="indefinite""#) + &audio(5, "", "");
    let slides = [
        slide_xml(&tree, "FFFFFF", "", &timing(&[late], &nodes)),
        slide_xml("", "FFFFFF", "", ""),
        slide_xml("", "FFFFFF", "", ""),
    ];
    with_rels(deck(&slides), 0)
}

#[test]
fn the_sounds_that_start_by_a_step_are_planned_with_their_times() {
    let d = sounding_deck();
    let plan = SoundPlan::new(&d);
    let [sound] = plan.slide(0) else {
        panic!("one sound starts by a step: {:?}", plan.slide(0));
    };
    assert_eq!((sound.object.spid.as_str(), sound.object.slides), ("4", 3));
    assert_eq!((sound.step, sound.at, sound.into), (1, 500.0, 0.0));
    assert_eq!((sound.length, sound.part()), (Some(10_000.0), Some(7000.0)));
    assert_eq!(sound.lasts(), None, "it repeats");
    assert!(plan.slide(1).is_empty() && plan.slide(9).is_empty());
    // One slide is read alone as the plan reads it.
    for slide in [0, 1, 9] {
        assert_eq!(PlannedSound::of(&d, slide), plan.slide(slide));
    }
}

#[test]
fn a_planned_sound_stands_in_its_file_where_the_clock_plays_it() {
    let mut sound = SoundPlan::new(&sounding_deck()).slide(0)[0].clone();
    sound.object.trim = (1000.0, 2000.0);
    sound.object.fade = (1000.0, 2000.0);
    sound.object.volume = 0.8;
    // The part is 7 s: it fades in for one and out for two, and starts over.
    assert_eq!(sound.heard(0.0), Some((1000.0, 0.0)));
    assert_eq!(sound.heard(500.0), Some((1500.0, 0.4)));
    assert_eq!(sound.heard(3000.0), Some((4000.0, 0.8)));
    assert_eq!(sound.heard(6000.0), Some((7000.0, 0.4)));
    assert_eq!(sound.heard(7500.0), Some((1500.0, 0.4)));
    // Played once, it is heard until its part is over.
    sound.object.plays = Some(1.0);
    sound.into = 3000.0;
    assert_eq!(sound.heard(0.0), Some((4000.0, 0.8)));
    assert_eq!(sound.heard(4000.0), None);
    sound.object.mute = true;
    assert_eq!(sound.heard(0.0), Some((4000.0, 0.0)));
    // A file whose length nobody stated goes on.
    sound.length = None;
    assert_eq!(sound.heard(60_000.0), Some((64_000.0, 0.0)));
}

#[test]
fn an_edit_reads_the_sounds_of_the_slides_it_changed() {
    let mut d = sounding_deck();
    let mut plan = SoundPlan::new(&d);
    assert!(!plan.follow(&d, |_| true), "nothing changed");
    d.slides.swap(0, 2);
    assert!(plan.follow(&d, |_| false), "the slides moved");
    let of: Vec<usize> = plan.sounds().map(|(slide, ..)| slide).collect();
    assert_eq!(of, [2]);
    assert_eq!(plan, SoundPlan::new(&d));
}

/// A slide whose media are `spids` and whose relationships `sounds` name effect sounds.
fn slide_sound(spids: &[&str], sounds: &[&str]) -> SlideSound {
    let mut out = SlideSound::default();
    let file = |name: &str| MediaSource::Embedded(format!("media/{name}"));
    for spid in spids {
        let object = MediaObject {
            spid: (*spid).to_owned(),
            kind: MediaKind::Video,
            source: file(spid),
            trim: (0.0, 0.0),
            fade: (0.0, 0.0),
            bookmarks: Vec::new(),
            captions: Arc::default(),
            volume: 1.0,
            mute: false,
            slides: 1,
            shown_when_stopped: true,
            full_screen: false,
            plays: Some(1.0),
            narration: false,
            ends: MediaEnds::default(),
        };
        out.media.insert((*spid).to_owned(), Arc::new(object));
    }
    for sound in sounds {
        let effect = EffectSound {
            source: file(sound),
            name: None,
            looped: false,
        };
        out.effect_sounds.insert((*sound).to_owned(), effect);
    }
    out
}

fn call_at(place: CallPlace, at: f64, spid: &str, call: MediaCall) -> TimedCall {
    TimedCall {
        place,
        at,
        spid: spid.to_owned(),
        call,
        length: None,
    }
}

/// The players `events` start and the ones they stop, in order.
fn players(events: &[MediaEvent]) -> (Vec<PlayerId>, Vec<PlayerId>) {
    let (mut started, mut stopped) = (Vec::new(), Vec::new());
    for event in events {
        match event {
            MediaEvent::Player(PlayerCommand::Start { id, .. }) => started.push(id.clone()),
            MediaEvent::Player(PlayerCommand::Stop { id }) => stopped.push(id.clone()),
            _ => {}
        }
    }
    (started, stopped)
}

/// How often `events` tell that players gave way.
fn gave_way(events: &[MediaEvent]) -> usize {
    let told = |event: &&MediaEvent| matches!(event, MediaEvent::GaveWay);
    events.iter().filter(told).count()
}

/// Every sound of a step is a file and a player of its own: as many play as may at a time, and
/// those that give way at once are never opened.
#[test]
fn a_step_of_very_many_sounds_opens_no_more_players_than_may_play() {
    const CALLED: usize = 50_000;
    let first = CallPlace::Step(0);
    let mut calls = vec![call_at(first, 0.0, "rId1", MediaCall::Sound); CALLED];
    calls.push(call_at(CallPlace::Step(1), 0.0, "rId1", MediaCall::Sound));
    let mut clock = MediaClock::new(false);
    clock.enter(0, slide_sound(&[], &["rId1"]), calls, 0);
    clock.step(0, 0);
    let events = clock.advance(0);
    let (started, stopped) = players(&events);
    assert_eq!(started.len(), MAX_SOUNDS);
    assert_eq!(stopped, []);
    assert_eq!(gave_way(&events), 1, "told once for all of them");
    let last = PlayerId::Effect {
        slide: 0,
        sound: "rId1".to_owned(),
        play: CALLED as u64,
    };
    assert_eq!(started.last(), Some(&last), "the last ones play");
    // A sound that played out leaves its place to the next one.
    clock.ended(&started[0], 10);
    clock.step(1, 10);
    let events = clock.advance(10);
    let (started, stopped) = players(&events);
    assert_eq!((started.len(), stopped.len()), (1, 0));
    assert_eq!(gave_way(&events), 0);
}

/// The media of a slide with `count` videos and as many sounds, each playing for 1000 ms, and the
/// names of its videos and of its sounds.
fn wall(count: usize) -> (SlideSound, [Vec<String>; 2]) {
    let names = ["v", "s"].map(|kind| (0..count).map(|n| format!("{kind}{n:03}")).collect());
    let [videos, sounds]: &[Vec<String>; 2] = &names;
    let all: Vec<&str> = videos.iter().chain(sounds).map(String::as_str).collect();
    let mut sound = slide_sound(&all, &[]);
    for name in sounds {
        let medium = sound.media.get_mut(name).expect("a medium");
        Arc::make_mut(medium).kind = MediaKind::Audio;
    }
    (sound, names)
}

/// The start of the medium `spid`, 1000 ms long, `at` ms into the slide's first step.
fn start_at(at: f64, spid: &str) -> TimedCall {
    TimedCall {
        length: Some(1000.0),
        ..call_at(CallPlace::Step(0), at, spid, MediaCall::PlayFrom(0.0))
    }
}

fn media(spid: &str) -> PlayerId {
    PlayerId::Media {
        slide: 0,
        spid: spid.to_owned(),
    }
}

#[test]
fn past_the_most_videos_the_next_starts_and_the_first_gives_way() {
    let (sound, [videos, sounds]) = wall(MAX_VIDEOS + 1);
    let mut calls: Vec<TimedCall> = videos[..MAX_VIDEOS]
        .iter()
        .chain(&sounds)
        .map(|spid| start_at(0.0, spid))
        .collect();
    calls.push(start_at(100.0, &videos[MAX_VIDEOS]));
    let mut clock = MediaClock::new(false);
    clock.enter(0, sound, calls, 0);
    clock.step(0, 0);
    // The sounds take no place of a video.
    let events = clock.advance(0);
    let (started, stopped) = players(&events);
    assert_eq!(started.len(), MAX_VIDEOS + sounds.len());
    assert_eq!((stopped.len(), gave_way(&events)), (0, 0));
    let events = clock.advance(100);
    let (started, stopped) = players(&events);
    assert_eq!(started, [media(&videos[MAX_VIDEOS])]);
    assert_eq!(stopped, [media(&videos[0])]);
    assert_eq!(gave_way(&events), 1);
    // What waits for the end of the video that gave way comes when its file would have played out.
    let ended = |events: &[MediaEvent]| {
        events.iter().any(|event| {
            matches!(event, MediaEvent::Fired { fired, .. }
                if fired.spid == videos[0] && fired.event == TriggerEvent::MediaEnded)
        })
    };
    assert!(!ended(&events));
    assert!(!ended(&clock.advance(999)));
    assert!(ended(&clock.advance(1000)));
}

#[test]
fn past_the_most_sounds_the_first_sound_gives_way_and_no_video() {
    let (sound, [videos, sounds]) = wall(MAX_SOUNDS + 1);
    let calls = iter::once(start_at(0.0, &videos[0]))
        .chain(sounds.iter().map(|spid| start_at(1.0, spid)))
        .collect();
    let mut clock = MediaClock::new(false);
    clock.enter(0, sound, calls, 0);
    clock.step(0, 0);
    clock.advance(0);
    let events = clock.advance(1);
    let (started, stopped) = players(&events);
    assert_eq!(started.len(), MAX_SOUNDS);
    // The first sound gave way before the player opened it.
    assert!(!started.contains(&media(&sounds[0])));
    assert_eq!((stopped, gave_way(&events)), (Vec::new(), 1));
}

/// A medium started again and again between two frames opens one player, at the last start.
#[test]
fn a_medium_started_again_before_a_frame_is_opened_once() {
    let calls = (0..1000)
        .map(|n| {
            let from = MediaCall::PlayFrom(f64::from(n));
            call_at(CallPlace::Step(0), 0.0, "4", from)
        })
        .collect();
    let mut clock = MediaClock::new(false);
    clock.enter(0, slide_sound(&["4"], &[]), calls, 0);
    clock.step(0, 0);
    let events = clock.advance(0);
    let commands: Vec<&PlayerCommand> = events
        .iter()
        .filter_map(|event| match event {
            MediaEvent::Player(command) => Some(command),
            MediaEvent::Fired { .. } | MediaEvent::GaveWay => None,
        })
        .collect();
    assert!(
        matches!(commands[..], [PlayerCommand::Start { from, .. }] if *from == 999.0),
        "{commands:?}"
    );
    // One that plays already is stopped once before it starts again.
    clock.step(0, 50);
    let (started, stopped) = players(&clock.advance(50));
    assert_eq!((started.len(), stopped.len()), (1, 1));
}

/// Each step plays its own calls, whatever the order the slide lists them in, and a command that
/// states no length takes the first one a play of its medium states.
#[test]
fn a_step_plays_its_own_calls_in_the_order_the_slide_lists_them() {
    let step = CallPlace::Step;
    let mut calls = vec![
        call_at(step(1), 0.0, "4", MediaCall::TogglePause),
        call_at(CallPlace::Slide, 0.0, "6", MediaCall::PlayFrom(0.0)),
        call_at(step(0), 0.0, "5", MediaCall::PlayFrom(0.0)),
        call_at(step(1), 0.0, "5", MediaCall::Pause),
        call_at(step(2), 0.0, "4", MediaCall::PlayFrom(0.0)),
        call_at(step(3), 0.0, "4", MediaCall::PlayFrom(0.0)),
    ];
    calls[4].length = Some(4000.0);
    calls[5].length = Some(9000.0);
    let mut clock = MediaClock::new(false);
    clock.enter(0, slide_sound(&["4", "5", "6"], &[]), calls, 0);
    clock.step(0, 0);
    let media = |spid: &str| PlayerId::Media {
        slide: 0,
        spid: spid.to_owned(),
    };
    assert_eq!(players(&clock.advance(0)).0, [media("5"), media("6")]);
    clock.step(1, 10);
    assert_eq!(players(&clock.advance(10)).0, [media("4")]);
    let states = clock.states(10);
    let state = |spid: &str| states.iter().find(|s| s.id == media(spid)).expect("plays");
    assert_eq!(state("4").span, (0.0, Some(4000.0)));
    assert!(state("5").paused);
}
