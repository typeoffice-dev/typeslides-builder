//! Trigger sequences started by inputs other than a click (`input.rs`): the pointer events
//! (`onDblClick`, `onMouseOver`, `onMouseOut`) and the media events (`onMediaBookmark`,
//! `onStopAudio`).

use crate::tests::{deck, fade, fading, two_boxes};
use crate::{At, Fired, ShowPlan, SlideTimeline, TriggerAt, TriggerEvent};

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

#[test]
fn a_pointer_event_starts_the_sequence_waiting_for_it() {
    for (evt, event) in [
        ("onDblClick", TriggerEvent::DoubleClick),
        ("onMouseOver", TriggerEvent::PointerOver),
        ("onMouseOut", TriggerEvent::PointerOut),
    ] {
        let d = deck(&[triggered(&on_shape(evt, 2))]);
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        assert_eq!(tl.trigger_shapes(), vec!["2"], "{evt}");
        assert_eq!(tl.trigger_events(), vec![&event], "{evt}");
        assert!(tl.unplayed().is_empty(), "{evt}: {:?}", tl.unplayed());
        let plan = ShowPlan::new(&d);
        assert_eq!(
            plan.slide(0).expect("a slide").trigger_events,
            vec![event.clone()]
        );
        assert_eq!(
            plan.click_shape(0, &[], "2"),
            None,
            "{evt}: a click on the shape is the show's own"
        );
        let other = Fired {
            spid: "3".into(),
            event: event.clone(),
        };
        assert_eq!(plan.fire(0, &[], &other), None, "{evt}: another shape");
        let fired = Fired {
            spid: "2".into(),
            event: event.clone(),
        };
        let started = plan.fire(0, &[], &fired).expect("starts the sequence");
        assert_eq!(
            started,
            vec![TriggerAt {
                sequence: 0,
                click: 0,
                t: 0
            }]
        );
        let at = At {
            step: 0,
            t: 0,
            triggers: ShowPlan::elapse_triggers(&started, 250),
        };
        assert_eq!(
            tl.state(&at).shapes["3"].filters,
            vec![fading(0.25, false)],
            "{evt}: the sequence plays from the input's time"
        );
    }
}

#[test]
fn a_click_starts_no_pointer_sequence_and_a_pointer_event_no_click_one() {
    let d = deck(&[triggered(&on_shape("onClick", 2))]);
    let plan = ShowPlan::new(&d);
    let over = Fired {
        spid: "2".into(),
        event: TriggerEvent::PointerOver,
    };
    assert_eq!(plan.fire(0, &[], &over), None);
    assert!(plan.fire(0, &[], &Fired::click("2")).is_some());
}

#[test]
fn a_media_bookmark_starts_the_sequence_waiting_for_it() {
    let bookmark = r#"<p:cond evt="onMediaBookmark" delay="0"><p:tgtEl><p14:bmkTgt spid="2" bmkName="Bookmark 1"/></p:tgtEl></p:cond>"#;
    let d = deck(&[triggered(bookmark)]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let event = TriggerEvent::MediaBookmark("Bookmark 1".into());
    assert_eq!(tl.trigger_shapes(), vec!["2"]);
    assert_eq!(tl.trigger_events(), vec![&event]);
    assert!(
        !tl.state(&At::step(0, 0)).shapes["3"].visible,
        "the sequence's entrance starts hidden"
    );
    let plan = ShowPlan::new(&d);
    let fired = Fired {
        spid: "2".into(),
        event,
    };
    assert_eq!(
        plan.fire(0, &[], &fired),
        Some(vec![TriggerAt {
            sequence: 0,
            click: 0,
            t: 0
        }])
    );
    let other = Fired {
        spid: "2".into(),
        event: TriggerEvent::MediaBookmark("Bookmark 2".into()),
    };
    assert_eq!(plan.fire(0, &[], &other), None, "another bookmark");
    assert_eq!(plan.click_shape(0, &[], "2"), None);
}

#[test]
fn a_stop_audio_event_starts_the_sequence_waiting_for_it() {
    let d = deck(&[triggered(&on_shape("onStopAudio", 2))]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(tl.trigger_events(), vec![&TriggerEvent::MediaStopped]);
    let plan = ShowPlan::new(&d);
    let fired = Fired {
        spid: "2".into(),
        event: TriggerEvent::MediaStopped,
    };
    assert!(plan.fire(0, &[], &fired).is_some());
}
