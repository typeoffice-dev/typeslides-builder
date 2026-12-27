//! What the show's plan keeps of one slide (`docs/design/playback.md`, 「슬라이드의 진행」): its
//! steps and trigger sequences with their lengths, its transition, when it moves on, and what was
//! recorded with it.

use std::borrow::Cow;
use std::collections::BTreeMap;

use typeslides_model::deck::Deck;
use typeslides_model::schema::p;

use crate::clock::{CallPlace, MediaCall, TimedCall};
use crate::course::{Awaited, Came, Course, Run};
use crate::input::{Fired, TriggerEvent};
use crate::motion::moves_on_after;
use crate::ms;
use crate::recorded::Recorded;
use crate::slide_timing::{AtCourse, SlideTiming};
use crate::stage::{Rules, Stage};
use crate::timeline::{Step, Timeline, Unplayed};
use crate::transition::{Transition, stated};

/// How long a step of a sequence plays, in ms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Length {
    /// When it ends, from its start; `None` for one that plays until something ends it, or in
    /// which something may still start.
    pub end: Option<u32>,
    /// When what has started in it has ended; `None` for one that plays until something ends it.
    pub rest: Option<u32>,
    /// When the last of what has an end in it has ended, and what has none has started.
    pub reach: u32,
    /// How long after the end of the step before it it starts by itself; `None` for one that
    /// waits for a click.
    pub after: Option<u32>,
}

impl Length {
    fn of(step: &Step) -> Self {
        let rest = step.end.or_else(|| {
            step.behaviours.iter().try_fold(0.0_f64, |rest, b| {
                b.time.end().filter(|e| e.is_finite()).map(|e| rest.max(e))
            })
        });
        let reach = step.behaviours.iter().map(|b| {
            let end = b.time.end().filter(|e| e.is_finite());
            end.unwrap_or(b.time.begin())
        });
        let reach = reach.filter(|at| at.is_finite()).fold(0.0, f64::max);
        Self {
            end: step.end.map(ms),
            rest: rest.map(ms),
            reach: ms(reach),
            after: step.after.map(ms),
        }
    }
}

/// How long everything of a slide plays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lengths {
    pub steps: Vec<Length>,
    /// What plays beside the sequences, from the slide's start.
    pub beside: Length,
    /// The clicks of each trigger sequence.
    pub triggers: Vec<Vec<Length>>,
    /// Whether a node is timed by one of another step or sequence, so that the start of one may
    /// change how long another plays.
    pub linked: bool,
}

impl Lengths {
    fn of(timeline: &Timeline) -> Self {
        Self {
            steps: timeline.steps.iter().map(|step| Length::of(step)).collect(),
            beside: Length::of(&timeline.beside),
            triggers: timeline
                .triggers
                .iter()
                .map(|t| t.clicks.iter().map(|step| Length::of(step)).collect())
                .collect(),
            linked: timeline.linked,
        }
    }
}

/// What the event of a trigger sequence does once the sequence has started (`p:cTn@restart`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Restart {
    /// It starts the sequence again from its first step.
    Always,
    /// It starts the next step, and the first again once the last has ended.
    WhenNotActive,
    /// It starts the next step, and nothing once the last has ended.
    Never,
}

impl Restart {
    /// `restart` states nothing as `always` does ([MS-OI29500], the default of `p:cTn@restart`).
    fn of(restart: Option<&p::TLTimeNodeRestartType>) -> Self {
        match restart {
            Some(p::TLTimeNodeRestartType::WhenNotActive) => Self::WhenNotActive,
            Some(p::TLTimeNodeRestartType::Never) => Self::Never,
            _ => Self::Always,
        }
    }
}

/// The first trigger sequence of `timeline` each event starts.
fn heard_by(timeline: &Timeline) -> BTreeMap<Fired, usize> {
    let mut heard = BTreeMap::new();
    for (sequence, trigger) in timeline.triggers.iter().enumerate() {
        let fired = Fired {
            spid: trigger.shape.clone(),
            event: trigger.event.clone(),
        };
        heard.entry(fired).or_insert(sequence);
    }
    heard
}

/// What the plan keeps of one slide. The lengths are those the slide plays before anything its
/// nodes wait for has come.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideSummary {
    /// The slide's key.
    pub key: String,
    /// When each step settles, from its start; `None` for one that plays until ended.
    pub step_ends: Vec<Option<u32>>,
    /// How many of its clicks are of its master and its layout: the steps they start come before
    /// the ones of the slide's own.
    pub inherited_clicks: usize,
    /// The transition into the slide.
    pub transition: Option<Transition>,
    /// Whether a click moves past the slide's last step (`advClick`).
    pub advance_on_click: bool,
    /// How long after its transition the slide moves on by itself (`advTm`).
    pub advance_after: Option<u32>,
    /// Whether the show skips it (`p:sld@show="0"`).
    pub hidden: bool,
    /// Each trigger sequence's shape (`p:spTgt@spid`) and how many clicks it plays.
    pub triggers: Vec<(String, usize)>,
    /// The event each trigger sequence starts on, sequence for sequence with `triggers`.
    pub trigger_events: Vec<TriggerEvent>,
    /// When each click of each trigger sequence settles, from its start, sequence for sequence
    /// with `triggers`; `None` for a click that plays until ended.
    pub trigger_click_ends: Vec<Vec<Option<u32>>>,
    /// When each click was recorded (the slide's event list, else its `TIMING` tag), in ms after
    /// its transition ended: the `k`th time moves the show on as its `k`th click does when the
    /// show uses timings. A record past the slide's last step starts nothing.
    pub recorded: Vec<u32>,
    /// The recorded media events of the slide's event list (`p14:playEvt`, `p14:pauseEvt`,
    /// `p14:resumeEvt`, `p14:stopEvt`, `p14:seekEvt`) as media calls, each placed in the step the
    /// recorded inputs have started by its time and timed from that step's start.
    pub recorded_media: Vec<TimedCall>,
    /// What of the slide's show the plan reads and does not play.
    pub unplayed: Vec<Unplayed>,
    /// The recorded inputs in time order: the next clicks of `recorded`, the steps back and the
    /// inputs on shapes.
    pub(crate) records: Vec<Came>,
    /// The first trigger sequence each event starts.
    pub(crate) heard_by: BTreeMap<Fired, usize>,
    /// What each trigger sequence's event does once it has started.
    pub(crate) restarts: Vec<Restart>,
    /// Whether going back plays the last step a click started again
    /// (`p:seq@prevAc="skipTimed"`).
    pub(crate) skips_timed: bool,
    /// The lengths of the steps, before anything the slide's nodes wait for has come.
    lengths: Lengths,
    /// The timing of a slide whose nodes wait for something, which is read again once it comes.
    timing: Option<SlideTiming>,
}

impl SlideSummary {
    /// The summary of the slide at `index` of `deck`.
    #[must_use]
    pub fn of(deck: &Deck, index: usize) -> Option<Self> {
        let slide = deck.slides.get(index)?;
        let timing = SlideTiming::read(deck, index, None);
        let read = &*timing.timeline;
        let lengths = Lengths::of(read);
        let t = stated(deck, slide).map(|(t, _)| t);
        let Recorded {
            inputs,
            media,
            unplayed,
        } = Recorded::of(deck, slide);
        let ends = |steps: &[Length]| steps.iter().map(|step| step.end).collect::<Vec<_>>();
        let mut out = Self {
            key: slide.key.clone(),
            step_ends: ends(&lengths.steps),
            inherited_clicks: read.inherited_clicks,
            transition: Transition::of(t, &slide.key),
            advance_on_click: t.and_then(|t| t.adv_click).unwrap_or(true),
            advance_after: t.and_then(moves_on_after),
            hidden: slide.slide.show == Some(false),
            triggers: read
                .triggers
                .iter()
                .map(|t| (t.shape.clone(), t.clicks.len()))
                .collect(),
            trigger_events: read.triggers.iter().map(|t| t.event.clone()).collect(),
            trigger_click_ends: lengths.triggers.iter().map(|clicks| ends(clicks)).collect(),
            recorded: inputs
                .iter()
                .filter(|came| came.what == Awaited::Next)
                .map(|came| came.at)
                .collect(),
            recorded_media: Vec::new(),
            unplayed,
            records: inputs,
            heard_by: heard_by(read),
            restarts: read
                .triggers
                .iter()
                .map(|t| Restart::of(t.restart.as_ref()))
                .collect(),
            skips_timed: read.skips_timed,
            lengths,
            timing: None,
        };
        out.timing = timing.waits().then_some(timing);
        let (media, hurried) = out.placed(&media);
        out.recorded_media = media;
        if hurried {
            out.unplayed.push(Unplayed {
                target: None,
                what: "more recorded inputs than a slide follows",
            });
        }
        Some(out)
    }

    /// The slide's timing where something of it waits for what comes, to be shared with what draws
    /// the slide.
    pub(crate) fn timing(&self) -> Option<&SlideTiming> {
        self.timing.as_ref()
    }

    /// Whether something of the slide waits for an input on a shape: a trigger sequence, or a node
    /// that starts or ends with one.
    #[must_use]
    pub fn awaits_input(&self) -> bool {
        let awaited = self.timing.iter().flat_map(|t| &t.timeline.awaits);
        let nodes = awaited.filter_map(|awaited| match awaited {
            Awaited::On(fired) => Some(&fired.event),
            _ => None,
        });
        let mut events = self.trigger_events.iter().chain(nodes);
        events.any(|event| !event.from_media())
    }

    pub(crate) fn steps(&self) -> usize {
        self.step_ends.len().max(1)
    }

    /// The time at which step `step` stands when the show comes to it from after it: its end, or
    /// its start for one that plays until something ends it.
    pub(crate) fn settles(&self, step: usize) -> u32 {
        let length = self.lengths.steps.get(step);
        length.and_then(|step| step.rest).unwrap_or(0)
    }

    /// How far step `step` reaches, in ms: its end, or for one that plays until something ends it
    /// the last end within it.
    pub(crate) fn reach(&self, step: usize) -> u32 {
        let length = self.lengths.steps.get(step);
        length.map_or(0, |length| length.end.unwrap_or(length.reach))
    }

    /// How long step `step` holds the slide back from moving on by itself, in ms: nothing for one
    /// that plays until something ends it.
    pub(crate) fn holds(&self, step: usize) -> u32 {
        let length = self.lengths.steps.get(step);
        length.and_then(|length| length.rest).unwrap_or(0)
    }

    /// How long after the end of step `step` the one after it starts by itself, in ms; `None` where
    /// it waits for a click: it states no time of its own, or the step has no end to count from.
    pub(crate) fn follows(&self, step: usize) -> Option<u32> {
        let next = self.lengths.steps.get(step + 1)?;
        self.lengths.steps.get(step)?.end?;
        next.after
    }

    /// Whether a click starts step `step`: step 0 starts with the slide and a timed one by itself.
    fn on_click(&self, step: usize) -> bool {
        let length = self.lengths.steps.get(step);
        step > 0 && length.is_some_and(|step| step.after.is_none())
    }

    /// How many of the steps up to `step` a click starts.
    pub(crate) fn clicks_to(&self, step: usize) -> usize {
        (1..=step).filter(|step| self.on_click(*step)).count()
    }

    /// The last of the steps up to `step` that a click starts.
    pub(crate) fn last_clicked(&self, step: usize) -> Option<usize> {
        (1..=step).rev().find(|step| self.on_click(*step))
    }

    /// The slide with what has come on it, `None` where its nodes wait for nothing, and the lengths of
    /// its steps.
    pub(crate) fn read(&self, course: &Course) -> (Option<AtCourse<'_>>, Cow<'_, Lengths>) {
        match &self.timing {
            Some(timing) => {
                let timeline = timing.at(Some(course));
                let lengths = Lengths::of(&timeline);
                (Some(timeline), Cow::Owned(lengths))
            }
            None => (None, Cow::Borrowed(&self.lengths)),
        }
    }

    /// The lengths of the slide's steps before anything has come on it.
    pub(crate) fn lengths_at_rest(&self) -> &Lengths {
        &self.lengths
    }

    /// The slide before anything its nodes wait for has come; `None` where they wait for nothing.
    pub(crate) fn at_rest(&self) -> Option<&Timeline> {
        self.timing.as_ref().map(|timing| &*timing.timeline)
    }

    /// Whether the step after the last one `runs` started of `steps`, the main sequence's or a trigger
    /// sequence's, starts by itself, whatever has come.
    pub(crate) fn chained(&self, sequence: Option<usize>, runs: &[Run]) -> bool {
        let steps = match sequence {
            Some(sequence) => self.lengths.triggers.get(sequence),
            None => Some(&self.lengths.steps),
        };
        let next = steps.and_then(|steps| steps.get(runs.len()));
        next.is_some_and(|step| step.after.is_some())
    }

    /// `course` with every step that has not started, of the main sequence and of the trigger
    /// sequences that have, started at `at`.
    pub(crate) fn all_started(&self, course: &Course, at: i64) -> Course {
        let mut course = course.clone();
        let steps = course.steps.len().max(self.steps());
        course.steps.resize(steps, Run::from(at));
        for (sequence, runs) in course.triggers.iter_mut() {
            let clicks = self.triggers.get(sequence).map_or(0, |(_, clicks)| *clicks);
            runs.resize(runs.len().max(clicks), Run::from(at));
        }
        course
    }

    /// The recorded media events `media` as media calls: an event falls in the step the recorded
    /// inputs have started by its time, timed from that step's start, so a click that comes
    /// earlier than the recorded one keeps the media with its step. Where the record steps back,
    /// a step may start twice, and the events keep their times on the slide. With them, whether the
    /// inputs were too many to read the slide for each of them.
    fn placed(&self, media: &[(u32, String, MediaCall)]) -> (Vec<TimedCall>, bool) {
        let on_slide = self
            .records
            .iter()
            .any(|came| came.what == Awaited::Previous);
        let rules = Rules {
            timings: true,
            animations: true,
        };
        let mut stage = Stage::standing(0, self, 0, 0, 0);
        let mut ahead = None;
        let calls = media
            .iter()
            .map(|(at, spid, call)| {
                let (place, from) = if on_slide {
                    (CallPlace::Slide, 0)
                } else {
                    let ahead = ahead.get_or_insert_with(|| stage.ahead(self));
                    stage.pass(ahead, rules, at.saturating_sub(stage.now()));
                    (CallPlace::Step(stage.step()), stage.started())
                };
                TimedCall {
                    place,
                    at: (i64::from(*at) - from) as f64,
                    spid: spid.clone(),
                    call: call.clone(),
                    length: None,
                }
            })
            .collect();
        (calls, stage.hurried())
    }
}
