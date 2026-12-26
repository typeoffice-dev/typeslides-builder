//! What starts a trigger sequence beside an event on a shape, commands that are no call to a
//! sound, and the sound of a layout's effect, as PowerPoint 16.114 played them
//! (`testing/powerpoint-probes/time-dials`, 「Waiting inside a step」).

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_ooxml::read_fragment;
use typeslides_model::schema::p;

use crate::clock_tests::{media_deck, sounding, timing};
use crate::stage_tests::{
    NEXT, NOW, ON_CLICK, PREVIOUS, Tree, WITH_SLIDE, after, dials, of_node, on, running,
};
use crate::tests::{NS, deck};
use crate::{CallPlace, MediaCall, MediaSource, SlideSound, SlideTimeline};

/// The trigger sequence that `start` starts, turning the dial `spid` for a second in its one step.
fn begun(tree: &Tree, start: &str, spid: u32) -> String {
    let step = tree.step(NOW, &tree.turn(spid, 1000, "", ""));
    tree.trigger(20, "", &step)
        .replacen(&on("onClick", 20, 0), start, 1)
}

#[test]
fn a_trigger_sequence_started_by_a_time_plays_beside_the_steps_from_then_on() {
    let tree = Tree::default();
    let main = [
        tree.step(WITH_SLIDE, &tree.turn(4, 1500, "", "")),
        tree.step(ON_CLICK, &tree.turn(6, 1000, "", "")),
    ];
    let beside = [
        begun(&tree, NOW, 2),
        begun(&tree, &after(1500), 3),
        begun(&tree, ON_CLICK, 5),
    ];
    let mut show = running(&main.concat(), &beside.concat());
    show.wait(500);
    assert_eq!(show.angles([2, 3, 4, 5]), [25.0, 0.0, 25.0, 0.0]);
    show.wait(1500);
    assert_eq!(show.angles([2, 3, 4, 5]), [50.0, 25.0, 75.0, 0.0]);
    show.click();
    show.wait(3000);
    assert_eq!(show.angles([2, 3, 4, 5, 6]), [50.0, 50.0, 75.0, 0.0, 50.0]);
}

#[test]
fn a_trigger_sequence_started_by_the_show_or_by_another_node_plays_with_it() {
    let tree = Tree::default();
    let turning = tree.turn(4, 1500, "", "");
    let id: u32 = turning
        .split('"')
        .nth(1)
        .and_then(|id| id.parse().ok())
        .expect("the node's id");
    let main = [
        tree.step(WITH_SLIDE, &turning),
        tree.step(ON_CLICK, &tree.turn(6, 1000, "", "")),
    ];
    let beside = [
        begun(&tree, NEXT, 2),
        begun(&tree, PREVIOUS, 3),
        begun(&tree, &of_node("onEnd", id, 0), 5),
    ];
    let mut show = running(&main.concat(), &beside.concat());
    show.wait(2000);
    assert_eq!(show.angles([2, 3, 4, 5, 6]), [0.0, 0.0, 75.0, 25.0, 0.0]);
    show.wait(1000);
    show.click();
    show.wait(500);
    assert_eq!(show.angles([2, 3, 4, 5, 6]), [25.0, 0.0, 75.0, 50.0, 25.0]);
    show.wait(1500);
    assert_eq!(show.angles([2, 3, 6]), [50.0, 0.0, 50.0]);
}

#[test]
fn an_event_a_command_tells_a_shape_is_played_and_a_verb_is_reported() {
    let told = |kind: &str, text: &str| {
        let tree = Tree::default();
        let command = format!(
            r#"<p:cmd type="{kind}" cmd="{text}"><p:cBhvr><p:cTn id="90" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="7"/></p:tgtEl></p:cBhvr></p:cmd>"#
        );
        let turn = tree.turn(2, 1000, "", "");
        let beside = turn.replacen("<p:animRot", &format!("{command}<p:animRot"), 1);
        let slide = dials(&tree.step(WITH_SLIDE, &beside), "");
        SlideTimeline::read(&deck(&[slide]), 0).expect("the slide reads")
    };
    assert_eq!(told("evt", "onend").unplayed(), []);
    let verb = told("verb", "0");
    assert_eq!(verb.unplayed().len(), 1, "{:?}", verb.unplayed());
    assert!(verb.unplayed()[0].what.contains("OLE verb"));
}

#[test]
fn the_sound_of_a_layouts_effect_is_the_layouts_file() {
    let mut deck = media_deck("", "", "");
    let key = deck.slides[0].layout.clone();
    let layout = deck
        .masters
        .iter_mut()
        .flat_map(|master| &mut master.layouts)
        .find(|layout| layout.key == key)
        .expect("the slide's layout");
    let xml = format!(
        r#"<p:sldLayout {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="4" name="mark"/><p:cNvSpPr/><p:nvPr userDrawn="1"/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp></p:spTree></p:cSld>{}</p:sldLayout>"#,
        timing(&[sounding(10, false)], "")
    );
    let made = read_fragment::<p::SlideLayout>(xml.as_bytes()).expect("a layout");
    (layout.layout.c_sld, layout.layout.timing) = (made.c_sld, made.timing);
    // The slide names another file by the same id.
    layout.rels.push(Relationship {
        id: "rIdS".into(),
        kind: RelKind::Audio,
        target: RelTarget::Asset("ppt/media/chime.wav".into()),
    });
    let timeline = SlideTimeline::read(&deck, 0).expect("the slide reads");
    assert_eq!(timeline.unplayed(), []);
    let calls: Vec<_> = timeline
        .media_calls()
        .into_iter()
        .map(|c| (c.place, c.at, c.spid, c.call))
        .collect();
    let played = (
        CallPlace::Step(1),
        200.0,
        "layout:rIdS".into(),
        MediaCall::Sound,
    );
    assert_eq!(calls, [played]);
    let sounds = SlideSound::read(&deck, 0).effect_sounds;
    let file = |name: &str| match &sounds[name].source {
        MediaSource::Embedded(path) => path.clone(),
        MediaSource::Linked(address) => address.clone(),
    };
    assert_eq!(file("layout:rIdS"), "ppt/media/chime.wav");
    assert_eq!(file("rIdS"), "ppt/media/audio1.wav");
}
