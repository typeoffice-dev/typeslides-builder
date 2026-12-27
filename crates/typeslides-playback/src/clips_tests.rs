//! The clips of a slide's effects, and what they say against what the playback plays at the same
//! times.

use std::path::{Path, PathBuf};

use typeslides_model::deck::{Deck, Slide};
use typeslides_model::schema::p;

use crate::clips::{Clip, ClipEnd, Length, Pass, StepClips};
use crate::clock::CallPlace;
use crate::ends;
use crate::paragraph_tests::text_box;
use crate::tests::{deck, show_to, slide_xml, timing, two_boxes};
use crate::{At, NextChange, ShowPlan, SlideSummary, SlideTimeline, TriggerAt};

/// An effect that turns shape `spid` for `dur` ms: its node states `attrs` and starts `delay` ms
/// into its group.
fn turn(id: u32, spid: u32, kind: &str, attrs: &str, delay: u32, dur: u32) -> String {
    let inner = id + 1;
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="8" presetClass="emph" presetSubtype="0" {attrs} fill="hold" nodeType="{kind}"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst>{until}<p:childTnLst><p:animRot by="21600000"><p:cBhvr><p:cTn id="{inner}" dur="{dur}" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot></p:childTnLst></p:cTn></p:par>"#,
        until = if attrs.contains("untilNext") {
            r#"<p:endCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst>"#
        } else {
            ""
        }
    )
    .replace(" untilNext", "")
}

/// The sequence a click on shape `spid` starts, of one step that plays `effect`: its nodes are `id`
/// and the two after it.
fn clicked(id: u32, spid: u32, effect: &str) -> String {
    let (step, group) = (id + 1, id + 2);
    let click = format!(
        r#"<p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cond>"#
    );
    format!(
        r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="{id}" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst>{click}</p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst><p:par><p:cTn id="{step}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{group}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{effect}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:nextCondLst>{click}</p:nextCondLst></p:seq>"#
    )
}

fn timeline(slide: &str) -> SlideTimeline {
    SlideTimeline::read(&deck(&[two_boxes("", slide)]), 0).expect("the slide reads")
}

/// The clip of the step's `at`th effect.
fn nth(step: &StepClips, at: usize) -> &Clip {
    step.clips().nth(at).expect("a clip")
}

#[test]
fn the_sequences_of_shapes_stand_apart_also_where_one_shape_starts_two() {
    let effect = |id| turn(id, 2, "clickEffect", "", 0, 500);
    let sequences = [(200, 3), (300, 3), (400, 2)]
        .map(|(id, spid)| clicked(id, spid, &effect(id + 10)))
        .concat();
    let main = timing(&[vec![effect(10)]]);
    let read = timeline(&main.replacen("</p:seq>", &format!("</p:seq>{sequences}"), 1)).clips();
    let places: Vec<Vec<CallPlace>> = read
        .sequences()
        .map(|steps| steps.iter().map(|step| step.place).collect())
        .collect();
    let click = 0;
    assert_eq!(
        places,
        [0, 1, 2].map(|sequence| vec![CallPlace::Trigger { sequence, click }])
    );
}

#[test]
fn a_group_starts_where_the_longest_of_the_one_before_it_ends() {
    // The helper starts the second group 1000 ms into the click.
    let first = [
        turn(10, 2, "clickEffect", "", 0, 500),
        turn(20, 3, "withEffect", "", 200, 800),
    ]
    .concat();
    let read = timeline(&timing(&[vec![
        first,
        turn(30, 2, "afterEffect", "", 100, 400),
    ]]))
    .clips();
    assert_eq!(
        read.steps.len(),
        2,
        "what starts with the slide, then the click"
    );
    assert!(read.steps[0].groups.is_empty());
    let step = &read.steps[1];
    assert_eq!((step.place, step.number), (CallPlace::Step(1), 1));
    let groups: Vec<_> = step
        .groups
        .iter()
        .map(|g| (g.start, g.end, g.lead, g.clips.len()))
        .collect();
    assert_eq!(
        groups,
        [(0.0, 1000.0, Some(1), 2), (1000.0, 1500.0, Some(0), 1)]
    );
    assert_eq!(nth(step, 1).start, 200.0);
    assert_eq!(nth(step, 2).start, 1100.0);
    assert_eq!(nth(step, 2).end, ClipEnd::At(1500.0));
    assert_eq!(step.reach(400.0), 1500.0);
}

#[test]
fn a_clip_lasts_through_its_repeats_and_its_ways_back() {
    let read = timeline(&timing(&[vec![turn(
        10,
        2,
        "clickEffect",
        r#"repeatCount="2500" autoRev="1""#,
        300,
        200,
    )]]))
    .clips();
    let clip = nth(&read.steps[1], 0);
    assert_eq!((clip.start, clip.end), (300.0, ClipEnd::At(1300.0)));
    assert_eq!((clip.pass, clip.back), (Some(200.0), true));
    let pass = |start, end, back| Pass { start, end, back };
    assert_eq!(
        clip.passes(0.0, 5000.0).collect::<Vec<_>>(),
        [
            pass(300.0, 500.0, false),
            pass(500.0, 700.0, true),
            pass(700.0, 900.0, false),
            pass(900.0, 1100.0, true),
            pass(1100.0, 1300.0, false),
        ]
    );
    // A view of a part of it asks for the passes of that part.
    assert_eq!(
        clip.passes(850.0, 1000.0).collect::<Vec<_>>(),
        [pass(700.0, 900.0, false), pass(900.0, 1000.0, true)]
    );
}

#[test]
fn a_speed_moves_the_end_of_a_clip_and_not_of_its_group() {
    let read = timeline(&timing(&[vec![turn(
        10,
        2,
        "clickEffect",
        r#"spd="200000""#,
        0,
        1000,
    )]]))
    .clips();
    let step = &read.steps[1];
    let clip = nth(step, 0);
    assert_eq!((clip.pass, clip.end), (Some(500.0), ClipEnd::At(500.0)));
    assert_eq!(step.groups[0].end, 1000.0);
}

/// An effect of `dur` ms on the words of a text of two paragraphs, `gap` between their starts.
fn by_word(dur: u32, gap: &str) -> SlideTimeline {
    let effect = turn(10, 2, "clickEffect", "", 0, dur).replace(
        "<p:childTnLst><p:animRot",
        &format!(r#"<p:iterate type="wd">{gap}</p:iterate><p:childTnLst><p:animRot"#),
    );
    let text = text_box(2, &["Alpha bravo", "charlie"]);
    let slide = slide_xml(&text, "308080", "", &timing(&[vec![effect]]));
    SlideTimeline::read(&deck(&[slide]), 0).expect("the slide reads")
}

#[test]
fn a_length_follows_the_duration_of_the_effect_but_for_the_gaps_stated_in_ms() {
    for gap in [r#"<p:tmAbs val="100"/>"#, r#"<p:tmPct val="20000"/>"#] {
        let lengths = |dur| {
            let clips = by_word(dur, gap).clips();
            let clip = nth(&clips.steps[1], 0);
            (
                clip.length().expect("an end"),
                clip.counted.expect("an end of its own"),
            )
        };
        let (shown, counted) = lengths(500);
        let (twice, twice_counted) = lengths(1000);
        assert_eq!(shown.times(twice.ms), Some(2.0), "{gap}");
        assert_eq!(shown.at(2.0), twice.ms, "{gap}");
        assert_eq!(counted.at(2.0), twice_counted.ms, "{gap}");
        // The break between the paragraphs takes a turn PowerPoint does not count.
        assert_eq!(shown.ms - counted.ms, 100.0, "{gap}");
    }
    let still = Length {
        ms: 300.0,
        stated: 300.0,
    };
    assert_eq!(still.times(400.0), None);
}

#[test]
fn an_effect_repeated_without_an_end_ends_its_group_after_one_pass_and_goes_on() {
    let clicks = timing(&[vec![
        [
            turn(10, 2, "clickEffect", "", 0, 300),
            turn(
                20,
                3,
                "withEffect",
                r#"repeatCount="indefinite" untilNext"#,
                100,
                200,
            ),
            turn(30, 3, "withEffect", r#"repeatCount="indefinite""#, 700, 200),
        ]
        .concat(),
    ]]);
    let read = timeline(&clicks).clips();
    let step = &read.steps[1];
    assert_eq!(nth(step, 1).end, ClipEnd::NextClick);
    assert_eq!(nth(step, 2).end, ClipEnd::SlideEnd);
    assert_eq!((step.groups[0].end, step.groups[0].lead), (900.0, Some(2)));
    assert_eq!(step.reach(400.0), 1100.0);
    // Its passes go on for as long as the view asks.
    assert_eq!(nth(step, 1).passes(0.0, 1000.0).count(), 5);
}

/// Letters given a value that stays come one after another, and the effect goes on after the last.
#[test]
fn letters_that_keep_what_they_are_given_have_a_clip_without_an_end() {
    let deck = opened(&root("testing/vrt/cases/playback-iterated/deck.pptx"));
    let clips = SlideTimeline::read(&deck, 2)
        .expect("the slide reads")
        .clips();
    let step = &clips.steps[1];
    let letters = nth(step, 0);
    assert_eq!((letters.end, letters.pass), (ClipEnd::SlideEnd, None));
    // PowerPoint counts no time for a value that stays: eight letters, 100 ms from one to the next.
    assert_eq!(letters.counted.map(|length| length.ms), Some(700.0));
    assert_eq!(step.groups[0].end, 700.0);
}

#[test]
fn an_effect_that_waits_for_an_event_has_no_clip() {
    let waiting = turn(20, 3, "withEffect", "", 0, 300).replace(
        r#"<p:cond delay="0"/>"#,
        r#"<p:cond evt="onEnd" delay="0"><p:tn val="999"/></p:cond>"#,
    );
    let read = timeline(&timing(&[vec![
        [turn(10, 2, "clickEffect", "", 0, 500), waiting].concat(),
    ]]));
    assert_eq!(read.clips().steps[1].clips().count(), 1);
    assert!(read.unplayed().is_empty(), "{:?}", read.unplayed());
}

pub(crate) fn root(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

pub(crate) fn opened(path: &Path) -> Deck {
    let bytes = std::fs::read(path).expect("the deck reads");
    typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).expect("a package"))
        .expect("a deck")
        .deck
}

/// The decks whose effects PowerPoint's movies were compared with, and the feature deck.
fn decks() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root("testing/vrt/cases"))
        .expect("the cases")
        .filter_map(|entry| Some(entry.ok()?.path().join("deck.pptx")))
        .filter(|path| {
            path.exists()
                && path
                    .components()
                    .any(|c| c.as_os_str().to_string_lossy().starts_with("playback-"))
        })
        .collect();
    paths.push(root("testing/feature-deck/feature-deck.pptx"));
    paths.sort();
    paths
}

/// When the last of the step's clips that has an end stops, in the whole ms the show counts in.
fn ends(step: &StepClips) -> Option<u32> {
    step.clips()
        .map(|clip| match clip.end {
            ClipEnd::At(end) => Some(end),
            ClipEnd::NextClick | ClipEnd::SlideEnd => None,
        })
        .try_fold(0.0_f64, |last, end| Some(last.max(end?)))
        .map(crate::ms)
}

/// Whether an effect of the slide states what happens to its shape once it has ended, in its own
/// step (`p:subTnLst`, `masterRel="sameClick"`).
fn has_after_effect(slide: &Slide) -> bool {
    let timing = slide.slide.timing.as_deref();
    let mut ahead: Vec<_> = timing
        .and_then(|timing| timing.tn_lst.as_deref())
        .map_or_else(Vec::new, |list| list.choice.iter().collect());
    while let Some(node) = ahead.pop() {
        let Some(ctn) = ends::time_node(node) else {
            continue;
        };
        ahead.extend(ctn.child_tn_lst.iter().flat_map(|list| &list.choice));
        let after = ctn.sub_tn_lst.iter().flat_map(|list| &list.choice);
        if after
            .filter_map(ends::master_rel)
            .any(|rel| rel == p::TLTimeNodeMasterRelation::SameClick)
        {
            return true;
        }
    }
    false
}

#[test]
fn a_step_settles_when_its_last_clip_ends() {
    let mut compared = 0;
    for path in decks() {
        let deck = opened(&path);
        let plan = ShowPlan::new(&deck);
        for index in 0..deck.slides.len() {
            let timeline = SlideTimeline::read(&deck, index).expect("the slide reads");
            // What plays past an effect's own time: a sound to the end of its file.
            if !timeline.media_calls().is_empty() {
                continue;
            }
            let summary = plan.slide(index).expect("a summary");
            let clips = timeline.clips();
            let after = has_after_effect(&deck.slides[index]);
            for step in clips.steps.iter().chain(&clips.triggers) {
                let settles = match step.place {
                    CallPlace::Step(k) => summary.step_ends[k],
                    CallPlace::Trigger { sequence, click } => {
                        summary.trigger_click_ends[sequence][click]
                    }
                    CallPlace::Slide => panic!("a step plays beside the sequences"),
                };
                if step.clips().next().is_none() {
                    continue;
                }
                compared += 1;
                let last = ends(step);
                // PowerPoint writes an after effect 1 ms long, from the end of its effect.
                let hidden = last.map(|end| end + 1);
                assert!(
                    settles == last || after && settles == hidden,
                    "{last:?} is not {settles:?}: {} slide {} at {:?}",
                    path.display(),
                    index + 1,
                    step.place
                );
            }
        }
    }
    assert!(compared > 200, "{compared} steps compared");
}

/// The position `t` ms into the step.
fn at(step: &StepClips, t: u32) -> At {
    match step.place {
        CallPlace::Step(k) => At::step(k, t),
        CallPlace::Trigger { sequence, click } => At {
            triggers: vec![TriggerAt { sequence, click, t }],
            ..At::step(0, u32::MAX)
        },
        CallPlace::Slide => panic!("a step plays beside the sequences"),
    }
}

#[test]
fn nothing_moves_outside_a_clip() {
    for path in decks() {
        let deck = opened(&path);
        for index in 0..deck.slides.len() {
            let timeline = SlideTimeline::read(&deck, index).expect("the slide reads");
            let clips = timeline.clips();
            for step in &clips.steps {
                // The show's changes, one after another, from the start of the step.
                let mut t = 0;
                loop {
                    match timeline.next_change(&at(step, t)) {
                        NextChange::Moving => {
                            let time = f64::from(t);
                            let inside = step.clips().any(|clip| {
                                clip.start <= time
                                    && match clip.end {
                                        ClipEnd::At(end) => time <= end,
                                        ClipEnd::NextClick | ClipEnd::SlideEnd => true,
                                    }
                            });
                            assert!(
                                inside,
                                "{} slide {} step {:?} moves at {t} ms",
                                path.display(),
                                index + 1,
                                step.place
                            );
                            t += 50;
                        }
                        NextChange::At(next) if next > t => t = next,
                        NextChange::At(_) | NextChange::Settled => break,
                    }
                    if t > 20_000 {
                        break;
                    }
                }
            }
        }
    }
}

#[test]
fn the_slides_own_clicks_come_after_the_layouts_and_the_masters() {
    let deck = opened(&root("testing/vrt/cases/playback-layouts/deck.pptx"));
    // The master's click, the layout's, then the slide's own.
    let timeline = SlideTimeline::read(&deck, 3).expect("the slide reads");
    let clips = timeline.clips();
    let places: Vec<_> = clips.steps.iter().map(|s| (s.number, s.place)).collect();
    assert_eq!(
        places,
        [(0, CallPlace::Step(0)), (1, CallPlace::Step(3))],
        "of {} steps",
        timeline.steps()
    );
    let summary = SlideSummary::of(&deck, 3).expect("a slide");
    assert_eq!(summary.inherited_clicks, 2);
}

#[test]
fn a_timing_powerpoint_drops_has_no_clips() {
    let wrapped = format!(
        r#"<p:excl><p:cTn id="90" fill="hold"><p:childTnLst>{}</p:childTnLst></p:cTn></p:excl>"#,
        turn(20, 3, "withEffect", "", 0, 500)
    );
    let clips = timeline(&timing(&[
        vec![turn(10, 2, "clickEffect", "", 0, 500)],
        vec![wrapped],
    ]))
    .clips();
    assert_eq!(clips.steps.len(), 1);
    assert!(clips.steps[0].groups.is_empty());
}

#[test]
fn an_effect_played_alone_is_one_clip_of_the_first_click() {
    let slide = timing(&[
        vec![turn(10, 2, "clickEffect", "", 0, 500)],
        vec![turn(30, 3, "clickEffect", "", 400, 700)],
    ]);
    let alone = SlideTimeline::effect_alone(&deck(&[two_boxes("", &slide)]), 0, 30)
        .expect("the slide reads")
        .expect("the effect");
    let clips = alone.clips();
    let drawn: Vec<_> = clips
        .steps
        .iter()
        .flat_map(StepClips::clips)
        .map(|clip| (clip.row.spid.as_str(), clip.end))
        .collect();
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].0, "3");
}

#[test]
fn a_clip_of_a_visible_set_lasts_a_millisecond() {
    let appear = format!(
        r#"<p:par><p:cTn id="10" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{}</p:childTnLst></p:cTn></p:par>"#,
        show_to(11, r#"<p:tgtEl><p:spTgt spid="2"/></p:tgtEl>"#)
    );
    let clips = timeline(&timing(&[vec![appear]])).clips();
    assert_eq!(nth(&clips.steps[1], 0).end, ClipEnd::At(1.0));
}
