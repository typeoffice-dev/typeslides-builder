//! The time of a node of a timing tree: when it starts, how one play maps to its progress and
//! what it leaves when it ends (ECMA-376 Part 1, 19.5; SMIL's timing model, which the standard
//! follows), inside the containers whose attributes shape the time it sees.
//!
//! Times are milliseconds. A node's own are its parent's; a behaviour's are those of the step or
//! trigger sequence it plays in.

use std::f64::consts::PI;
use std::sync::Arc;

use crate::bounce::Bounce;

/// Whether a node's value outlasts its active time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// The end value holds (`hold`, `freeze`).
    Hold,
    /// The end value holds until the node's container ends, and goes then even where the container
    /// holds its own.
    WithParent,
    /// The value goes when the node ends (`remove`, `transition`).
    Remove,
}

/// How many times a node plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Repeat {
    /// This many plays, fractions allowed.
    Count(f64),
    /// Until something ends it: the next click, or the slide.
    Indefinite,
}

/// The end of a node that lasts until the next click (`p:endCondLst` with `evt="onNext"`): it
/// plays through its step and stops when the step after it starts.
pub const NEXT_CLICK: f64 = f64::INFINITY;

/// The start of a node its containers never let play.
pub const NEVER: f64 = f64::INFINITY;

/// How the second half of a play that reverses (`autoRev`) runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reverse {
    /// Back through the first half.
    Back,
    /// With nothing played. PowerPoint 16.114 took back what the children of a click step had
    /// changed at the turn and played them again only with the next first half
    /// (`testing/powerpoint-probes/time-dials`).
    Blank,
}

/// A node's time in its parent's: its start and the shape of its plays. A container's children
/// see the time within its play, as a behaviour's value follows the progress through it.
#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
    /// The start.
    pub begin: f64,
    /// One play's length (`dur`, or for a container of none what its children last); `None` when
    /// a play does not end.
    pub simple: Option<f64>,
    pub repeat: Repeat,
    /// The most the repeats may last (`repeatDur`), in the node's own time.
    pub repeat_dur: Option<f64>,
    /// Whether each play runs forwards, then as long again in reverse (`autoRev`).
    pub reverse: Option<Reverse>,
    /// The share of a play spent speeding up (`accel`) and slowing down (`decel`).
    pub accel: f64,
    pub decel: f64,
    /// The speed (`spd`): 1 plays at the stated pace, and a speed below 0 plays from the end to
    /// the beginning, where the node then stands.
    pub speed: f64,
    pub fill: Fill,
    /// When something other than its own length ends the node (`p:endCondLst`, a sibling of an
    /// exclusive group), in its parent's time; [`NEXT_CLICK`] for the next click.
    pub cut: Option<f64>,
    /// The node's time filter (`tmFilter`), which bends each play's progress.
    pub filter: Option<TimeFilter>,
    /// The bounce the node's first play ends with, after `simple`.
    pub bounce: Option<Bounce>,
    /// What a container that lasts as long as its children leaves out of their time.
    pub skip: Option<Skip>,
}

/// A part of its children's time a container leaves out: from `at` it goes on at `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skip {
    pub at: f64,
    pub to: f64,
}

impl Skip {
    /// The children's time where the container's own is `own`.
    fn shown(self, own: f64) -> f64 {
        if own < self.at {
            own
        } else {
            own + (self.to - self.at)
        }
    }

    /// The container's own time where the children's first comes to `inner`.
    fn came(self, inner: f64) -> f64 {
        if inner < self.at {
            inner
        } else {
            (inner - (self.to - self.at)).max(self.at)
        }
    }
}

/// The most points a time filter holds: every position of the slide looks its progress up among
/// them, and the end of a container's play goes through them all. The longest filter of the decks
/// measured has 9.
const MAX_FILTER_POINTS: usize = 256;

/// A time filter (`tmFilter`): points `(time, progress)` across one play, both 0 to 1, in
/// order of time; the progress at a time lies on the straight line between the two points
/// around it.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeFilter(Arc<[(f64, f64)]>);

impl TimeFilter {
    /// The filter `text` writes as `time,progress` pairs separated by `;`; `None` when a pair
    /// does not read, a number is outside 0 to 1, the times go back, or fewer than two pairs
    /// or more than [`MAX_FILTER_POINTS`] are given.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut points = Vec::new();
        for pair in text.split(';') {
            let pair = pair.trim();
            if pair.is_empty() {
                continue;
            }
            let (t, p) = pair.split_once(',')?;
            let (t, p) = (t.trim().parse::<f64>().ok()?, p.trim().parse::<f64>().ok()?);
            if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&p) {
                return None;
            }
            if points.last().is_some_and(|&(last, _)| t < last) || points.len() == MAX_FILTER_POINTS
            {
                return None;
            }
            points.push((t, p));
        }
        (points.len() >= 2).then(|| Self(points.into()))
    }

    /// The progress at `u` through a play.
    #[must_use]
    pub fn apply(&self, u: f64) -> f64 {
        let points = &self.0;
        let Some(&(first_t, first_p)) = points.first() else {
            return u;
        };
        if u <= first_t {
            return first_p;
        }
        // The point before `u` and the first one at it or after it.
        let next = points.partition_point(|&(t, _)| t < u);
        let before = next.checked_sub(1).and_then(|before| points.get(before));
        match (before, points.get(next)) {
            (Some(&(t0, p0)), Some(&(t1, p1))) => p0 + (p1 - p0) * (u - t0) / (t1 - t0),
            _ => points.last().map_or(u, |&(_, p)| p),
        }
    }

    /// The lowest and the highest progress of a play between its places `from` and `to`.
    fn extremes(&self, from: f64, to: f64) -> (f64, f64) {
        let (first, last) = (self.apply(from), self.apply(to));
        self.0.iter().filter(|&&(t, _)| t > from && t < to).fold(
            (first.min(last), first.max(last)),
            |(low, high), &(_, p)| (low.min(p), high.max(p)),
        )
    }

    /// The first place of a play whose progress reaches `p`; `None` when none does.
    fn first(&self, p: f64) -> Option<f64> {
        let points = &self.0;
        let &(first_t, first_p) = points.first()?;
        if p <= first_p {
            return Some(first_t);
        }
        points.windows(2).find_map(|pair| {
            let ((t0, p0), (t1, p1)) = (pair[0], pair[1]);
            (p > p0 && p <= p1).then(|| t0 + (t1 - t0) * (p - p0) / (p1 - p0))
        })
    }
}

/// Where a node stands at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Not started.
    Before,
    /// Playing, at this progress through its play: 0 to 1 after `accel`, `decel` and its time
    /// filter, or between -1 and 0 for a node that had started when its container's time filter
    /// took the time back before its start.
    Active(f64),
    /// Ended, holding this progress.
    Held(f64),
    /// Ended, its value gone.
    Gone,
}

impl Phase {
    /// The progress the node gives a value at, if it gives one.
    #[cfg(test)]
    #[must_use]
    pub fn progress(self) -> Option<f64> {
        match self {
            Self::Active(p) | Self::Held(p) => Some(p),
            Self::Before | Self::Gone => None,
        }
    }
}

/// The time a container shows its children.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    at: f64,
    /// The latest time its play has come to so far.
    reached: f64,
    /// While the play runs in reverse, the earliest time it has come back to.
    back: Option<f64>,
    /// Whether the container has ended, its children standing where they are.
    stands: bool,
}

impl Shown {
    /// The time `t`, passing.
    fn passing(t: f64) -> Self {
        Self {
            at: t,
            reached: t,
            back: None,
            stands: false,
        }
    }
}

/// A node in the bounce its play ends with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bouncing {
    bounce: Bounce,
    /// How long ago the play came to its end.
    ms: f64,
    /// The share of the play a second takes where it comes to its end.
    pace: f64,
}

impl Bouncing {
    /// How far past its end what changes there by `slope` a whole play stands.
    #[must_use]
    pub fn past(&self, slope: f64) -> f64 {
        self.bounce.past(slope * self.pace, self.ms)
    }
}

/// Where a node's own clock stands: the time since its start, its repeats counted on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Clock {
    Before,
    Running(f64),
    Stopped(f64),
    /// Played back to its start by a container that reverses, which ends it there: its value goes,
    /// but for a node that plays more than once.
    Returned,
    Gone,
}

impl Timing {
    /// A node starting at `begin` that plays once for `simple` ms and holds.
    #[must_use]
    pub fn once(begin: f64, simple: f64) -> Self {
        Self {
            simple: Some(simple),
            ..Self::open(begin)
        }
    }

    /// A node starting at `begin` that plays on, at the stated pace, until something ends it.
    #[must_use]
    pub fn open(begin: f64) -> Self {
        Self {
            begin,
            simple: None,
            repeat: Repeat::Count(1.0),
            repeat_dur: None,
            reverse: None,
            accel: 0.0,
            decel: 0.0,
            speed: 1.0,
            fill: Fill::Hold,
            cut: None,
            filter: None,
            bounce: None,
            skip: None,
        }
    }

    /// Ends the change of the play at its last `share`, over which it bounces (`p14:bounceEnd`).
    /// Repeats, reversal, speed, acceleration and time filter drive what is left of the play, and
    /// the bounce comes once, over the first of them (PowerPoint 16.114,
    /// `testing/powerpoint-probes/time-dials`).
    pub fn bounce_over(&mut self, share: f64) {
        self.bounce = self.simple.and_then(|ms| Bounce::over(share, ms));
        if let Some(bounce) = &self.bounce {
            self.simple = Some(bounce.from);
        }
    }

    /// When the bounce ends, in the parent's time: the speed does not change it.
    fn bounced(&self) -> Option<f64> {
        self.bounce.map(|bounce| self.begin + bounce.end())
    }

    /// The same time, `by` ms later.
    fn delay(&mut self, by: f64) {
        self.begin += by;
        self.cut = self.cut.map(|c| c + by);
    }

    /// Whether a container of this time does no more to its children than start them `begin`
    /// later.
    #[must_use]
    pub fn only_starts(&self) -> bool {
        *self == Self::open(self.begin)
    }

    /// Whether the node plays once, forwards and at a steady pace.
    fn straight(&self) -> bool {
        self.repeat == Repeat::Count(1.0)
            && self.repeat_dur.is_none()
            && self.reverse.is_none()
            && self.speed >= 0.0
            && self.accel <= 0.0
            && self.decel <= 0.0
            && self.filter.is_none()
    }

    /// The parent's time `own` ms of the node's own take.
    fn paced(&self, own: f64) -> f64 {
        own / self.speed.abs().max(f64::MIN_POSITIVE)
    }

    /// One play's length with its reverse half, in the node's own time.
    fn iteration(&self) -> Option<f64> {
        let halves = if self.reverse.is_some() { 2.0 } else { 1.0 };
        self.simple.map(|d| halves * d)
    }

    /// The active duration in the node's own time; `None` when it has no end of its own.
    fn active(&self) -> Option<f64> {
        let repeated = match (self.iteration(), self.repeat) {
            (Some(iteration), Repeat::Count(n)) => Some(iteration * n.max(0.0)),
            _ => None,
        };
        match (repeated, self.repeat_dur) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// One play in the parent's time, without the way back; `None` when a play does not end.
    #[must_use]
    pub fn pass(&self) -> Option<f64> {
        self.simple.map(|simple| self.paced(simple))
    }

    /// When the node ends; `None` when nothing ends it.
    #[must_use]
    pub fn end(&self) -> Option<f64> {
        let own = self.active().map(|a| self.begin + self.paced(a));
        let own = own.map(|end| self.bounced().map_or(end, |bounced| bounced.max(end)));
        match (own, self.cut) {
            (Some(a), Some(c)) => Some(a.min(c)),
            (a, c) => a.or(c),
        }
    }

    /// When the first play ends, or the node before it.
    #[must_use]
    pub fn first_end(&self) -> f64 {
        let play = self.begin + self.paced(self.simple.unwrap_or(0.0));
        let play = self.bounced().map_or(play, |bounced| bounced.max(play));
        self.end().map_or(play, |e| e.min(play))
    }

    /// The latest time its container has shown the node before something ended it.
    fn come_to(&self, shown: Shown) -> f64 {
        self.cut.map_or(shown.reached, |c| c.min(shown.reached))
    }

    /// The node's own clock at the time `shown`: one that has started goes on below 0 when its
    /// container's time filter takes the time back before its start, and ends there when its
    /// container reverses, not to play again before the container turns once more.
    fn clock(&self, shown: Shown) -> Clock {
        if self.come_to(shown) < self.begin {
            return Clock::Before;
        }
        // Whether nothing is left of the node once it has ended.
        let leaves = match self.fill {
            Fill::Hold => false,
            Fill::WithParent => shown.stands,
            Fill::Remove => true,
        };
        if shown.back.is_some_and(|earliest| earliest <= self.begin) {
            return if leaves { Clock::Gone } else { Clock::Returned };
        }
        let cut = self.cut.filter(|c| shown.at >= *c);
        let at = cut.unwrap_or(shown.at);
        let own = if at.is_finite() {
            (at - self.begin) * self.speed.abs()
        } else {
            // The next click comes at a time the position does not hold: a node it finds playing
            // holds where a whole play leaves it.
            self.active().or(self.simple).unwrap_or(f64::INFINITY)
        };
        let ended = self.active().filter(|a| own >= *a);
        // What a bounce still carries stays until the bounce ends.
        let bounces = cut.is_none() && self.bounced().is_some_and(|end| at < end);
        match ended.or(cut.map(|_| own)) {
            Some(_) if leaves && !bounces => Clock::Gone,
            Some(own) => Clock::Stopped(own),
            None if at.is_infinite() => Clock::Stopped(own),
            None => Clock::Running(own),
        }
    }

    /// The node's phase at `t`.
    #[cfg(test)]
    #[must_use]
    pub fn phase(&self, t: f64) -> Phase {
        self.phase_in(Shown::passing(t))
    }

    /// The node's phase at the time its container shows.
    fn phase_in(&self, shown: Shown) -> Phase {
        match self.clock(shown) {
            Clock::Before => Phase::Before,
            Clock::Running(own) if shown.stands => Phase::Held(self.progress(own, false)),
            Clock::Running(own) => Phase::Active(self.progress(own, false)),
            Clock::Stopped(own) => Phase::Held(self.progress(own, true)),
            Clock::Returned => self.returned().map_or(Phase::Gone, Phase::Held),
            Clock::Gone => Phase::Gone,
        }
    }

    /// The bounce at the time its container shows, for a node that has come to it.
    fn bouncing(&self, shown: Shown) -> Option<Bouncing> {
        let bounce = self.bounce?;
        let at = self.cut.map_or(shown.at, |cut| cut.min(shown.at));
        let ms = at - self.begin - bounce.from;
        (ms > 0.0 && ms < bounce.length).then(|| Bouncing {
            bounce,
            ms,
            pace: 1000.0 / bounce.from / (1.0 - self.accel.clamp(0.0, 1.0) / 2.0),
        })
    }

    /// The progress a node played back to its start keeps: that of the end of a play for one that
    /// plays more than once, and none for one that plays once, which gives way to what lies
    /// beneath it (PowerPoint 16.114, `testing/powerpoint-probes/time-dials`).
    fn returned(&self) -> Option<f64> {
        let play = self.iteration().unwrap_or(0.0);
        let again = self.active().is_none_or(|active| active > play);
        again.then(|| self.progress(play, true))
    }

    /// The time the node shows its children at the time `shown`; the node's phase when it shows
    /// them none, before it starts, once it has gone, and for one played from its end, whose
    /// children never start (PowerPoint 16.114, `testing/powerpoint-probes/time-dials`).
    ///
    /// A node that has ended shows the time its last play ends at, its time filter aside: there
    /// the children of an effect whose filter had taken them back to its start stood at their
    /// ends.
    fn children(&self, shown: Shown) -> Result<Shown, Phase> {
        let (own, ended, stands) = match self.clock(shown) {
            Clock::Before => return Err(Phase::Before),
            Clock::Gone => return Err(Phase::Gone),
            _ if self.speed < 0.0 => return Err(Phase::Before),
            Clock::Running(own) => (own, false, shown.stands),
            Clock::Stopped(own) => (own, true, true),
            Clock::Returned => (0.0, false, true),
        };
        let into = |at: f64| (at - self.begin) * self.speed;
        let latest = if ended {
            own
        } else {
            own.max(into(self.come_to(shown)))
        };
        let earliest = shown.back.map(|back| into(back).clamp(0.0, own.max(0.0)));
        let Some(simple) = self.simple else {
            let skipped = |own: f64| self.skip.map_or(own, |skip| skip.shown(own));
            return Ok(Shown {
                at: skipped(own),
                reached: skipped(latest),
                back: earliest.map(skipped),
                stands,
            });
        };
        let (part, reverse) = self.half(own, ended);
        // What a click step had changed is taken back at the turn; one whose last play ends there
        // stands at the end of that play once the next step has settled it.
        let settled = ended && part <= 0.0 && shown.at.is_infinite();
        if self.reverse == Some(Reverse::Blank) && reverse && !settled {
            return Err(Phase::Gone);
        }
        let at = if ended {
            simple * self.place(own, true)
        } else {
            simple * self.progress(own, false)
        };
        // How far through this half of a play the node has come, 0 to 1, and in time that runs
        // in reverse how far it has come back.
        let opens = own.max(0.0) - part * simple;
        let share = |at: f64| match simple > 0.0 {
            true => ((at - opens) / simple).clamp(0.0, 1.0),
            false => 1.0,
        };
        let place = |u: f64| ease(if reverse { 1.0 - u } else { u }, self.accel, self.decel);
        let ends = (place(earliest.map_or(0.0, share)), place(share(latest)));
        let (low, high) = self.stretch(ends.0.min(ends.1), ends.0.max(ends.1));
        Ok(Shown {
            at,
            reached: match (reverse, ended) {
                (true, _) => simple * self.stretch(0.0, 1.0).1,
                (false, true) => at,
                (false, false) => (simple * high).max(at),
            },
            back: (reverse || earliest.is_some()).then(|| match ended {
                true => at,
                false => (simple * low).min(at),
            }),
            stands,
        })
    }

    /// The lowest and the highest progress of a play between its places `from` and `to`.
    fn stretch(&self, from: f64, to: f64) -> (f64, f64) {
        self.filter
            .as_ref()
            .map_or((from, to), |filter| filter.extremes(from, to))
    }

    /// How far `own` ms into the node's active time is into its half of a play, 0 to 1, and
    /// whether that half is the reverse one; `at_end` for the time the node ends at, where a
    /// whole number of plays ends at the end of the last one.
    fn half(&self, own: f64, at_end: bool) -> (f64, bool) {
        let (Some(simple), Some(iteration)) = (self.simple, self.iteration()) else {
            return (0.0, false);
        };
        if simple <= 0.0 {
            return (1.0, false);
        }
        let mut within = own.max(0.0) % iteration;
        if at_end && within == 0.0 && own > 0.0 {
            within = iteration;
        }
        // The turn itself is the reverse half's.
        if self.reverse.is_some() && within >= simple {
            ((within - simple) / simple, true)
        } else {
            ((within / simple).min(1.0), false)
        }
    }

    /// The place in its play the node stands at `own` ms into its active time, 0 to 1 after its
    /// acceleration and deceleration, its time filter aside.
    fn place(&self, own: f64, at_end: bool) -> f64 {
        let (part, reverse) = self.half(own, at_end);
        let u = if reverse == (self.speed < 0.0) {
            part
        } else {
            1.0 - part
        };
        ease(u, self.accel, self.decel)
    }

    /// The progress `own` ms into the node's active time; `at_end` as for [`Self::half`]. Before its
    /// start it goes on below 0, unless a time filter of its own starts it, and begins again at 0
    /// a whole play back: PowerPoint 16.114 turned a dial from 200 to 300 degrees back to 100, and
    /// from 200 once more (`testing/powerpoint-probes/time-dials`).
    fn progress(&self, own: f64, at_end: bool) -> f64 {
        match self.simple {
            None => 0.0,
            Some(simple) if own < 0.0 && simple > 0.0 && self.filter.is_none() => {
                own % self.iteration().unwrap_or(simple) / simple
            }
            Some(_) => {
                let place = self.place(own, at_end);
                self.filter.as_ref().map_or(place, |f| f.apply(place))
            }
        }
    }

    /// The first time the node's children see the time `inner`; [`NEVER`] when they do not.
    #[must_use]
    pub fn first(&self, inner: f64) -> f64 {
        if self.speed < 0.0 {
            return NEVER;
        }
        let own = match self.simple {
            _ if inner <= 0.0 => 0.0,
            None => self.skip.map_or(inner, |skip| skip.came(inner)),
            Some(simple) if inner > simple => return NEVER,
            Some(simple) => {
                let reached = inner / simple;
                let eased = match &self.filter {
                    Some(filter) => match filter.first(reached) {
                        Some(u) => u,
                        None => return NEVER,
                    },
                    None => reached,
                };
                simple * unease(eased, self.accel, self.decel)
            }
        };
        let at = self.begin + self.paced(own);
        if self.end().is_some_and(|e| at > e) {
            NEVER
        } else {
            at
        }
    }

    /// When a child that ends at `inner` in the node's time changes for the last time.
    #[must_use]
    pub fn last(&self, inner: Option<f64>) -> Option<f64> {
        let ends = inner
            .filter(|inner| self.straight() && self.simple.is_none_or(|s| *inner <= s))
            .map(|inner| self.skip.map_or(inner, |skip| skip.came(inner)))
            .map(|inner| self.begin + self.paced(inner));
        match (ends, self.end()) {
            (Some(ends), None) => Some(ends),
            (Some(ends), Some(end)) if self.fill != Fill::Remove => Some(ends.min(end)),
            (_, end) => end,
        }
    }

    /// Takes what shapes one unit's play out of the time of an effect played unit by unit
    /// (`p:iterate`), whose play of its children lasts `play`: its stated length, its
    /// acceleration and deceleration and its time filter. The rest shapes the whole run.
    /// `None` when a unit plays the children as they are.
    pub fn take_unit(&mut self, play: Option<f64>) -> Option<Self> {
        let stated = self.simple.take();
        let unit = Self {
            simple: stated.or(play),
            accel: std::mem::take(&mut self.accel),
            decel: std::mem::take(&mut self.decel),
            filter: self.filter.take(),
            ..Self::open(0.0)
        };
        (stated.is_some() || !unit.straight()).then_some(unit)
    }
}

/// A node's time inside the containers that shape it. PowerPoint gives every time node a clock
/// of its own, which its repeats, reversal, speed, acceleration and time filter drive, and the
/// node's children read that clock: a container played again starts its children anew, one played
/// back plays them back, one that stops holds them where they stand (PowerPoint 16.114,
/// `testing/powerpoint-probes/time-dials`).
#[derive(Clone, Debug, PartialEq)]
pub struct Nested {
    own: Timing,
    /// The containers, outermost first.
    above: Vec<Arc<Timing>>,
    begin: f64,
    first_end: f64,
    end: Option<f64>,
}

impl Nested {
    /// A node of the time `own`, inside no container that shapes it.
    #[must_use]
    pub fn new(own: Timing) -> Self {
        Self {
            begin: own.begin,
            first_end: own.first_end(),
            end: own.end(),
            above: Vec::new(),
            own,
        }
    }

    /// Puts the node inside `container`: its times so far are the container's own, and become
    /// those of the container's parent.
    pub fn put_in(&mut self, container: &Arc<Timing>) {
        self.begin = container.first(self.begin);
        self.first_end = container.first(self.first_end).min(container.first_end());
        let outermost = self.above.first().map_or(&self.own, |outer| &**outer);
        self.end = match outermost.fill {
            Fill::WithParent => container.end(),
            Fill::Hold | Fill::Remove => container.last(self.end),
        };
        self.above.insert(0, Arc::clone(container));
    }

    /// Starts the node `by` ms later.
    pub fn delay(&mut self, by: f64) {
        match self.above.first_mut() {
            Some(outer) => Arc::make_mut(outer).delay(by),
            None => self.own.delay(by),
        }
        self.begin += by;
        self.first_end += by;
        self.end = self.end.map(|e| e + by);
    }

    /// The node's own time.
    #[must_use]
    pub fn own(&self) -> &Timing {
        &self.own
    }

    /// When the node first starts; [`NEVER`] when its containers end before it.
    #[must_use]
    pub fn begin(&self) -> f64 {
        self.begin
    }

    /// When the node's first play ends.
    #[must_use]
    pub fn first_end(&self) -> f64 {
        self.first_end
    }

    /// When the node changes for the last time: its end, or that of the last play of a
    /// container; [`NEXT_CLICK`] for one the next click ends, `None` when nothing ends it.
    #[must_use]
    pub fn end(&self) -> Option<f64> {
        self.end
    }

    /// Whether where the node stands once the step after its own has started is told by that
    /// step's click: it ends the node or a container above it, or settles a click step that
    /// reverses.
    #[must_use]
    pub fn lasts_until_next_click(&self) -> bool {
        let waits = |t: &Timing| t.cut == Some(NEXT_CLICK) || t.reverse == Some(Reverse::Blank);
        waits(&self.own) || self.above.iter().any(|t| waits(t))
    }

    /// The node's phase at `t`.
    #[must_use]
    pub fn phase(&self, t: f64) -> Phase {
        match self.shown(t) {
            Ok(shown) => self.own.phase_in(shown),
            Err(phase) => phase,
        }
    }

    /// The bounce the node is in at `t`.
    #[must_use]
    pub fn bouncing(&self, t: f64) -> Option<Bouncing> {
        self.own.bouncing(self.shown(t).ok()?)
    }

    /// The time the node's container shows it at `t`, or the phase that leaves it in.
    fn shown(&self, t: f64) -> Result<Shown, Phase> {
        let mut shown = Shown::passing(t);
        for container in &self.above {
            shown = container.children(shown)?;
        }
        Ok(shown)
    }
}

/// `u` through PowerPoint's acceleration and deceleration: the speed rises over the first `a`
/// of the play and falls over the last `b` as a raised cosine (`(1 - cos)/2`), steady between,
/// at the peak that ends the play at 1. `a` is capped at 1 and `b` at `1 - a`.
///
/// PowerPoint 16.114 eases every time node this way, not with SMIL's steady acceleration: in
/// the speeding ramp the progress is `v/2 * (u - a/pi * sin(pi u / a))`, in the middle
/// `v a/2 + v (u - a)`, and the slowing ramp mirrors the first, with `v = 1 / (1 - (a + b)/2)`.
/// Measured on a motion path played by word with `accel` and `decel` of 50 % over 600 ms: PowerPoint's movie frames at
/// 175, 179, 188, 205, 231, 266, 309, 358 and 410 px, this ease within 0.6 px of each.
fn ease(u: f64, a: f64, b: f64) -> f64 {
    let a = a.clamp(0.0, 1.0);
    let b = b.clamp(0.0, 1.0 - a);
    if a <= 0.0 && b <= 0.0 {
        return u;
    }
    let u = u.clamp(0.0, 1.0);
    let v = 1.0 / (1.0 - (a + b) / 2.0);
    let ramp = |x: f64, len: f64| v / 2.0 * (x - len / PI * libm::sin(PI * x / len));
    let p = if u < a {
        ramp(u, a)
    } else if u <= 1.0 - b {
        v * a / 2.0 + v * (u - a)
    } else {
        1.0 - ramp(1.0 - u, b)
    };
    p.clamp(0.0, 1.0)
}

/// The place of a play [`ease`] takes to `p`.
pub(crate) fn unease(p: f64, a: f64, b: f64) -> f64 {
    if a <= 0.0 && b <= 0.0 {
        return p;
    }
    let (mut low, mut high) = (0.0, 1.0);
    // The ease rises throughout, so halving finds the place; 52 halves are a double's precision.
    for _ in 0..52 {
        let middle = (low + high) / 2.0;
        if ease(middle, a, b) < p {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_play_runs_from_its_begin_and_holds_its_end() {
        let t = Timing::once(100.0, 500.0);
        assert_eq!(t.phase(50.0), Phase::Before);
        assert_eq!(t.phase(100.0), Phase::Active(0.0));
        assert_eq!(t.phase(350.0), Phase::Active(0.5));
        assert_eq!(t.phase(600.0), Phase::Held(1.0));
        assert_eq!(t.end(), Some(600.0));
        let removed = Timing {
            fill: Fill::Remove,
            ..t
        };
        assert_eq!(removed.phase(600.0), Phase::Gone);
    }

    #[test]
    fn repeats_reverses_and_speed_shape_the_progress() {
        let t = Timing {
            repeat: Repeat::Count(2.5),
            reverse: Some(Reverse::Back),
            ..Timing::once(0.0, 100.0)
        };
        assert_eq!(t.end(), Some(500.0));
        assert_eq!(t.phase(150.0), Phase::Active(0.5));
        assert_eq!(t.phase(250.0), Phase::Active(0.5));
        // Two and a half plays of a reversing node end at the top of the third.
        assert_eq!(t.phase(500.0), Phase::Held(1.0));
        let fast = Timing {
            speed: 2.0,
            ..Timing::once(0.0, 100.0)
        };
        assert_eq!(fast.end(), Some(50.0));
        assert_eq!(fast.phase(25.0), Phase::Active(0.5));
        let forever = Timing {
            repeat: Repeat::Indefinite,
            ..Timing::once(0.0, 100.0)
        };
        assert_eq!(forever.end(), None);
        assert_eq!(forever.phase(1_050.0), Phase::Active(0.5));
    }

    #[test]
    fn acceleration_is_a_raised_cosine_ease() {
        let t = Timing {
            accel: 0.5,
            decel: 0.5,
            ..Timing::once(0.0, 1000.0)
        };
        let p = |ms| t.phase(ms).progress().expect("plays");
        assert_eq!(p(0.0), 0.0);
        // v = 2: the speeding ramp gives (0.25 - 0.5/pi * sin(pi/2)) at a quarter.
        let quarter = 0.25 - 0.5 / PI;
        assert!((p(250.0) - quarter).abs() < 1e-12, "{}", p(250.0));
        assert!((p(500.0) - 0.5).abs() < 1e-12);
        assert!((p(750.0) - (1.0 - quarter)).abs() < 1e-12);
        assert_eq!(t.phase(1000.0), Phase::Held(1.0));
        // The motion path by word PowerPoint played (accel = decel = 50 % on the effect, each word
        // 175 to 655 px in 600 ms): its word edge in the movie frames every 33 ms from 33 ms
        // (p4-animtext's playback deck), to the pixel.
        let path = Timing {
            accel: 0.5,
            decel: 0.5,
            ..Timing::once(0.0, 600.0)
        };
        let measured = [
            175.0, 179.0, 188.0, 205.0, 231.0, 266.0, 309.0, 358.0, 410.0,
        ];
        for (k, px) in measured.iter().enumerate() {
            let ms = 33.0 * (k as f64 + 1.0);
            let edge = 175.0 + 480.0 * path.phase(ms).progress().expect("plays");
            assert!((edge - px).abs() < 0.6, "{ms} ms: {edge} against {px}");
        }
    }

    #[test]
    fn acceleration_and_deceleration_are_capped() {
        // accel past 100 % is 100 %; decel is cut to what accel leaves.
        let over = Timing {
            accel: 1.5,
            decel: 0.0,
            ..Timing::once(0.0, 1000.0)
        };
        let whole = Timing {
            accel: 1.0,
            ..Timing::once(0.0, 1000.0)
        };
        assert_eq!(over.phase(400.0), whole.phase(400.0));
        let both = Timing {
            accel: 0.7,
            decel: 0.7,
            ..Timing::once(0.0, 1000.0)
        };
        let cut = Timing {
            accel: 0.7,
            decel: 0.3,
            ..Timing::once(0.0, 1000.0)
        };
        for ms in [100.0, 500.0, 900.0] {
            assert_eq!(both.phase(ms), cut.phase(ms));
        }
        assert_eq!(both.phase(1000.0), Phase::Held(1.0));
    }

    /// Asserts that `nested` plays at `ms` as far as `progress`, but for rounding.
    fn plays(nested: &Nested, ms: f64, progress: f64) {
        let Phase::Active(p) = nested.phase(ms) else {
            panic!("{ms} ms: {:?}", nested.phase(ms));
        };
        assert!((p - progress).abs() < 1e-9, "{ms} ms: {p}");
    }

    /// `own` inside `container`.
    fn inside(own: Timing, container: Timing) -> Nested {
        let mut nested = Nested::new(own);
        nested.put_in(&Arc::new(container));
        nested
    }

    #[test]
    fn a_containers_acceleration_reshapes_its_childrens_time() {
        let t = inside(
            Timing::once(0.0, 1000.0),
            Timing {
                accel: 0.5,
                decel: 0.5,
                ..Timing::once(0.0, 1000.0)
            },
        );
        let p = |ms| t.phase(ms).progress().expect("plays");
        assert!((p(250.0) - (0.25 - 0.5 / PI)).abs() < 1e-12);
        assert!((p(500.0) - 0.5).abs() < 1e-12);
        assert_eq!(t.phase(1000.0), Phase::Held(1.0));
        assert_eq!((t.begin(), t.end()), (0.0, Some(1000.0)));
    }

    #[test]
    fn a_container_that_ends_holds_or_takes_its_children() {
        let stops = |fill| Timing {
            cut: Some(300.0),
            fill,
            ..Timing::open(0.0)
        };
        let held = inside(Timing::once(0.0, 1000.0), stops(Fill::Hold));
        assert_eq!(held.end(), Some(300.0));
        assert_eq!(held.phase(200.0), Phase::Active(0.2));
        assert_eq!(held.phase(500.0), Phase::Held(0.3));
        let gone = inside(Timing::once(0.0, 1000.0), stops(Fill::Remove));
        assert_eq!(gone.phase(500.0), Phase::Gone);
        // A child that would start once the container has ended never does.
        let late = inside(Timing::once(400.0, 1000.0), stops(Fill::Hold));
        assert_eq!(late.begin(), NEVER);
        assert_eq!(late.phase(5_000.0), Phase::Before);
    }

    #[test]
    fn a_container_plays_its_children_again_back_and_slower() {
        // A child of 1 s that starts 500 ms into its container's play.
        let child = || Timing::once(500.0, 1000.0);
        let again = inside(
            child(),
            Timing {
                repeat: Repeat::Count(2.5),
                ..Timing::once(100.0, 1500.0)
            },
        );
        assert_eq!((again.begin(), again.end()), (600.0, Some(3850.0)));
        assert_eq!(again.phase(1100.0), Phase::Active(0.5));
        assert_eq!(again.phase(1700.0), Phase::Before);
        assert_eq!(again.phase(3850.0), Phase::Held(0.25));
        let back = inside(
            child(),
            Timing {
                reverse: Some(Reverse::Back),
                ..Timing::once(100.0, 1500.0)
            },
        );
        plays(&back, 2100.0, 0.5);
        // Played back to its start, the child gives way to what lies beneath it.
        plays(&back, 2600.0, 0.0);
        assert_eq!(back.phase(3100.0), Phase::Gone);
        let slow = inside(
            child(),
            Timing {
                speed: 0.5,
                ..Timing::once(100.0, 1500.0)
            },
        );
        assert_eq!((slow.begin(), slow.end()), (1100.0, Some(3100.0)));
        assert_eq!(slow.phase(2100.0), Phase::Active(0.5));
    }

    #[test]
    fn a_speed_below_0_plays_a_node_from_its_end_and_a_containers_children_not_at_all() {
        let back = Timing {
            speed: -2.0,
            ..Timing::once(100.0, 1000.0)
        };
        assert_eq!(back.end(), Some(600.0));
        assert_eq!(back.phase(100.0), Phase::Active(1.0));
        assert_eq!(back.phase(350.0), Phase::Active(0.5));
        assert_eq!(back.phase(600.0), Phase::Held(0.0));
        let inner = inside(Timing::once(0.0, 1000.0), back);
        assert_eq!(inner.begin(), NEVER);
        for ms in [100.0, 350.0, 600.0] {
            assert_eq!(inner.phase(ms), Phase::Before, "{ms}");
        }
    }

    #[test]
    fn a_time_filter_that_goes_back_takes_a_containers_child_back_past_its_start() {
        let filter = TimeFilter::parse("0,0; .5,1; 1,0").expect("reads");
        let t = inside(
            Timing::once(500.0, 1000.0),
            Timing {
                filter: Some(filter),
                ..Timing::once(0.0, 1500.0)
            },
        );
        assert_eq!(t.begin(), 250.0);
        assert_eq!(t.phase(200.0), Phase::Before);
        plays(&t, 500.0, 0.5);
        plays(&t, 1000.0, 0.5);
        plays(&t, 1400.0, -0.3);
        assert_eq!(t.phase(1500.0), Phase::Held(1.0));
    }

    #[test]
    fn a_click_step_that_reverses_shows_nothing_of_its_children_on_the_way_back() {
        let t = inside(
            Timing::once(500.0, 1000.0),
            Timing {
                reverse: Some(Reverse::Blank),
                repeat: Repeat::Count(1.5),
                ..Timing::once(0.0, 1500.0)
            },
        );
        plays(&t, 1000.0, 0.5);
        assert_eq!(t.phase(2000.0), Phase::Gone);
        plays(&t, 4000.0, 0.5);
        assert_eq!(t.phase(4500.0), Phase::Gone);
    }

    #[test]
    fn a_node_the_next_click_stops_holds_a_whole_play() {
        let turns = Timing {
            repeat: Repeat::Indefinite,
            ..Timing::once(0.0, 1000.0)
        };
        let until_click = |own: Timing| Timing {
            cut: Some(NEXT_CLICK),
            ..own
        };
        let own = Nested::new(until_click(turns.clone()));
        assert!(own.lasts_until_next_click());
        assert_eq!(own.phase(2_250.0), Phase::Active(0.25));
        assert_eq!(own.phase(NEXT_CLICK), Phase::Held(1.0));
        // The same with the click ending the container.
        let above = inside(turns, until_click(Timing::open(0.0)));
        assert!(above.lasts_until_next_click());
        assert_eq!(above.phase(2_250.0), Phase::Active(0.25));
        assert_eq!(above.phase(NEXT_CLICK), Phase::Held(1.0));
    }
}
