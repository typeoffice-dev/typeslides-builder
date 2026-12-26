//! The slide a running show stands on (`course.rs`, `stage.rs`), as PowerPoint 16.114 played it
//! (`testing/powerpoint-probes/time-dials`, 「Exclusive groups」, 「Sequences」, 「End conditions」):
//! dials turn 50 degrees a second, so the angle of one tells how long its node has played.

use std::cell::Cell;

use typeslides_model::deck::Deck;

use crate::container_tests::BOX;
use crate::tests::{deck, slide_xml};
use crate::timing_tests::with_events;
use crate::{
    At, Fired, Heard, Input, MediaCue, NextChange, Position, Route, ShowPlan, SlideTimeline,
    TriggerEvent,
};

/// A show running on the first slide of a deck, driven as a viewer drives it.
pub(crate) struct Running {
    pub plan: ShowPlan,
    pub route: Route,
    pub at: Position,
    pub timeline: SlideTimeline,
}

impl Running {
    pub(crate) fn on(deck: &Deck) -> Self {
        let plan = ShowPlan::new(deck);
        Self {
            at: plan.start(),
            plan,
            route: Route::new(),
            timeline: SlideTimeline::read(deck, 0).expect("the slide reads"),
        }
    }

    pub(crate) fn input(&mut self, input: Input) {
        self.at = self.plan.next_routed(&self.at, &mut self.route, input);
    }

    pub(crate) fn wait(&mut self, ms: u32) {
        self.input(Input::Elapsed(ms));
    }

    pub(crate) fn click(&mut self) {
        self.input(Input::Click);
    }

    pub(crate) fn fire(&mut self, spid: u32, event: TriggerEvent) -> Heard {
        let fired = Fired {
            spid: spid.to_string(),
            event,
        };
        self.plan.fire(&self.at, &mut self.route, &fired)
    }

    pub(crate) fn press(&mut self, spid: u32) -> Heard {
        self.fire(spid, TriggerEvent::Click)
    }

    /// Where the slide's timeline stands.
    pub(crate) fn place(&self) -> At {
        self.route.at(&self.at).expect("a slide is shown")
    }

    pub(crate) fn wakes(&self) -> NextChange {
        self.plan.wake(&self.at, &self.route, &self.timeline)
    }

    /// The step the slide stands in and the time into it.
    fn step(&self) -> (usize, u32) {
        let at = self.place();
        (at.step, at.t)
    }

    /// The angles of the dials `spids`, in degrees.
    pub(crate) fn angles<const N: usize>(&self, spids: [u32; N]) -> [f64; N] {
        let state = self.timeline.state(&self.place());
        spids.map(|spid| {
            let shape = state.shapes.get(&spid.to_string());
            (shape.map_or(0.0, |s| s.rot) * 1e6).round() / 1e6
        })
    }
}

/// Start conditions: a node that starts with its parent, one that waits for the show's click, and
/// the main sequence's first step when it starts with the slide.
pub(crate) const NOW: &str = r#"<p:cond delay="0"/>"#;
pub(crate) const ON_CLICK: &str = r#"<p:cond delay="indefinite"/>"#;
pub(crate) const WITH_SLIDE: &str =
    r#"<p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond>"#;

/// The show's next click and its step back, as an end condition.
pub(crate) const NEXT: &str =
    r#"<p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>"#;
pub(crate) const PREVIOUS: &str =
    r#"<p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>"#;

const ENDLESS: &str = r#" repeatCount="indefinite""#;
const REMOVED: &str = r#" fill="remove""#;

pub(crate) fn after(ms: u32) -> String {
    format!(r#"<p:cond delay="{ms}"/>"#)
}

/// The condition of an event on the shape `spid`, `delay` ms after it.
pub(crate) fn on(evt: &str, spid: u32, delay: u32) -> String {
    format!(
        r#"<p:cond evt="{evt}" delay="{delay}"><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cond>"#
    )
}

/// The condition of an event of the time node `node`.
pub(crate) fn of_node(evt: &str, node: u32, delay: u32) -> String {
    format!(r#"<p:cond evt="{evt}" delay="{delay}"><p:tn val="{node}"/></p:cond>"#)
}

fn ending(conds: &str) -> String {
    if conds.is_empty() {
        return String::new();
    }
    format!("<p:endCondLst>{conds}</p:endCondLst>")
}

/// The time nodes of one slide, numbered as they are made: 1 is the root and 2 the main sequence.
#[derive(Default)]
pub(crate) struct Tree {
    made: Cell<u32>,
}

impl Tree {
    fn id(&self) -> u32 {
        self.made.set(self.made.get() + 1);
        self.made.get() + 2
    }

    /// A container of `children`, which holds its values unless `attrs` states a `fill`.
    pub(crate) fn node(
        &self,
        kind: &str,
        start: &str,
        ends: &str,
        attrs: &str,
        children: &str,
    ) -> String {
        let fill = match attrs.contains("fill=") {
            true => "",
            false => r#" fill="hold""#,
        };
        format!(
            r#"<p:{kind}><p:cTn id="{}"{attrs}{fill}><p:stCondLst>{start}</p:stCondLst>{}<p:childTnLst>{children}</p:childTnLst></p:cTn></p:{kind}>"#,
            self.id(),
            ending(ends)
        )
    }

    /// An effect turning the dial `spid` for `ms`, its behaviour ended by `ends`.
    fn turning(&self, spid: u32, ms: u32, attrs: &str, [effect, behaviour]: [&str; 2]) -> String {
        let turn = format!(
            r#"<p:animRot by="{}"><p:cBhvr><p:cTn id="{}" dur="{ms}" fill="hold">{}</p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#,
            ms * 3000,
            self.id(),
            ending(behaviour),
        );
        let named = format!(
            r#"{attrs} presetID="8" presetClass="emph" presetSubtype="0" nodeType="withEffect""#
        );
        self.node("par", NOW, effect, &named, &turn)
    }

    /// An effect turning the dial `spid` for `ms`, ended by `ends`.
    pub(crate) fn turn(&self, spid: u32, ms: u32, attrs: &str, ends: &str) -> String {
        self.turning(spid, ms, attrs, [ends, ""])
    }

    /// A click step of one start group holding `effects`.
    pub(crate) fn step(&self, start: &str, effects: &str) -> String {
        let group = self.node("par", NOW, "", "", effects);
        self.node("par", start, "", "", &group)
    }

    /// The trigger sequence a click on the shape `spid` starts, `restart` its attribute.
    pub(crate) fn trigger(&self, spid: u32, restart: &str, steps: &str) -> String {
        let clicked = on("onClick", spid, 0);
        format!(
            r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="{}"{restart} fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst>{clicked}</p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst>{steps}</p:childTnLst></p:cTn><p:nextCondLst>{clicked}</p:nextCondLst></p:seq>"#,
            self.id()
        )
    }
}

const NOT_ACTIVE: &str = r#" restart="whenNotActive""#;

/// A `p:sld` of the dials 2 to 7 whose main sequence holds `steps`, with `beside` it under the
/// root; a click past its last step does not leave it.
pub(crate) fn dials(steps: &str, beside: &str) -> String {
    let tree: String = (2..8)
        .map(|spid| BOX.replace("SPID", &spid.to_string()))
        .collect();
    let timing = format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{steps}</p:childTnLst></p:cTn><p:prevCondLst>{PREVIOUS}</p:prevCondLst><p:nextCondLst>{NEXT}</p:nextCondLst></p:seq>{beside}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
    );
    slide_xml(&tree, "3080D0", r#"<p:transition advClick="0"/>"#, &timing)
}

pub(crate) fn running(steps: &str, beside: &str) -> Running {
    let show = Running::on(&deck(&[dials(steps, beside)]));
    let unplayed = show.timeline.unplayed();
    assert!(unplayed.is_empty(), "{unplayed:?}");
    show
}

#[test]
fn the_next_click_takes_a_step_with_an_end_to_that_end() {
    let tree = Tree::default();
    let effects = [
        tree.turn(2, 6000, "", ""),
        tree.turn(3, 6000, "", NEXT),
        tree.turn(4, 6000, REMOVED, NEXT),
    ];
    let first = tree.step(WITH_SLIDE, &effects.concat());
    let second = tree.step(ON_CLICK, &tree.turn(5, 1000, "", ""));
    let mut show = running(&(first + &second), "");
    show.wait(2500);
    assert_eq!(show.angles([2, 3, 4]), [125.0, 125.0, 125.0]);
    show.click();
    assert_eq!(show.angles([2, 3, 4, 5]), [300.0, 300.0, 0.0, 0.0]);
    show.wait(500);
    assert_eq!(show.angles([2, 3, 4, 5]), [300.0, 300.0, 0.0, 25.0]);
}

#[test]
fn a_step_without_an_end_plays_on_through_the_steps_after_it() {
    let tree = Tree::default();
    let effects = [
        tree.turn(2, 2000, ENDLESS, ""),
        tree.turn(3, 6000, "", ""),
        tree.turn(4, 6000, "", NEXT),
    ];
    let steps = [
        tree.step(WITH_SLIDE, &effects.concat()),
        tree.step(ON_CLICK, &tree.turn(5, 1000, "", "")),
        tree.step(ON_CLICK, &tree.turn(6, 1000, "", "")),
    ];
    let mut show = running(&steps.concat(), "");
    show.wait(2500);
    assert_eq!(show.angles([2, 3, 4]), [25.0, 125.0, 125.0]);
    // Only the effect that waits for the click stops, where the click finds it.
    show.click();
    show.wait(2000);
    assert_eq!(show.angles([2, 3, 4, 5]), [25.0, 225.0, 125.0, 50.0]);
    show.click();
    show.wait(2000);
    assert_eq!(
        show.angles([2, 3, 4, 5, 6]),
        [25.0, 300.0, 125.0, 50.0, 50.0]
    );
    assert_eq!(show.wakes(), NextChange::Moving, "the repeat goes on");
}

#[test]
fn a_click_past_the_last_step_of_a_slide_it_does_not_leave_takes_the_step_to_its_end() {
    let tree = Tree::default();
    let first = tree.step(WITH_SLIDE, &tree.turn(2, 6000, "", ""));
    let mut show = running(&first, "");
    show.wait(1000);
    show.click();
    assert_eq!(show.step(), (0, 1000), "the slide stays in its last step");
    assert_eq!(show.angles([2]), [300.0]);
    show.wait(1000);
    assert_eq!(show.angles([2]), [300.0]);
}

/// A show of `steps` whose main sequence states `acts` of moving on and back.
fn moving(acts: &str, steps: &str) -> Running {
    let seeking = r#"<p:seq concurrent="1" nextAc="seek">"#;
    let slide = dials(steps, "").replacen(seeking, &format!("<p:seq{acts}>"), 1);
    Running::on(&deck(&[slide]))
}

const SEEKS: &str = r#" concurrent="1" nextAc="seek""#;

#[test]
fn a_sequence_says_what_moving_on_from_a_step_does_to_it() {
    let to_ends = ([150.0, 100.0], [150.0, 100.0]);
    let stopped = ([50.0, 50.0], [50.0, 50.0]);
    let rows = [
        (SEEKS, to_ends),
        (r#" concurrent="0" nextAc="seek""#, to_ends),
        (
            r#" concurrent="1" nextAc="none""#,
            ([125.0, 75.0], [150.0, 100.0]),
        ),
        (r#" concurrent="0" nextAc="none""#, stopped),
        ("", stopped),
    ];
    for (acts, (during, later)) in rows {
        let tree = Tree::default();
        let steps = [
            tree.step(WITH_SLIDE, &tree.turn(2, 3000, "", "")),
            tree.step(ON_CLICK, &tree.turn(3, 2000, "", "")),
            tree.step(ON_CLICK, &tree.turn(4, 1000, "", "")),
        ];
        let mut show = moving(acts, &steps.concat());
        show.wait(1000);
        show.click();
        show.wait(1000);
        show.click();
        show.wait(500);
        let [first, second, third] = show.angles([2, 3, 4]);
        assert_eq!(([first, second], third), (during, 25.0), "{acts}");
        show.wait(2500);
        let [first, second, third] = show.angles([2, 3, 4]);
        assert_eq!(([first, second], third), (later, 50.0), "{acts}");
        assert_eq!(show.wakes(), NextChange::Settled, "{acts}");
    }
}

#[test]
fn going_back_takes_back_the_step_the_show_stands_in_alone() {
    let tree = Tree::default();
    let effects = [tree.turn(2, 2000, ENDLESS, ""), tree.turn(3, 1000, "", "")];
    let steps = [
        tree.step(WITH_SLIDE, &effects.concat()),
        tree.step(ON_CLICK, &tree.turn(4, 2000, "", "")),
    ];
    let mut show = running(&steps.concat(), "");
    show.wait(1500);
    show.click();
    show.wait(1000);
    assert_eq!(show.angles([2, 3, 4]), [25.0, 50.0, 50.0]);
    show.input(Input::Back);
    assert_eq!(show.step().0, 0);
    assert_eq!(show.angles([2, 3, 4]), [25.0, 50.0, 0.0]);
    show.wait(500);
    assert_eq!(
        show.angles([2, 3, 4]),
        [50.0, 50.0, 0.0],
        "the repeat plays on"
    );
    show.click();
    show.wait(500);
    assert_eq!(
        show.angles([2, 3, 4]),
        [75.0, 50.0, 25.0],
        "the step plays from its start"
    );
}

#[test]
fn going_back_past_a_timed_step_starts_it_again_at_once_or_skips_it() {
    // The second step follows the first, the third 500 ms later, the fourth waits for a click.
    let steps = |tree: &Tree| -> String {
        let starts = [
            WITH_SLIDE.to_owned(),
            after(0),
            after(500),
            ON_CLICK.to_owned(),
        ];
        let step = |(spid, start): (u32, &String)| tree.step(start, &tree.turn(spid, 500, "", ""));
        (2..).zip(&starts).map(step).collect()
    };
    let mut show = moving(SEEKS, &steps(&Tree::default()));
    show.wait(3000);
    show.click();
    show.wait(1000);
    assert_eq!(show.angles([2, 3, 4, 5]), [25.0; 4]);
    show.input(Input::Back);
    show.wait(1000);
    assert_eq!(show.angles([2, 3, 4, 5]), [25.0, 25.0, 25.0, 0.0]);
    show.input(Input::Back);
    assert_eq!(show.angles([2, 3, 4, 5]), [25.0, 25.0, 0.0, 0.0]);
    show.wait(100);
    assert_eq!(show.angles([2, 3, 4, 5]), [25.0, 25.0, 5.0, 0.0]);
    // Skipping the timed steps, the last one a click started plays again, however often.
    let skips = format!(r#"{SEEKS} prevAc="skipTimed""#);
    let mut show = moving(&skips, &steps(&Tree::default()));
    show.wait(3000);
    show.click();
    show.wait(1000);
    for _ in 0..2 {
        show.input(Input::Back);
        assert_eq!(show.angles([2, 3, 4, 5]), [25.0, 25.0, 25.0, 0.0]);
        show.wait(200);
        assert_eq!(show.angles([2, 3, 4, 5]), [25.0, 25.0, 25.0, 10.0]);
        show.wait(800);
    }
}

#[test]
fn a_recorded_step_back_in_the_first_step_plays_the_main_sequence_from_its_beginning() {
    let tree = Tree::default();
    let main = tree.step(WITH_SLIDE, &tree.turn(2, 6000, "", ""));
    let pressed = [tree.turn(3, 6000, "", ""), tree.turn(4, 6000, "", PREVIOUS)];
    let beside = tree.trigger(20, NOT_ACTIVE, &tree.step(NOW, &pressed.concat()));
    let back = r#"<p14:triggerEvt type="onPrev" time="2500" objId="2"/>"#;
    let d = deck(&[with_events(&dials(&main, &beside), back)]);
    let mut show = Running::on(&d);
    let summary = show.plan.slide(0).expect("a slide");
    assert!(summary.unplayed.is_empty(), "{:?}", summary.unplayed);
    show.wait(500);
    assert_eq!(show.press(20), Heard::Taken);
    assert_eq!(show.wakes(), NextChange::Moving);
    show.wait(2000);
    assert_eq!(show.step(), (0, 0));
    assert_eq!(show.angles([2, 3, 4]), [0.0, 100.0, 100.0]);
    // The trigger sequence plays on, but for the effect that waits for the step back.
    show.wait(1000);
    assert_eq!(show.angles([2, 3, 4]), [50.0, 150.0, 100.0]);
}

#[test]
fn a_click_on_a_shape_ends_what_waits_for_it_where_it_stands_on_any_level() {
    let clicked = on("onClick", 20, 0);
    let tree = Tree::default();
    let effects = [
        tree.turn(2, 6000, "", &clicked),
        tree.turn(3, 6000, REMOVED, &clicked),
        tree.turn(4, 6000, "", &on("onClick", 20, 500)),
        tree.turning(5, 6000, "", ["", &clicked]),
    ];
    let group = tree.node("par", NOW, &clicked, "", &tree.turn(6, 6000, "", ""));
    let first = tree.node(
        "par",
        WITH_SLIDE,
        "",
        "",
        &(tree.node("par", NOW, "", "", &effects.concat()) + &group),
    );
    let inner = tree.node("par", NOW, "", "", &tree.turn(7, 6000, "", ""));
    let step = tree.node("par", NOW, &clicked, "", &inner);
    let mut show = running(&first, &tree.trigger(21, NOT_ACTIVE, &step));
    assert_eq!(show.press(21), Heard::Taken);
    show.wait(2500);
    assert_eq!(show.press(22), Heard::No, "nothing waits for this shape");
    assert_eq!(
        show.press(20),
        Heard::Noted,
        "the click is the show's own as well"
    );
    let stopped = [125.0, 0.0, 125.0, 125.0, 125.0, 125.0];
    assert_eq!(show.angles([2, 3, 4, 5, 6, 7]), stopped);
    show.wait(1000);
    let later = [125.0, 0.0, 150.0, 125.0, 125.0, 125.0];
    assert_eq!(show.angles([2, 3, 4, 5, 6, 7]), later);
    assert_eq!(show.wakes(), NextChange::Settled);
}

#[test]
fn an_event_ends_a_node_that_has_started_and_the_first_of_several_does() {
    let tree = Tree::default();
    let late = [
        tree.turn(2, 6000, "", &on("onClick", 20, 0)),
        tree.turn(3, 6000, "", &on("onClick", 21, 0)),
    ];
    let either = [on("onClick", 22, 0), on("onClick", 23, 0)].concat();
    let timed = [on("onClick", 23, 0), after(3500)].concat();
    let several = [
        tree.turn(4, 6000, "", &either),
        tree.turn(5, 6000, "", &timed),
    ];
    let groups = [
        tree.node("par", &after(2000), "", "", &late.concat()),
        tree.node("par", NOW, "", "", &several.concat()),
    ];
    let mut show = running(&tree.node("par", WITH_SLIDE, "", "", &groups.concat()), "");
    show.wait(1000);
    show.press(20);
    show.wait(1000);
    show.press(21);
    show.wait(500);
    show.press(22);
    show.wait(1500);
    assert_eq!(
        show.angles([2, 3]),
        [100.0, 0.0],
        "a click before the start counts for nothing, one at it does"
    );
    show.press(23);
    show.wait(1000);
    assert_eq!(show.angles([4, 5]), [125.0, 175.0]);
}

#[test]
fn a_click_ends_a_repeat_of_a_step_already_passed() {
    let tree = Tree::default();
    let repeat = tree.turn(2, 2000, ENDLESS, &on("onClick", 20, 0));
    let steps = [
        tree.step(WITH_SLIDE, &repeat),
        tree.step(ON_CLICK, &tree.turn(3, 1000, "", "")),
    ];
    let mut show = running(&steps.concat(), "");
    show.wait(1600);
    show.click();
    show.wait(1000);
    assert_eq!(show.angles([2, 3]), [30.0, 50.0]);
    assert_eq!(show.press(20), Heard::Noted);
    show.wait(300);
    assert_eq!(show.angles([2, 3]), [30.0, 50.0]);
    assert_eq!(show.wakes(), NextChange::Settled);
}

#[test]
fn a_click_of_the_show_ends_what_waits_for_it_in_a_trigger_sequence_and_the_rest_plays_on() {
    let tree = Tree::default();
    let effects = [
        tree.turn(2, 6000, "", NEXT),
        tree.turn(3, 6000, REMOVED, NEXT),
        tree.turn(4, 6000, "", ""),
    ];
    let mut show = running(
        "",
        &tree.trigger(20, NOT_ACTIVE, &tree.step(NOW, &effects.concat())),
    );
    show.wait(100);
    show.press(20);
    show.wait(2400);
    show.click();
    assert_eq!(show.angles([2, 3, 4]), [120.0, 0.0, 120.0]);
    show.wait(1000);
    assert_eq!(show.angles([2, 3, 4]), [120.0, 0.0, 170.0]);
}

/// Steps of 1000 ms after `first`: at once, 500 ms later, at the next click, at once.
fn timed_steps(tree: &Tree, first: &str) -> String {
    let starts = [
        first.to_owned(),
        after(0),
        after(500),
        ON_CLICK.into(),
        after(0),
    ];
    let step = |(spid, start): (u32, &String)| tree.step(start, &tree.turn(spid, 1000, "", ""));
    (2..).zip(&starts).map(step).collect()
}

/// A slide of steps that start at 0, right after it, 500 ms later, at the next click and right
/// after that one, each 1000 ms long.
pub(crate) fn timed_slide() -> String {
    dials(&timed_steps(&Tree::default(), WITH_SLIDE), "")
}

#[test]
fn a_step_that_states_a_time_starts_by_itself_after_the_step_before_it() {
    let mut show = running(&timed_steps(&Tree::default(), WITH_SLIDE), "");
    assert_eq!(show.wakes(), NextChange::Moving);
    show.wait(1200);
    assert_eq!(show.step(), (1, 200));
    assert_eq!(show.angles([2, 3, 4]), [50.0, 10.0, 0.0]);
    show.wait(900);
    assert_eq!(show.wakes(), NextChange::At(1500), "the third step's start");
    show.wait(900);
    assert_eq!(show.step(), (2, 500));
    // The step after them waits for a click of its own, and the one after that follows it.
    show.wait(3000);
    assert_eq!(show.step(), (2, 3500));
    assert_eq!(show.angles([2, 3, 4, 5, 6]), [50.0, 50.0, 50.0, 0.0, 0.0]);
    show.click();
    for _ in 0..12 {
        show.wait(100);
    }
    assert_eq!(show.step(), (4, 200));
    assert_eq!(show.angles([5, 6]), [50.0, 10.0]);
    // The way there does not matter: one wait past all of it draws the same.
    let mut at_once = running(&timed_steps(&Tree::default(), WITH_SLIDE), "");
    at_once.wait(6000);
    at_once.click();
    at_once.wait(1200);
    assert_eq!((at_once.at, at_once.route), (show.at, show.route));
}

#[test]
fn a_timed_step_of_a_trigger_sequence_starts_by_itself_too() {
    let tree = Tree::default();
    let steps = timed_steps(&tree, NOW);
    let mut show = running("", &tree.trigger(20, NOT_ACTIVE, &steps));
    show.wait(100);
    show.press(20);
    show.wait(3000);
    assert_eq!(show.angles([2, 3, 4, 5]), [50.0, 50.0, 25.0, 0.0]);
    show.wait(1900);
    show.press(20);
    show.wait(1500);
    assert_eq!(show.angles([2, 3, 4, 5, 6]), [50.0, 50.0, 50.0, 50.0, 25.0]);
}

#[test]
fn a_click_on_a_trigger_shape_while_its_step_plays_does_what_restart_says() {
    // Pressed at 0, 1000 and 3500: during the first step, then after what that started.
    let steps = |tree: &Tree, two: bool| {
        let first = tree.step(NOW, &tree.turn(2, 2000, "", ""));
        match two {
            true => first + &tree.step(ON_CLICK, &tree.turn(3, 2000, "", "")),
            false => first,
        }
    };
    let angles = |restart: &str, two: bool| {
        let tree = Tree::default();
        let steps = steps(&tree, two);
        let mut show = running("", &tree.trigger(20, restart, &steps));
        show.press(20);
        show.wait(1000);
        show.press(20);
        show.wait(500);
        let during = show.angles([2, 3]);
        show.wait(2000);
        show.press(20);
        show.wait(500);
        (during, show.angles([2, 3]))
    };
    // One step: taken to its end, or started again; after its end started again but for `never`.
    assert_eq!(angles(NOT_ACTIVE, false), ([100.0, 0.0], [25.0, 0.0]));
    for always in ["", r#" restart="always""#] {
        assert_eq!(angles(always, false), ([25.0, 0.0], [25.0, 0.0]));
    }
    let never = r#" restart="never""#;
    assert_eq!(angles(never, false), ([100.0, 0.0], [100.0, 0.0]));
    // Two steps: the press starts the second, and once that has ended the first again.
    assert_eq!(angles(NOT_ACTIVE, true), ([100.0, 25.0], [25.0, 0.0]));
    for always in ["", r#" restart="always""#] {
        assert_eq!(angles(always, true), ([25.0, 0.0], [25.0, 0.0]));
    }
    assert_eq!(angles(never, true), ([100.0, 25.0], [100.0, 100.0]));
}

/// A group of `kind` beside the main sequence whose steps turn a dial each, `(dial, start, ms,
/// attributes)`.
fn group(kind: &str, attrs: &str, steps: &[(u32, &str, u32, &str)]) -> Running {
    let tree = Tree::default();
    let children: String = steps
        .iter()
        .map(|(spid, start, ms, attrs)| {
            let effects = tree.node("par", NOW, "", "", &tree.turn(*spid, *ms, "", ""));
            tree.node("par", start, "", attrs, &effects)
        })
        .collect();
    let main = tree.step(WITH_SLIDE, &tree.turn(4, 6000, "", ""));
    let beside = tree.node(kind, NOW, "", attrs, &children);
    running(&main, &beside)
}

#[test]
fn the_start_of_a_step_of_an_exclusive_group_ends_the_one_that_plays() {
    let (first, second) = (after(500), after(1500));
    let steps = [(2, &*first, 4000, ""), (3, &*second, 2000, "")];
    let mut show = group("excl", "", &steps);
    show.wait(5000);
    assert_eq!(show.angles([2, 3, 4]), [50.0, 100.0, 250.0]);
    let mut beside = group("par", "", &steps);
    beside.wait(5000);
    assert_eq!(beside.angles([2, 3, 4]), [200.0, 100.0, 250.0]);
}

#[test]
fn clicks_play_the_steps_of_an_exclusive_group_until_its_last_has_ended() {
    let (first, second) = (on("onClick", 20, 0), on("onClick", 21, 0));
    let steps = [(2, &*first, 4000, ""), (3, &*second, 1500, "")];
    for (kind, stopped) in [("excl", 50.0), ("par", 200.0)] {
        let mut show = group(kind, "", &steps);
        show.wait(1000);
        assert_eq!(show.press(20), Heard::Noted);
        show.wait(1000);
        assert_eq!(show.press(21), Heard::Noted);
        show.wait(4000);
        assert_eq!(show.angles([2, 3]), [stopped, 75.0], "{kind}");
        // No step plays any more: the group has ended, and the click is the show's.
        assert_ne!(show.press(20), Heard::Taken, "{kind}");
        show.wait(500);
        assert_eq!(show.angles([2, 3]), [stopped, 75.0], "{kind}");
    }
    // A click on a step another has stopped starts it anew, and stops that other.
    let mut show = group("excl", "", &steps);
    for press in [20, 21, 20] {
        show.wait(1000);
        show.press(press);
    }
    show.wait(500);
    assert_eq!(show.angles([2, 3]), [25.0, 50.0]);
}

#[test]
fn a_group_that_plays_until_something_ends_it_keeps_its_steps_waiting() {
    let (first, second) = (on("onClick", 20, 0), on("onClick", 21, 0));
    let steps = [(2, &*first, 1000, ""), (3, &*second, 1000, "")];
    for kind in ["excl", "par"] {
        let mut show = group(kind, r#" dur="indefinite""#, &steps);
        for press in [20, 21, 20] {
            show.wait(2000);
            assert_eq!(show.press(press), Heard::Noted, "{kind}");
        }
        show.wait(500);
        assert_eq!(show.angles([2, 3]), [25.0, 50.0], "{kind}");
    }
}

#[test]
fn a_step_of_a_group_pressed_while_it_plays_follows_its_own_restart() {
    let clicked = on("onClick", 20, 0);
    let rows = [
        ("", 25.0),
        (r#" restart="always""#, 25.0),
        (NOT_ACTIVE, 75.0),
        (r#" restart="never""#, 75.0),
    ];
    for (restart, during) in rows {
        let mut show = group("par", "", &[(2, &clicked, 2000, restart)]);
        show.press(20);
        show.wait(1000);
        show.press(20);
        show.wait(500);
        assert_eq!(show.angles([2]), [during], "{restart}");
    }
}

#[test]
fn what_a_sound_begins_and_ends_counts_for_the_nodes_that_wait_for_its_node() {
    let tree = Tree::default();
    let sound = tree.id();
    let effects = [
        tree.turn(2, 6000, "", &of_node("begin", sound, 500)),
        tree.turn(3, 6000, "", &of_node("end", sound, 0)),
    ];
    let media = format!(
        r#"<p:audio><p:cMediaNode vol="80000"><p:cTn id="{sound}" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="30"/></p:tgtEl></p:cMediaNode></p:audio>"#
    );
    let waiting = tree
        .trigger(20, "", &tree.step(NOW, &tree.turn(4, 6000, "", "")))
        .replace(&on("onClick", 20, 0), &of_node("end", sound, 0));
    let steps = tree.step(WITH_SLIDE, &effects.concat());
    let mut show = running(&steps, &(media + &waiting));
    show.wait(1000);
    assert_eq!(show.fire(30, TriggerEvent::MediaBegan), Heard::Noted);
    show.wait(1500);
    assert_eq!(show.angles([2, 3, 4]), [75.0, 125.0, 0.0]);
    // A trigger sequence may wait for the end of a sound.
    assert_eq!(show.fire(30, TriggerEvent::MediaEnded), Heard::Taken);
    show.wait(1000);
    assert_eq!(show.angles([2, 3, 4]), [75.0, 125.0, 50.0]);
}

#[test]
fn a_node_waits_for_another_wherever_it_stands() {
    // Its beginning and its end, the other later in the same group and in a trigger sequence.
    let tree = Tree::default();
    let later = tree.turn(4, 1000, "", "").replacen(NOW, &after(1500), 1);
    let pressed = tree.turn(5, 1000, "", "");
    let id = |xml: &str| -> u32 {
        let at = xml.find("id=\"").expect("a node") + 4;
        let end = xml[at..].find('"').expect("a node") + at;
        xml[at..end].parse().expect("a number")
    };
    let (later_id, pressed_id) = (id(&later), id(&pressed));
    let effects = [
        tree.turn(2, 6000, "", &of_node("end", later_id, 0)),
        tree.turn(3, 6000, "", &of_node("onBegin", later_id, 500)),
        tree.turn(6, 6000, "", &of_node("begin", pressed_id, 0)),
        tree.turn(7, 6000, "", &of_node("end", pressed_id, 0)),
    ];
    let main = tree.step(WITH_SLIDE, &(effects.concat() + &later));
    let trigger = tree.trigger(20, NOT_ACTIVE, &tree.step(NOW, &pressed));
    let mut show = running(&main, &trigger);
    show.wait(2000);
    assert_eq!(show.press(20), Heard::Taken);
    show.wait(3000);
    assert_eq!(show.angles([2, 3, 6, 7]), [125.0, 100.0, 100.0, 150.0]);
}

#[test]
fn the_media_is_told_what_started_and_how_long_ago() {
    let tree = Tree::default();
    let steps = [
        tree.step(WITH_SLIDE, &tree.turn(2, 1000, "", "")),
        tree.step(&after(0), &tree.turn(3, 1000, "", "")),
        tree.step(ON_CLICK, &tree.turn(4, 1000, "", "")),
    ];
    let trigger = tree.trigger(20, NOT_ACTIVE, &tree.step(NOW, &tree.turn(5, 1000, "", "")));
    let mut show = running(&steps.concat(), &trigger);
    let cues = |show: &mut Running| show.plan.take_cues(&show.at, &mut show.route);
    assert_eq!(cues(&mut show), [(MediaCue::Step(0), 0)]);
    show.wait(1200);
    assert_eq!(cues(&mut show), [(MediaCue::Step(1), 200)]);
    show.press(20);
    show.click();
    let pressed = MediaCue::Trigger {
        sequence: 0,
        click: 0,
    };
    assert_eq!(
        cues(&mut show),
        [(pressed, 0), (MediaCue::Next, 0), (MediaCue::Step(2), 0)]
    );
    show.input(Input::Back);
    assert_eq!(
        cues(&mut show),
        [(MediaCue::Previous, 0), (MediaCue::TakenBack(2), 0)],
        "the step the show comes back to stays as it is"
    );
    assert!(cues(&mut show).is_empty(), "each is told once");
    // Come to from the slide after it, the step started some time ago.
    show.at = Position::Step {
        slide: 0,
        step: 2,
        t: 1000,
        shown: 0,
    };
    show.route = Route::new();
    assert_eq!(cues(&mut show), [(MediaCue::Stands(2), 1000)]);
}

#[test]
fn a_step_back_stands_at_the_end_of_the_step_before() {
    let tree = Tree::default();
    let steps = [
        tree.step(WITH_SLIDE, &tree.turn(2, 1000, "", "")),
        tree.step(ON_CLICK, &tree.turn(3, 1000, "", "")),
        tree.step(ON_CLICK, &tree.turn(4, 1000, "", "")),
    ];
    let mut show = running(&steps.concat(), "");
    show.click();
    show.wait(10);
    show.click();
    show.wait(10);
    show.input(Input::Back);
    assert_eq!(show.step(), (1, 1000), "though it started 20 ms ago");
    assert_eq!(show.angles([2, 3, 4]), [50.0, 50.0, 0.0]);
    show.wait(500);
    assert_eq!(show.step(), (1, 1500));
    show.click();
    assert_eq!(show.step(), (2, 0));
}

#[test]
fn a_slide_stays_until_what_plays_beside_its_steps_has_ended() {
    let tree = Tree::default();
    let main = tree.step(WITH_SLIDE, &tree.turn(2, 1000, "", ""));
    let late = tree.node("par", &after(2000), "", "", &tree.turn(3, 1000, "", ""));
    let slide = dials(&main, &tree.node("par", NOW, "", "", &late));
    let timed = slide.replace(r#"advClick="0""#, r#"advClick="0" advTm="1500""#);
    let d = deck(&[timed, dials("", "")]);
    let mut show = Running::on(&d);
    show.wait(2999);
    assert_eq!(show.angles([2, 3]), [50.0, 49.95]);
    assert_eq!(show.at.slide(), Some(0));
    show.wait(1);
    assert_eq!(show.at.slide(), Some(1));
}

#[test]
fn a_slide_that_waits_for_nothing_draws_the_same_by_its_route_as_by_its_step_and_time() {
    let tree = Tree::default();
    let steps = [
        tree.step(ON_CLICK, &tree.turn(2, 1000, "", "")),
        tree.step(ON_CLICK, &tree.turn(3, 1500, REMOVED, "")),
        tree.step(ON_CLICK, &tree.turn(4, 2000, "", "")),
    ];
    let mut show = running(&steps.concat(), "");
    let same = |show: &Running| {
        let (step, t) = show.step();
        let plain = show.timeline.state(&At::step(step, t));
        assert_eq!(show.timeline.state(&show.place()), plain, "{step}, {t}");
    };
    for wait in [0, 400, 1700, 2500, 100] {
        same(&show);
        show.wait(wait);
        same(&show);
        show.click();
    }
    for _ in 0..3 {
        show.input(Input::Back);
        same(&show);
    }
}

#[test]
fn an_edit_keeps_what_has_come_on_the_slide() {
    let slide = |ms: u32| {
        let tree = Tree::default();
        let main = tree.step(WITH_SLIDE, &tree.turn(2, ms, "", &on("onClick", 20, 0)));
        let pressed = tree.step(NOW, &tree.turn(3, 6000, "", ""));
        dials(&main, &tree.trigger(21, NOT_ACTIVE, &pressed))
    };
    let mut show = Running::on(&deck(&[slide(6000)]));
    show.wait(500);
    show.press(21);
    show.wait(1000);
    show.press(20);
    show.wait(500);
    let edited = deck(&[slide(4000)]);
    show.plan.update(&edited, 0);
    show.timeline = SlideTimeline::read(&edited, 0).expect("reads");
    assert_eq!(show.angles([2, 3]), [75.0, 75.0]);
    show.wait(500);
    assert_eq!(show.angles([2, 3]), [75.0, 100.0]);
}

#[test]
fn a_position_reached_another_way_keeps_the_slides_trigger_sequences() {
    // A viewer that holds a step at its end (reduced motion) moves the position itself.
    let tree = Tree::default();
    let main = tree.step(ON_CLICK, &tree.turn(2, 1000, "", ""));
    let trigger = tree.trigger(20, NOT_ACTIVE, &tree.step(NOW, &tree.turn(3, 6000, "", "")));
    let mut show = running(&main, &trigger);
    show.press(20);
    show.wait(1000);
    show.click();
    show.at = Position::Step {
        slide: 0,
        step: 1,
        t: 1000,
        shown: 1000,
    };
    assert_eq!(show.angles([2, 3]), [50.0, 50.0]);
    show.wait(1000);
    assert_eq!(show.step(), (1, 2000));
    assert_eq!(show.angles([2, 3]), [50.0, 100.0]);
}
