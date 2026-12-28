//! The slide a running show stands on (`docs/design/playback.md`, 「슬라이드에서 일어난 일」): the
//! steps and trigger sequences it has started, and how far its recorded inputs have been
//! replayed. Inputs and time move it on; the route keeps it between two of them.
//!
//! Bound: at most [`MOST_EVENTS`] events the slide's nodes wait for and as many cues nobody has
//! taken; an event past them is not kept.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::course::{Awaited, Came, Course, Run};
use crate::input::Fired;
use crate::show::Position;
use crate::slide_timing::AtCourse;
use crate::summary::{Length, Lengths, Restart, SlideSummary};

/// The most events a slide's nodes wait for that a stage keeps, and the most cues.
const MOST_EVENTS: usize = 1024;

/// The most work the readings of a slide take while time passes once, for recorded inputs, for
/// events of its media and for steps that follow one another, in the units a reading counts ([`crate::timeline::Timeline::took`]).
/// Past it the show goes by the last reading.
const MAX_AHEAD: usize = 1 << 21;

/// How the show plays its slides' times.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rules {
    /// Whether it follows the recorded times.
    pub timings: bool,
    /// Whether it plays effects; without, each step stands at its end from its start.
    pub animations: bool,
}

impl Rules {
    /// When a step of this length has ended.
    fn end(self, length: Option<&Length>) -> Option<u32> {
        match self.animations {
            true => length.map_or(Some(0), |length| length.end),
            false => Some(0),
        }
    }

    /// When what has started in it has ended; its start for one that plays until something ends
    /// it, which holds nothing back.
    fn rest(self, length: Option<&Length>) -> u32 {
        match self.animations {
            true => length.and_then(|length| length.rest).unwrap_or(0),
            false => 0,
        }
    }

    /// How long after the end of the step before it a step starts by itself.
    fn after(self, length: Option<&Length>) -> Option<u32> {
        let after = length?.after?;
        Some(if self.animations { after } else { 0 })
    }

    /// When the step after the one `runs` stand in starts by itself. One that something moved on
    /// from before it had ended was taken to its end then.
    fn follows(self, runs: &[Run], steps: &[Length]) -> Option<i64> {
        let run = runs.last()?;
        let after = self.after(steps.get(runs.len()))?;
        let end = self.end(steps.get(runs.len() - 1))?;
        let end = run.start? + i64::from(end);
        let end = run.passed.map_or(end, |passed| end.min(i64::from(passed)));
        Some(end + i64::from(after))
    }
}

/// The slide as it was read last while the show runs on it: how long its steps play, those still to
/// start included, and what its nodes wait for.
///
/// It is read again for what comes on the slide once what starts by itself next hangs on it, and not for
/// each step that follows another by itself: such a step plays as it was read to while it waited, since only what comes from its start on changes
/// it, and nothing comes while time passes. What came at the very time it starts is the exception; the
/// steps to start are then read once as if all of them started at that time. Where the steps are timed
/// by one another (`Lengths::linked`), each start is a reading. [`MAX_AHEAD`] bounds the readings of one
/// passing of time, those that events of its media coming at one time take, and those that place a
/// slide's recorded media.
pub(crate) struct Ahead<'s> {
    s: &'s SlideSummary,
    timeline: Option<AtCourse<'s>>,
    lengths: Cow<'s, Lengths>,
    /// What it was read with.
    of: Course,
    /// The time the steps still to start were read as starting at.
    starting: Option<i64>,
    /// Whether recorded inputs came that it was not read with.
    stale: bool,
    /// What the readings after the first took.
    work: usize,
    /// When the next step of each trigger sequence starts by itself, for those that have one.
    soon: Option<Soon>,
    /// The sequences that have moved on since `soon` was kept.
    moved: Vec<usize>,
}

/// The trigger sequences whose next step starts by itself, the earliest first and of two at one time the
/// one started first.
#[derive(Default)]
struct Soon {
    due: BTreeSet<(i64, usize, usize)>,
    of: BTreeMap<usize, (i64, usize)>,
}

impl Soon {
    fn put(&mut self, course: &Course, lengths: &Lengths, rules: Rules, sequence: usize) {
        if let Some((at, place)) = self.of.remove(&sequence) {
            self.due.remove(&(at, place, sequence));
        }
        let runs = course.triggers.runs(sequence);
        let steps = lengths.triggers.get(sequence);
        let at = steps.and_then(|steps| rules.follows(runs, steps));
        if let Some((at, place)) = at.zip(course.triggers.place(sequence)) {
            self.of.insert(sequence, (at, place));
            self.due.insert((at, place, sequence));
        }
    }
}

impl<'s> Ahead<'s> {
    fn of(s: &'s SlideSummary, course: &Course) -> Self {
        let (timeline, lengths) = s.read(course);
        Self {
            s,
            timeline,
            lengths,
            of: course.clone(),
            starting: None,
            stale: false,
            work: 0,
            soon: None,
            moved: Vec::new(),
        }
    }

    /// The trigger sequence whose next step starts by itself first, and when.
    fn next_trigger(&mut self, course: &Course, rules: Rules) -> Option<(i64, usize)> {
        let mut soon = self.soon.take().unwrap_or_else(|| {
            self.moved = course.triggers.iter().map(|(at, _)| at).collect();
            Soon::default()
        });
        for sequence in self.moved.drain(..) {
            soon.put(course, &self.lengths, rules, sequence);
        }
        let first = soon.due.first().map(|(at, _, sequence)| (*at, *sequence));
        self.soon = Some(soon);
        first
    }

    /// Reads the slide with what has come on it, `course`.
    fn read(&mut self, course: &mut Course) {
        self.read_as(None, course);
        self.stale = false;
    }

    /// Whether a trigger sequence of `course` stands before a step that starts by itself.
    fn chained(&self, course: &Course) -> bool {
        let chained = |at: usize| self.s.chained(Some(at), course.triggers.runs(at));
        match &self.soon {
            Some(soon) => !soon.due.is_empty() || self.moved.iter().any(|at| chained(*at)),
            None => course.triggers.iter().any(|(at, _)| chained(at)),
        }
    }

    /// Reads the slide with `course`, the steps still to start taken to start at `starting`.
    fn read_as(&mut self, starting: Option<i64>, course: &mut Course) {
        if self.timeline.is_none() || (starting == self.starting && self.of.same_as(course)) {
            return;
        }
        if self.work > MAX_AHEAD {
            course.hurried = true;
            return;
        }
        (self.timeline, self.lengths) = match starting {
            Some(at) => self.s.read(&self.s.all_started(course, at)),
            None => self.s.read(course),
        };
        let took = self.timeline.as_ref().map_or(0, |timeline| timeline.took);
        self.work = self.work.saturating_add(took);
        self.of = course.clone();
        self.starting = starting;
        self.soon = None;
    }

    /// The last step of `course`, or of one of its trigger sequences, has just started at `at`.
    fn started(&mut self, course: &mut Course, at: i64) {
        let came = course.events.iter().any(|came| i64::from(came.at) >= at);
        let starting = came.then_some(at);
        if self.lengths.linked {
            self.read(course);
        } else if starting != self.starting {
            self.read_as(starting, course);
        }
    }

    /// Whether the step `course` stands in plays on with what has come on the slide.
    fn plays_on(&mut self, course: &mut Course) -> bool {
        self.read(course);
        let steps = self.timeline.as_ref().map(|timeline| &timeline.steps);
        let step = steps.and_then(|steps| steps.get(course.steps.len().saturating_sub(1)));
        step.is_some_and(|step| step.runs_on)
    }

    /// Whether a node of the slide waits for `what` with `course` on it.
    fn awaits(&mut self, course: &mut Course, what: &Awaited) -> bool {
        if let Some(rest) = self.s.at_rest().filter(|rest| rest.awaits_all) {
            return rest.awaits.contains(what);
        }
        self.read(course);
        let timeline = self.timeline.as_ref();
        timeline.is_some_and(|timeline| timeline.awaits.contains(what))
    }
}

/// Something the show did on the slide shown that its media follows
/// ([`crate::MediaClock::cue`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaCue {
    /// A step of the main sequence started.
    Step(usize),
    /// The show came to a step of the main sequence some time after its start, back from the slide
    /// after it or from a custom show.
    Stands(usize),
    /// Click `click` (from 0) of trigger sequence `sequence` started.
    Trigger { sequence: usize, click: usize },
    /// The show's next click came.
    Next,
    /// The show went back a step.
    Previous,
    /// The steps of the main sequence from this one on were taken back.
    TakenBack(usize),
}

/// What an event on a shape of the slide shown did ([`crate::ShowPlan::fire`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Nothing of the slide waits for it.
    No,
    /// A node of the slide waits for it, and it is the show's own input too: a click still
    /// moves the show on.
    Noted,
    /// A trigger sequence takes it.
    Taken,
}

/// What a slide does next by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Due {
    /// The next step of the main sequence starts.
    Step,
    /// The next step of a trigger sequence starts, by its place in the course.
    Trigger(usize),
    /// Recorded inputs come.
    Records,
    /// The slide's time is up.
    Leave,
}

/// A slide being shown, on its own clock: the time since its first step started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stage {
    slide: usize,
    course: Course,
    /// How many next clicks have come, a person's and recorded ones. A recorded click comes
    /// only when fewer came before it than were recorded before it: a person's click stands in
    /// for the recorded one it came before.
    clicked: usize,
    /// The time up to which the recorded inputs have been replayed.
    replayed: Option<u32>,
    /// How much further into its step the show stands than the time since the step started tells:
    /// one it came back to stands at its end.
    ahead: u32,
    /// What the media has not been told yet, and when it happened.
    cues: Vec<(i64, MediaCue)>,
}

fn clamped(at: i64) -> u32 {
    at.clamp(0, i64::from(u32::MAX)) as u32
}

impl Stage {
    /// The slide `slide` standing `t` ms into step `step`, `shown` ms after its transition ended,
    /// with nothing known of the way there.
    pub(crate) fn standing(
        slide: usize,
        summary: &SlideSummary,
        step: usize,
        t: u32,
        shown: u32,
    ) -> Self {
        let mut stage = Self {
            slide,
            course: Course::standing(step, t, shown),
            clicked: summary.clicks_to(step),
            replayed: (shown > 0).then_some(shown),
            ahead: 0,
            cues: Vec::new(),
        };
        stage.come_to(step, t);
        stage
    }

    /// This stage brought to a position of its slide it did not move to itself: its trigger
    /// sequences and what came stay.
    pub(crate) fn brought_to(mut self, step: usize, t: u32, shown: u32) -> Self {
        if (self.step(), self.time(), self.now()) == (step, t, shown) {
            return self;
        }
        let stood = self.step();
        self.course.bring_to(step, t, shown);
        self.ahead = 0;
        if step < stood {
            self.cue(i64::from(shown), MediaCue::TakenBack(step));
        }
        if step != stood {
            self.come_to(step, t);
        }
        self
    }

    /// Tells the media of step `step`, which the show stands `t` ms into without having started it.
    fn come_to(&mut self, step: usize, t: u32) {
        let cue = match t {
            0 => MediaCue::Step(step),
            _ => MediaCue::Stands(step),
        };
        self.cue(self.started(), cue);
    }

    pub(crate) fn slide(&self) -> usize {
        self.slide
    }

    /// What has come on the slide, brought to a position of it.
    pub(crate) fn course_at(&self, step: usize, t: u32, shown: u32) -> Course {
        let mut course = self.course.clone();
        if (self.step(), self.time(), self.now()) != (step, t, shown) {
            course.bring_to(step, t, shown);
        }
        course
    }

    /// The slide `s` read with what has come on it.
    pub(crate) fn ahead<'s>(&self, s: &'s SlideSummary) -> Ahead<'s> {
        Ahead::of(s, &self.course)
    }

    /// Whether more came at once than the slide is read for.
    pub(crate) fn hurried(&self) -> bool {
        self.course.hurried
    }

    /// The step the main sequence stands in.
    pub(crate) fn step(&self) -> usize {
        self.course.steps.len().saturating_sub(1)
    }

    /// The time on the slide's clock.
    pub(crate) fn now(&self) -> u32 {
        self.course.now
    }

    /// When the step the main sequence stands in started.
    pub(crate) fn started(&self) -> i64 {
        let run = self.course.steps.last().and_then(|run| run.start);
        run.unwrap_or(0)
    }

    /// The time into that step.
    fn time(&self) -> u32 {
        self.since_start().saturating_add(self.ahead)
    }

    /// The time since that step started.
    fn since_start(&self) -> u32 {
        clamped(i64::from(self.now()) - self.started())
    }

    /// Where the show stands.
    pub(crate) fn position(&self) -> Position {
        Position::Step {
            slide: self.slide,
            step: self.step(),
            t: self.time(),
            shown: self.now(),
        }
    }

    /// What the media has not been told yet, each with how long ago it happened.
    pub(crate) fn take_cues(&mut self) -> Vec<(MediaCue, u32)> {
        let now = i64::from(self.now());
        std::mem::take(&mut self.cues)
            .into_iter()
            .map(|(at, cue)| (cue, clamped(now - at)))
            .collect()
    }

    fn cue(&mut self, at: i64, cue: MediaCue) {
        if self.cues.len() >= MOST_EVENTS {
            self.cues.remove(0);
        }
        self.cues.push((at, cue));
    }

    /// Keeps `what` when a node of the slide waits for it; whether one does.
    fn note(&mut self, ahead: &mut Ahead<'_>, what: Awaited) -> bool {
        if !ahead.awaits(&mut self.course, &what) {
            return false;
        }
        let came = Came {
            at: self.course.now,
            what,
        };
        if self.course.events.len() < MOST_EVENTS && !self.course.events.contains(&came) {
            self.course.events.push(came);
        }
        true
    }

    fn start_step(&mut self, at: i64) {
        self.ahead = 0;
        self.course.steps.push(Run::from(at));
        self.cue(at, MediaCue::Step(self.step()));
    }

    /// The show's next click, a person's or a recorded one, moves the main sequence on from the
    /// step it stands in, which one that finds no step left has passed as well. A last step that had
    /// no end when a click passed it is passed again by the next: PowerPoint 16.114 took it to its end
    /// with the click after what kept it open was over (`testing/powerpoint-probes/time-dials`,
    /// `seq-later`).
    pub(crate) fn click(&mut self, s: &SlideSummary) {
        self.next(&mut self.ahead(s));
    }

    fn next(&mut self, ahead: &mut Ahead<'_>) {
        let now = self.now();
        self.clicked += 1;
        self.cue(i64::from(now), MediaCue::Next);
        self.note(ahead, Awaited::Next);
        let left = self.step() + 1 < ahead.s.steps();
        let passed = self
            .course
            .steps
            .last()
            .is_some_and(|run| run.passed.is_some());
        let again = !left && passed && ahead.plays_on(&mut self.course);
        if let Some(run) = self.course.steps.last_mut() {
            run.passed = run.passed.filter(|_| !again).or(Some(now));
        }
        if left {
            self.start_step(i64::from(now));
        }
    }

    /// The show goes back a step: the step the main sequence stands in is taken back, a timed one
    /// like any other, and the one before it stands at its end, or plays on where it has none. In
    /// its first step the sequence plays from its start again. A sequence that skips its timed
    /// steps plays the last one a click started again (PowerPoint 16.114,
    /// `testing/powerpoint-probes/time-dials`).
    pub(crate) fn back(&mut self, s: &SlideSummary) {
        self.previous(&mut self.ahead(s));
    }

    fn previous(&mut self, ahead: &mut Ahead<'_>) {
        let s = ahead.s;
        let now = i64::from(self.now());
        self.cue(now, MediaCue::Previous);
        self.note(ahead, Awaited::Previous);
        let step = self.step();
        let again = s.last_clicked(step).filter(|_| s.skips_timed);
        let first = again.unwrap_or(step);
        self.clicked = self
            .clicked
            .min(s.clicks_to(again.unwrap_or(step.saturating_sub(1))));
        self.course.steps.truncate(first);
        self.cue(now, MediaCue::TakenBack(first));
        if again.is_some() || first == 0 {
            self.start_step(now);
            return;
        }
        // Nothing tells when a step the show did not come through started: it stands at its end.
        let before = first - 1;
        self.ahead = 0;
        if self.course.steps[before].start.is_none() {
            ahead.read(&mut self.course);
            let rest = ahead.lengths.steps.get(before).and_then(|step| step.rest);
            self.course.steps[before] = Run {
                start: Some(now - i64::from(rest.unwrap_or(0))),
                passed: Some(self.now()),
            };
        }
        self.ahead = s.settles(before).saturating_sub(self.since_start());
    }

    /// An input on a shape of the slide, or an event of its media.
    pub(crate) fn fire(&mut self, s: &SlideSummary, rules: Rules, fired: &Fired) -> Heard {
        self.hear(&mut self.ahead(s), rules, fired)
    }

    /// The events `fired` one after another ([`Stage::fire`]), the slide read for them together
    /// within [`MAX_AHEAD`]. Whether the slide heard any of them.
    pub(crate) fn fire_each(&mut self, s: &SlideSummary, rules: Rules, fired: &[Fired]) -> bool {
        let mut ahead = self.ahead(s);
        let mut heard = false;
        for event in fired {
            heard |= self.hear(&mut ahead, rules, event) != Heard::No;
        }
        heard
    }

    fn hear(&mut self, ahead: &mut Ahead<'_>, rules: Rules, fired: &Fired) -> Heard {
        let s = ahead.s;
        // The sequence hears it as the slide stood when it came.
        let sequence = s.heard_by.get(fired).copied();
        let end = sequence.and_then(|sequence| self.trigger_plays(ahead, rules, sequence));
        let noted = self.note(ahead, Awaited::On(fired.clone()));
        match sequence {
            Some(sequence) => {
                self.press(ahead, sequence, end.unwrap_or(false));
                Heard::Taken
            }
            None if noted => Heard::Noted,
            None => Heard::No,
        }
    }

    /// Whether the step trigger sequence `sequence` stands in still plays; `None` for a sequence
    /// that has not started.
    fn trigger_plays(
        &mut self,
        ahead: &mut Ahead<'_>,
        rules: Rules,
        sequence: usize,
    ) -> Option<bool> {
        if self.course.clicks(sequence).is_empty() {
            return None;
        }
        let at_rest = ahead.s.lengths_at_rest();
        let run = *self.course.clicks(sequence).last()?;
        // Nothing has come since the step started that could have changed how long it plays.
        let changes = |came: &Came| {
            let rest = ahead.s.at_rest();
            rest.is_some_and(|rest| rest.awaits_in_steps.contains(&came.what))
        };
        let rests = !at_rest.linked
            && !ahead.lengths.linked
            && run.passed.is_none()
            && run.start.is_some_and(|start| {
                let mut events = self.course.events.iter();
                events.all(|came| i64::from(came.at) < start || !changes(came))
            });
        let lengths = if rests {
            at_rest
        } else {
            ahead.read(&mut self.course);
            &ahead.lengths
        };
        let runs = self.course.clicks(sequence);
        let clicks = lengths.triggers.get(sequence)?;
        Some(match rules.end(clicks.get(runs.len() - 1)) {
            None => true,
            Some(end) => {
                run.passed.is_none()
                    && run
                        .since(self.now())
                        .is_some_and(|since| since < f64::from(end))
            }
        })
    }

    /// The event trigger sequence `sequence` waits for came, `plays` telling whether its step
    /// still played: it starts, starts its next step or ends the last, as its `restart` says
    /// (PowerPoint 16.114, `testing/powerpoint-probes/time-dials`).
    fn press(&mut self, ahead: &mut Ahead<'_>, sequence: usize, plays: bool) {
        let s = ahead.s;
        let (Some((_, clicks)), Some(restart)) =
            (s.triggers.get(sequence), s.restarts.get(sequence))
        else {
            return;
        };
        if *clicks == 0 {
            return;
        }
        let now = self.now();
        let runs = self.course.triggers.runs_mut(sequence);
        let mut runs = runs.map(std::mem::take).unwrap_or_default();
        let starts = if runs.is_empty() || *restart == Restart::Always {
            runs.clear();
            true
        } else if runs.len() < *clicks || plays {
            if let Some(run) = runs.last_mut() {
                run.passed.get_or_insert(now);
            }
            runs.len() < *clicks
        } else if *restart == Restart::WhenNotActive {
            runs.clear();
            true
        } else {
            false
        };
        if starts {
            runs.push(Run::from(i64::from(now)));
            let click = runs.len() - 1;
            self.cue(i64::from(now), MediaCue::Trigger { sequence, click });
            // The sequence started last goes last: its values win over the earlier ones'.
            self.course.triggers.start(sequence, runs);
        } else if let Some(stands) = self.course.triggers.runs_mut(sequence) {
            *stands = runs;
        }
        ahead.moved.push(sequence);
    }

    /// Time passes on the slide: what starts by itself starts at its time. `true` when the
    /// slide's time is up, which the show leaves it at.
    pub(crate) fn elapse(&mut self, s: &SlideSummary, rules: Rules, dt: u32) -> bool {
        self.pass(&mut self.ahead(s), rules, dt)
    }

    /// [`Stage::elapse`] from `ahead`, which has followed the show to where it stands.
    pub(crate) fn pass(&mut self, ahead: &mut Ahead<'_>, rules: Rules, dt: u32) -> bool {
        let until = self.now().saturating_add(dt);
        loop {
            if ahead.stale && self.hangs(ahead, rules) {
                ahead.read(&mut self.course);
            }
            let Some((at, due)) = self
                .due(ahead, rules)
                .filter(|(at, _)| *at <= i64::from(until))
            else {
                break;
            };
            let recorded = clamped(at);
            // What was due before the show came back to where it stands starts now.
            let at = at.max(i64::from(self.now()));
            self.course.now = clamped(at);
            match due {
                Due::Leave => return true,
                Due::Step => {
                    self.pass_step(at);
                    self.start_step(at);
                    ahead.started(&mut self.course, at);
                }
                Due::Trigger(sequence) => {
                    self.follow_trigger(ahead, sequence, at);
                    ahead.started(&mut self.course, at);
                }
                Due::Records => {
                    self.replay(ahead, rules, recorded);
                    ahead.stale = true;
                }
            }
        }
        self.course.now = until;
        false
    }

    /// Whether what the slide does by itself next hangs on how long its steps play with what has come.
    fn hangs(&self, ahead: &Ahead<'_>, rules: Rules) -> bool {
        let s = ahead.s;
        // The slide is left at its time at the earliest, after what was recorded up to then.
        let leaves = s.advance_after.filter(|_| rules.timings).is_some_and(|at| {
            self.step() + 1 >= s.steps() && self.recorded_next(s).is_none_or(|came| came.at > at)
        });
        leaves || s.chained(None, &self.course.steps) || ahead.chained(&self.course)
    }

    /// The first recorded input that has not come yet.
    fn recorded_next<'s>(&self, s: &'s SlideSummary) -> Option<&'s Came> {
        let replayed = self
            .replayed
            .map_or(0, |to| s.records.partition_point(|came| came.at <= to));
        s.records.get(replayed)
    }

    /// When the slide does something by itself next, on its clock.
    pub(crate) fn wakes(&self, s: &SlideSummary, rules: Rules) -> Option<i64> {
        self.due(&mut self.ahead(s), rules).map(|(at, _)| at)
    }

    /// What the slide does by itself next and when.
    fn due(&self, ahead: &mut Ahead<'_>, rules: Rules) -> Option<(i64, Due)> {
        let s = ahead.s;
        let trigger = ahead.next_trigger(&self.course, rules);
        let lengths = &ahead.lengths;
        let mut next: Option<(i64, Due)> = None;
        let mut earliest = |at: i64, due: Due| {
            if next.is_none_or(|(before, _)| at < before) {
                next = Some((at, due));
            }
        };
        if let Some(at) = rules.follows(&self.course.steps, &lengths.steps) {
            earliest(at, Due::Step);
        }
        if let Some((at, sequence)) = trigger {
            earliest(at, Due::Trigger(sequence));
        }
        if !rules.timings {
            return next;
        }
        if let Some(came) = self.recorded_next(s) {
            earliest(i64::from(came.at), Due::Records);
        }
        if let Some(advance) = s.advance_after
            && self.step() + 1 >= s.steps()
        {
            let step = match self.course.steps.last().and_then(|run| run.passed) {
                Some(passed) => i64::from(passed),
                None => self.started() + i64::from(rules.rest(lengths.steps.get(self.step()))),
            };
            let beside = i64::from(rules.rest(Some(&lengths.beside)));
            earliest(i64::from(advance).max(step).max(beside), Due::Leave);
        }
        next
    }

    fn pass_step(&mut self, at: i64) {
        if let Some(run) = self.course.steps.last_mut() {
            run.passed.get_or_insert(clamped(at));
        }
    }

    /// The next step of the trigger sequence `sequence` starts by itself at `at`.
    fn follow_trigger(&mut self, ahead: &mut Ahead<'_>, sequence: usize, at: i64) {
        let Some(runs) = self.course.triggers.runs_mut(sequence) else {
            return;
        };
        if let Some(run) = runs.last_mut() {
            run.passed.get_or_insert(clamped(at));
        }
        runs.push(Run::from(at));
        let click = runs.len() - 1;
        ahead.moved.push(sequence);
        self.cue(at, MediaCue::Trigger { sequence, click });
    }

    /// The inputs recorded at `at` come, each as it would from a person.
    fn replay(&mut self, ahead: &mut Ahead<'_>, rules: Rules, at: u32) {
        let s = ahead.s;
        self.replayed = Some(at);
        let first = s.records.partition_point(|came| came.at < at);
        let mut clicks = s.recorded.partition_point(|click| *click < at);
        for came in s.records[first..].iter().take_while(|came| came.at == at) {
            match &came.what {
                Awaited::Next => {
                    if self.clicked <= clicks {
                        self.next(ahead);
                    }
                    clicks += 1;
                }
                Awaited::Previous => self.previous(ahead),
                Awaited::On(fired) => {
                    self.hear(ahead, rules, fired);
                }
            }
        }
    }
}
