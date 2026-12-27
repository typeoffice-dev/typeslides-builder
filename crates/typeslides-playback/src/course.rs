//! What has come on the slide shown (`docs/design/playback.md`, 「슬라이드에서 일어난 일」): when each
//! click step and each click of a trigger sequence started, and the events the slide's time
//! nodes wait for. A position carries it ([`crate::At`]), so what an event starts or ends draws
//! the same at every position of the slide, however the show got there.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::input::Fired;

/// What a time node's start or end waits for while the show runs (`p:cond@evt`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Awaited {
    /// The show's next click (`onNext`).
    Next,
    /// The show going back a step (`onPrev`).
    Previous,
    /// An event on a shape or on its media.
    On(Fired),
}

/// Something awaited that came.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Came {
    /// When, in ms of the slide's clock.
    pub at: u32,
    pub what: Awaited,
}

/// A step of the main sequence, or a click of a trigger sequence, that has started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Run {
    /// When it started, in ms of the slide's clock: before 0 for a step the show came back to.
    /// `None` when nothing tells.
    pub start: Option<i64>,
    /// When the input came that moved on from it, or that found nothing after it.
    pub passed: Option<u32>,
}

impl Run {
    /// A step that started `at` ms into the slide's clock and plays.
    pub(crate) fn from(at: i64) -> Self {
        Self {
            start: Some(at),
            passed: None,
        }
    }

    /// How long after its start the time `now` is, in ms.
    pub(crate) fn since(&self, now: u32) -> Option<f64> {
        self.start.map(|start| (i64::from(now) - start) as f64)
    }
}

/// The trigger sequences started, in the order they were, and the clicks of each.
#[derive(Clone, Default)]
pub(crate) struct Sequences {
    started: BTreeMap<usize, (usize, Vec<Run>)>,
    /// The place of each sequence in that order.
    places: BTreeMap<usize, usize>,
}

impl Sequences {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (usize, &Vec<Run>)> {
        self.started
            .values()
            .map(|(sequence, runs)| (*sequence, runs))
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = (usize, &mut Vec<Run>)> {
        self.started
            .values_mut()
            .map(|(sequence, runs)| (*sequence, runs))
    }

    /// The place of `sequence` among those started, which only grows from one to the next.
    pub(crate) fn place(&self, sequence: usize) -> Option<usize> {
        self.places.get(&sequence).copied()
    }

    /// The clicks of `sequence` that have started.
    pub(crate) fn runs(&self, sequence: usize) -> &[Run] {
        let started = self.place(sequence).and_then(|at| self.started.get(&at));
        started.map_or(&[][..], |(_, runs)| runs)
    }

    pub(crate) fn runs_mut(&mut self, sequence: usize) -> Option<&mut Vec<Run>> {
        let place = self.place(sequence)?;
        self.started.get_mut(&place).map(|(_, runs)| runs)
    }

    /// `sequence` starts, or starts a click of it, and stands after every other one, with `runs`.
    pub(crate) fn start(&mut self, sequence: usize, runs: Vec<Run>) {
        let place = self.started.last_key_value().map_or(0, |(at, _)| at + 1);
        if let Some(before) = self.places.insert(sequence, place) {
            self.started.remove(&before);
        }
        self.started.insert(place, (sequence, runs));
    }
}

/// As the list of the sequences: the places are not part of what has come.
impl fmt::Debug for Sequences {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl PartialEq for Sequences {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl Eq for Sequences {}

impl PartialOrd for Sequences {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Sequences {
    fn cmp(&self, other: &Self) -> Ordering {
        self.iter().cmp(other.iter())
    }
}

impl Hash for Sequences {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.started.len().hash(state);
        for started in self.iter() {
            started.hash(state);
        }
    }
}

/// What has come on the slide shown, on the slide's clock: the time since its first step
/// started. The route of a running show keeps it ([`crate::Route::at`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Course {
    /// The time the position stands at.
    pub(crate) now: u32,
    /// The steps started, step 0 first; the last one is the position's.
    pub(crate) steps: Vec<Run>,
    pub(crate) triggers: Sequences,
    /// What came that the slide's nodes wait for, in order.
    pub(crate) events: Vec<Came>,
    /// Whether steps that are timed by one another started by a reading older than the starts before
    /// them: more of them followed one another in one frame than the show reads the slide for.
    pub(crate) hurried: bool,
}

impl Course {
    /// A slide standing `t` ms into step `step`, `shown` ms after its transition ended, of which
    /// nothing else is known.
    pub(crate) fn standing(step: usize, t: u32, shown: u32) -> Self {
        let mut course = Self::default();
        course.bring_to(step, t, shown);
        course
    }

    /// Brings the main sequence to a time `t` into step `step`; nothing tells when the steps
    /// before it that it had not started did.
    pub(crate) fn bring_to(&mut self, step: usize, t: u32, shown: u32) {
        self.now = shown;
        self.steps.truncate(step);
        for run in &mut self.steps {
            run.passed.get_or_insert(shown);
        }
        self.steps.resize(
            step,
            Run {
                start: None,
                passed: Some(0),
            },
        );
        self.steps.push(Run::from(i64::from(shown) - i64::from(t)));
    }

    /// Whether `other` holds the same as this one but for the time it stands at.
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        self.steps == other.steps
            && self.triggers == other.triggers
            && self.events == other.events
            && self.hurried == other.hurried
    }

    /// The clicks of the trigger sequence `sequence` that have started.
    pub(crate) fn clicks(&self, sequence: usize) -> &[Run] {
        self.triggers.runs(sequence)
    }
}
