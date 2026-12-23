//! Trigger sequences started by inputs other than a click (`input.rs`): the pointer events
//! (`onDblClick`, `onMouseOver`, `onMouseOut`) and a bookmark of a media (`onMediaBookmark`).

use crate::stage_tests::Running;
use crate::tests::{deck, fade, fading, two_boxes};
use crate::timing_tests::with_events;
use crate::{At, Heard, NextChange, SlideTimeline, TriggerAt, TriggerEvent};

/// A slide of two boxes whose box 3 fades in on a trigger sequence started by the condition
/// `cond` (a whole `p:cond`).
fn triggered(cond: &str) -> String {
    let seq = format!(
        r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="50" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst>{cond}</p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst><p:par><p:cTn id="51" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="52" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>"#,
        fade(70, 3, 1000)
    );
    two_boxes(
        "",
        &format!(
            r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>{seq}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
        ),
    )
}

fn on_shape(evt: &str, spid: u32) -> String {
    format!(r#"<p:cond evt="{evt}" delay="0"><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cond>"#)
}

/// The sequence just started, at its first click.
fn started() -> Vec<TriggerAt> {
    vec![TriggerAt {
        sequence: 0,
        click: 0,
        t: 0,
    }]
}

#[test]
fn a_pointer_event_starts_the_sequence_waiting_for_it() {
    for (evt, event) in [
        ("onDblClick", TriggerEvent::DoubleClick),
        ("onMouseOver", TriggerEvent::PointerOver),
        ("onMouseOut", TriggerEvent::PointerOut),
    ] {
        let mut show = Running::on(&deck(&[triggered(&on_shape(evt, 2))]));
        let tl = &show.timeline;
        assert_eq!(tl.trigger_shapes(), vec!["2"], "{evt}");
        assert_eq!(tl.trigger_events(), vec![&event], "{evt}");
        assert!(tl.unplayed().is_empty(), "{evt}: {:?}", tl.unplayed());
        assert_eq!(
            show.plan.slide(0).expect("a slide").trigger_events,
            vec![event.clone()]
        );
        assert_eq!(
            show.press(2),
            Heard::No,
            "{evt}: a click on the shape is the show's own"
        );
        assert_eq!(
            show.fire(3, event.clone()),
            Heard::No,
            "{evt}: another shape"
        );
        assert_eq!(show.fire(2, event), Heard::Taken, "{evt}");
        assert_eq!(show.place().triggers, started());
        show.wait(250);
        assert_eq!(
            show.timeline.state(&show.place()).shapes["3"].filters,
            vec![fading(0.25, false)],
            "{evt}: the sequence plays from the input's time"
        );
    }
}

#[test]
fn a_click_starts_no_pointer_sequence_and_a_pointer_event_no_click_one() {
    let mut show = Running::on(&deck(&[triggered(&on_shape("onClick", 2))]));
    assert_eq!(show.fire(2, TriggerEvent::PointerOver), Heard::No);
    assert_eq!(show.press(2), Heard::Taken);
}

#[test]
fn a_media_bookmark_starts_the_sequence_waiting_for_it() {
    let bookmark = r#"<p:cond evt="onMediaBookmark" delay="0"><p:tgtEl><p14:bmkTgt spid="2" bmkName="Bookmark 1"/></p:tgtEl></p:cond>"#;
    let mut show = Running::on(&deck(&[triggered(bookmark)]));
    let event = TriggerEvent::MediaBookmark("Bookmark 1".into());
    assert_eq!(show.timeline.trigger_shapes(), vec!["2"]);
    assert_eq!(show.timeline.trigger_events(), vec![&event]);
    assert!(
        !show.timeline.state(&At::step(0, 0)).shapes["3"].visible,
        "the sequence's entrance starts hidden"
    );
    let other = TriggerEvent::MediaBookmark("Bookmark 2".into());
    assert_eq!(show.fire(2, other), Heard::No, "another bookmark");
    assert_eq!(show.press(2), Heard::No);
    assert_eq!(show.fire(2, event), Heard::Taken);
    assert_eq!(show.place().triggers, started());
}

#[test]
fn a_sequence_waiting_for_a_shape_to_fall_silent_never_starts() {
    // PowerPoint 16.114's movie started none of either, the sound played out or stopped
    // (testing/powerpoint-probes/time-dials); a sequence waiting for the end of its media node did
    // start.
    for evt in ["onStopAudio", "onEnd"] {
        let mut show = Running::on(&deck(&[triggered(&on_shape(evt, 2))]));
        let tl = &show.timeline;
        assert!(tl.trigger_events().is_empty(), "{evt}");
        assert!(tl.unplayed().is_empty(), "{evt}: {:?}", tl.unplayed());
        assert!(
            !tl.state(&At::step(0, 0)).shapes["3"].visible,
            "{evt}: what it would bring in stays hidden"
        );
        assert_eq!(show.fire(2, TriggerEvent::MediaEnded), Heard::No, "{evt}");
    }
}

#[test]
fn a_recorded_click_on_a_trigger_shape_starts_its_sequence_at_its_time() {
    // PowerPoint 16.114's movie showed the box of a trigger sequence 1 s into the slide for a
    // click on its shape recorded at 1000 ms (testing/powerpoint-probes/recorded-triggers).
    let records = r#"<p14:triggerEvt type="onClick" time="1000" objId="2"/><p14:nullEvt time="3000" objId="2"/>"#;
    let d = deck(&[with_events(&triggered(&on_shape("onClick", 2)), records)]);
    let mut show = Running::on(&d);
    let summary = show.plan.slide(0).expect("a slide");
    assert!(summary.unplayed.is_empty(), "{:?}", summary.unplayed);
    show.wait(400);
    assert_eq!(
        show.wakes(),
        NextChange::At(1000),
        "the show wakes for the recorded click"
    );
    show.wait(599);
    assert!(show.place().triggers.is_empty());
    show.wait(1);
    assert_eq!(show.place().triggers, started());
    show.wait(250);
    assert_eq!(show.place().triggers[0].t, 250, "it plays from that time");
    let mut aside = Running::on(&d);
    aside.plan.set_timings_ignored(&d, true);
    aside.wait(2000);
    assert!(aside.place().triggers.is_empty(), "times left aside");
    let still = SlideTimeline::read(&d, 0)
        .expect("reads")
        .next_change(&At::step(0, 0));
    assert_eq!(aside.wakes(), still);
}
