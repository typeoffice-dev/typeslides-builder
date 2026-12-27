//! The strands of a slide (its steps, the clicks of its trigger sequences, what plays beside them)
//! kept as they were read, so an input reads again only those it touches
//! (`docs/design/playback.md`, 「슬라이드에서 일어난 일」).
//!
//! A strand is timed from its own start. What else its reading depends on is kept with it
//! ([`Looked`], and the names given before it), and it holds for every position where that is the
//! same.
//!
//! Bound: a strand keeps the [`KEPT`] readings used last, whatever comes on the slide, and of what
//! came for each of them a number that stands for all its times ([`Heard`]).

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use super::again::{MAX_AGAIN, once};
use super::conditions::{StandingStrand, Stood, Stops};
use super::given::Changes;
use super::iterate::MAX_COPIES;
use super::reader::Reader;
use super::{Behaviour, Part, Span, Step, Unplayed};
use crate::course::Awaited;
use crate::ends::{NodeTime, NodeTimes};
use crate::time::Fill;

/// The most readings kept of one strand: those of a slide's timelines kept
/// (`slide_timing::KEPT`) can differ in every one.
pub(super) const KEPT: usize = 4;

/// The names given up to some point of a reading. Two readings with the same number there have
/// given the same names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct GivenState(u64);

/// What the readings of one slide's timing keep for the ones after them.
#[derive(Debug, Default)]
pub(crate) struct Memo {
    /// By the strand's place in reading order, which hangs on the tree alone.
    strands: Vec<Strands>,
    states: u64,
    /// The strands that hold a node, by its part and `p:cTn@id`, in reading order.
    places: BTreeMap<(usize, i64), Vec<usize>>,
    /// What reading the slide once takes, in the units of [`MAX_AGAIN`].
    once: Option<usize>,
    /// The calls that stop the sounds, as the readings before found them, the latest used at the
    /// end: the same calls are the same `Arc`, so that a strand is not compared by all of them.
    stops: Vec<Arc<Stops>>,
    /// The step of a slide nothing starts with.
    nothing: Option<Arc<Step>>,
}

/// What is kept of one strand.
#[derive(Debug, Default)]
struct Strands {
    /// The place its first behaviour takes in the timing tree. It stays that of the first reading,
    /// so nothing that starts again before the strand moves it.
    base: usize,
    /// The names given between the strand before it and this one, and the states around them.
    between: Option<(GivenState, Changes, GivenState)>,
    /// The latest used at the end.
    readings: Vec<Arc<StrandRead>>,
    /// Steps as their sequence leaves them, by the reading each comes from.
    left: Vec<(Arc<Step>, Left, Arc<Step>)>,
}

/// How a step stands in its sequence, which the step's own reading does not tell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Left {
    pub(super) after: Option<f64>,
    pub(super) runs_on: bool,
    /// When moving on from the step stopped it where it stood.
    pub(super) stopped: Option<(f64, Fill)>,
}

/// What a strand's reading took from outside the strand.
#[derive(Debug, Default)]
pub(super) struct Looked {
    /// What its nodes wait for, and the earliest time on the slide's clock it looked for each from.
    heard: BTreeMap<Awaited, f64>,
    /// The nodes it had not come to, by `p:cTn@id`, and where the reading before found them.
    nodes: BTreeMap<i64, Option<Stood<NodeTime>>>,
    /// Where it looked for an effect stopping the sounds, all of those the slide has.
    stops: Option<Arc<Stops>>,
    /// The shapes whose texts it asked for.
    texts: BTreeSet<String>,
}

impl Looked {
    pub(super) fn hear(&mut self, what: &Awaited, from: f64) {
        match self.heard.get_mut(what) {
            Some(least) => *least = least.min(from),
            None => {
                self.heard.insert(what.clone(), from);
            }
        }
    }

    pub(super) fn node(&mut self, id: i64, stood: Option<Stood<NodeTime>>) {
        self.nodes.insert(id, stood);
    }

    pub(super) fn stops(&mut self, stops: &Arc<Stops>) {
        self.stops = Some(Arc::clone(stops));
    }

    pub(super) fn text(&mut self, spid: &str) {
        if !self.texts.contains(spid) {
            self.texts.insert(spid.to_owned());
        }
    }
}

/// What came of something a strand waits for, as far as the strand can hear it. It takes the same
/// room however often that came.
#[derive(Clone, Copy, Debug)]
struct Heard {
    /// Whether it came at all.
    any: bool,
    /// How often it came from the earliest looked from on, and the hash of those times.
    came: usize,
    times: u64,
}

impl Heard {
    /// Whether a reading that heard this reads the same where it hears `now`. A strand that starts
    /// at the same time (`started`) looks at the times from one on, whatever came before that; one
    /// that starts at another looks from another.
    fn reads_as(self, now: Self, started: bool) -> bool {
        match started {
            true => self.came == now.came && self.times == now.times,
            false => !self.any && !now.any,
        }
    }
}

/// One reading of a strand: what it holds on and what it left.
#[derive(Debug)]
struct StrandRead {
    enters: GivenState,
    /// When the strand started on the slide's clock.
    start: Option<f64>,
    looked: Looked,
    heard: Vec<Heard>,

    step: Arc<Step>,
    /// The after effects the next click plays.
    next_click: Vec<Behaviour>,
    changes: Changes,
    leaves: GivenState,
    spans: Vec<(i64, Span)>,
    unplayed: Vec<Unplayed>,
    linked: bool,
    missed: bool,
    times: Arc<BTreeMap<i64, NodeTime>>,
    stops: Arc<[f64]>,
    work: usize,
    copies: usize,
    /// The most copies it held at once.
    most_copies: usize,
}

impl Memo {
    /// What reading `parts`, the slide's, once takes.
    pub(super) fn once(&mut self, parts: &[Part<'_>]) -> usize {
        *self.once.get_or_insert_with(|| once(parts))
    }

    /// `stops`, the one kept where the same were found before.
    pub(super) fn stops(&mut self, stops: Stops) -> Arc<Stops> {
        let known = self.stops.iter().position(|kept| **kept == stops);
        let stops = known.map_or_else(|| Arc::new(stops), |at| self.stops.remove(at));
        keep_last(&mut self.stops, Arc::clone(&stops));
        stops
    }

    /// The step of a slide nothing starts with.
    pub(super) fn nothing(&mut self) -> Arc<Step> {
        let nothing = self.nothing.get_or_insert_with(|| {
            Arc::new(Step {
                end: Some(0.0),
                ..Step::default()
            })
        });
        Arc::clone(nothing)
    }

    fn fresh_state(&mut self) -> GivenState {
        self.states += 1;
        GivenState(self.states)
    }

    /// The strand `nth`, whose first behaviour takes the place after `order` where it is read for the
    /// first time.
    fn strand(&mut self, nth: usize, order: usize) -> &mut Strands {
        while self.strands.len() <= nth {
            self.strands.push(Strands {
                base: order,
                ..Strands::default()
            });
        }
        &mut self.strands[nth]
    }

    /// The state after `changes` were made at `from`, before the strand `nth`.
    fn between(&mut self, nth: usize, from: GivenState, changes: Changes) -> GivenState {
        if changes.is_empty() {
            return from;
        }
        if let Some((before, known, after)) = &self.strands[nth].between
            && *before == from
            && *known == changes
        {
            return *after;
        }
        let after = self.fresh_state();
        self.strands[nth].between = Some((from, changes, after));
        after
    }

    /// The state after the strand `nth` made `changes` at `from`.
    fn after(&mut self, nth: usize, from: GivenState, changes: &Changes) -> GivenState {
        if changes.is_empty() {
            return from;
        }
        let known = self.strands[nth]
            .readings
            .iter()
            .find(|read| read.enters == from && read.changes == *changes)
            .map(|read| read.leaves);
        known.unwrap_or_else(|| self.fresh_state())
    }

    /// The strands that hold the node `id` of `part`, in reading order.
    pub(super) fn places(&self, part: usize, id: i64) -> &[usize] {
        self.places
            .get(&(part, id))
            .map_or(&[][..], |places| places)
    }

    /// Keeps that the strand `nth` holds the nodes `ids` of `part`.
    fn place(&mut self, nth: usize, part: usize, ids: impl Iterator<Item = i64>) {
        for id in ids {
            let places = self.places.entry((part, id)).or_default();
            if let Err(at) = places.binary_search(&nth) {
                places.insert(at, nth);
            }
        }
    }

    /// `step`, read of the strand `nth`, as its sequence leaves it.
    pub(super) fn left(&mut self, nth: usize, step: Arc<Step>, left: Left) -> Arc<Step> {
        if left == Left::default() {
            return step;
        }
        let kept = &mut self.strands[nth].left;
        let known = kept
            .iter()
            .position(|(of, how, _)| Arc::ptr_eq(of, &step) && *how == left);
        let entry = match known {
            Some(at) => kept.remove(at),
            None => {
                let mut stands = Step::clone(&step);
                stands.leave(left);
                (step, left, Arc::new(stands))
            }
        };
        let stands = Arc::clone(&entry.2);
        keep_last(kept, entry);
        stands
    }
}

/// Keeps `entry` as the latest used of `kept`.
fn keep_last<T>(kept: &mut Vec<T>, entry: T) {
    kept.push(entry);
    if kept.len() > KEPT {
        kept.remove(0);
    }
}

impl Reader<'_> {
    /// The next strand of the slide, in reading order.
    pub(super) fn next_strand(&mut self) {
        self.nth = Some(self.nth.map_or(0, |nth| nth + 1));
    }

    /// The strand being read as `read` reads it, which answers whether a node may still start: one
    /// of its readings kept where that holds here.
    pub(super) fn strand_read(
        &mut self,
        read: impl FnOnce(&mut Self, &mut NodeTimes, &mut Vec<Behaviour>) -> bool,
    ) -> Arc<Step> {
        let nth = self.nth.unwrap_or_default();
        self.order = self.memo.strand(nth, self.order).base;
        let given = self.given.take_changes();
        let enters = self.memo.between(nth, self.state, given);
        let known = self.memo.strands[nth]
            .readings
            .iter()
            .rposition(|kept| self.holds_on(kept, enters));
        let kept = match known {
            Some(at) => {
                let kept = self.memo.strands[nth].readings.remove(at);
                self.leave_as(&kept);
                kept
            }
            None => match self.read_anew(enters, read) {
                (kept, true) => kept,
                (cut, false) => return Arc::clone(&cut.step),
            },
        };
        let step = Arc::clone(&kept.step);
        keep_last(&mut self.memo.strands[nth].readings, kept);
        step
    }

    /// Whether `kept` is what reading the strand would come to, the names given being those of
    /// `enters`.
    fn holds_on(&self, kept: &StrandRead, enters: GivenState) -> bool {
        let started = kept.start == self.start;
        kept.enters == enters
            && self.work.saturating_add(kept.work) <= MAX_AGAIN
            && self.copies.saturating_add(kept.most_copies) <= MAX_COPIES
            && kept
                .looked
                .heard
                .iter()
                .zip(&kept.heard)
                .all(|((what, from), heard)| heard.reads_as(self.heard(what, *from), started))
            && kept.looked.nodes.iter().all(|(id, stood)| {
                self.stood(*id) == *stood
                    && (started || stood.is_none_or(|stood| stood.strand == self.strand))
            })
            && kept
                .looked
                .stops
                .as_ref()
                .is_none_or(|stops| started && Arc::ptr_eq(stops, &self.stops))
    }

    fn heard(&self, what: &Awaited, from: f64) -> Heard {
        let came = self.came_until(what);
        let since = &came[came.partition_point(|at| f64::from(*at) < from)..];
        let mut times = DefaultHasher::new();
        since.hash(&mut times);
        Heard {
            any: !came.is_empty(),
            came: since.len(),
            times: times.finish(),
        }
    }

    /// Reads the strand, and whether nothing of it was refused for what the slide may take, so that
    /// the reading may be kept.
    fn read_anew(
        &mut self,
        enters: GivenState,
        read: impl FnOnce(&mut Self, &mut NodeTimes, &mut Vec<Behaviour>) -> bool,
    ) -> (Arc<StrandRead>, bool) {
        let nth = self.nth.unwrap_or_default();
        let (work, copies) = (self.work, self.copies);
        let unplayed = self.unplayed.len();
        let linked = std::mem::take(&mut self.linked);
        let missed = std::mem::take(&mut self.missed);
        let later = self.next_click.len();
        self.most_copies = copies;
        self.refused = false;
        self.looked = Looked::default();
        self.first_at.clear();
        self.open = false;
        self.read.clear();

        let mut step = Step::default();
        let mut times = NodeTimes::default();
        let open = read(self, &mut times, &mut step.behaviours);
        let times = times.into_read();
        let spans = self.settle(&times);
        step.settle(open);

        let changes = self.given.take_changes();
        let leaves = self.memo.after(nth, enters, &changes);
        let looked = std::mem::take(&mut self.looked);
        let heard = looked
            .heard
            .iter()
            .map(|(what, from)| self.heard(what, *from))
            .collect();
        let stops = step.behaviours.iter().filter_map(Behaviour::stops_sounds);
        let read = Arc::new(StrandRead {
            enters,
            start: self.start,
            looked,
            heard,
            stops: stops.collect(),
            step: Arc::new(step),
            next_click: self.next_click[later..].to_vec(),
            changes,
            leaves,
            spans,
            unplayed: self.unplayed[unplayed..].to_vec(),
            linked: self.linked,
            missed: self.missed,
            times: Arc::new(times),
            work: self.work - work,
            copies: self.copies.saturating_sub(copies),
            most_copies: self.most_copies - copies,
        });
        self.linked |= linked;
        self.missed |= missed;
        self.memo.place(nth, self.part, read.times.keys().copied());
        self.leave_strand(&read);
        (read, !self.refused && !self.spent())
    }

    /// Leaves everything as reading the strand again would, whose reading `kept` is.
    fn leave_as(&mut self, kept: &StrandRead) {
        self.given.change(&kept.changes);
        self.next_click.extend(kept.next_click.iter().cloned());
        self.unplayed.extend(kept.unplayed.iter().cloned());
        self.linked |= kept.linked;
        self.missed |= kept.missed;
        self.work += kept.work;
        self.copies += kept.copies;
        for spid in &kept.looked.texts {
            self.text_of(spid);
        }
        self.leave_strand(kept);
    }

    /// What a strand leaves for the ones after it and for the next reading.
    fn leave_strand(&mut self, read: &StrandRead) {
        self.state = read.leaves;
        for what in read.looked.heard.keys() {
            if !self.awaits.contains(what) {
                self.awaits.insert(what.clone());
            }
        }
        if self.at_rest {
            self.spans.extend(read.spans.iter().cloned());
        }
        self.found.note(
            self.nth.unwrap_or_default(),
            StandingStrand {
                part: self.part,
                strand: self.strand,
                start: self.start,
                times: Arc::clone(&read.times),
                stops: Arc::clone(&read.stops),
            },
        );
    }
}
