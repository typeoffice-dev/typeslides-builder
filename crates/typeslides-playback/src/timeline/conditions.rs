//! When the conditions of a time node start and end it (`p:stCondLst`, `p:endCondLst`;
//! `docs/design/playback.md`, 「시간 노드의 시각」): a delay from its container's start, the start or
//! the end of another node wherever that stands, or something that comes while the show runs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typeslides_model::schema::p;

use super::Part;
use super::again::{MAX_AGAIN, looked_at};
use super::reader::{Reader, children};
use crate::clock::CallPlace;
use crate::course::Awaited;
use crate::ends::{self, NodeTime, NodeTimes};
use crate::input::{Fired, TriggerEvent};
use crate::time::NEXT_CLICK;

/// What of the slide's timing starts at one time of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Strand {
    /// What plays beside the sequences, from the slide's start.
    Slide,
    /// A step of the main sequence.
    Step(usize),
    /// A click of a trigger sequence.
    Click(usize, usize),
}

impl Strand {
    /// Where the strand plays on the slide.
    pub(super) fn place(self) -> CallPlace {
        match self {
            Strand::Slide => CallPlace::Slide,
            Strand::Step(step) => CallPlace::Step(step),
            Strand::Click(sequence, click) => CallPlace::Trigger { sequence, click },
        }
    }
}

/// A node's time, or the time of a call that stops the sounds, in the strand it was read in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stood<T> {
    pub(super) strand: Strand,
    /// When the strand started, on the slide's clock.
    start: Option<f64>,
    time: T,
}

/// Where the nodes of one strand stand, as one reading found them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct StandingStrand {
    /// The part whose nodes they are: `p:cTn@id` names a node within it.
    pub(super) part: usize,
    pub(super) strand: Strand,
    /// When the strand started, on the slide's clock.
    pub(super) start: Option<f64>,
    pub(super) times: Arc<BTreeMap<i64, NodeTime>>,
    /// When its effects stop the sounds playing.
    pub(super) stops: Arc<[f64]>,
}

/// Where the nodes of the whole slide stand, as one reading found them: what it times the strands
/// after them by, and the next reading a node that names one read after it.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Standing(Vec<StandingStrand>);

impl Standing {
    /// Keeps what the strand `nth` in reading order came to; of one read twice, what the second
    /// reading found of a node.
    pub(super) fn note(&mut self, nth: usize, mut stands: StandingStrand) {
        let Some(before) = self.0.get_mut(nth) else {
            self.0.push(stands);
            return;
        };
        if before.times.keys().any(|id| !stands.times.contains_key(id)) {
            let mut times = BTreeMap::clone(&before.times);
            times.extend(stands.times.iter());
            stands.times = Arc::new(times);
        }
        *before = stands;
    }

    /// Where the node `id` stands in the strand `nth`.
    fn at(&self, nth: usize, id: i64) -> Option<Stood<NodeTime>> {
        let stands = self.0.get(nth)?;
        Some(Stood {
            strand: stands.strand,
            start: stands.start,
            time: *stands.times.get(&id)?,
        })
    }
}

/// When effects stop the sounds playing, in order: each strand's in its own time, and those of every
/// strand that has started on the slide's clock under `None`.
#[derive(Debug, PartialEq)]
pub(super) struct Stops(BTreeMap<Option<Strand>, Vec<f64>>);

impl Stops {
    pub(super) fn of(standing: &Standing) -> Self {
        let mut stops: BTreeMap<Option<Strand>, Vec<f64>> = BTreeMap::new();
        for stands in standing.0.iter().filter(|stands| !stands.stops.is_empty()) {
            let own = stops.entry(Some(stands.strand)).or_default();
            own.extend(stands.stops.iter());
            if let Some(start) = stands.start {
                let all = stops.entry(None).or_default();
                all.extend(stands.stops.iter().map(|time| start + time));
            }
        }
        for times in stops.values_mut() {
            times.sort_by(f64::total_cmp);
        }
        Self(stops)
    }

    /// Whether a strand other than `strand` has one.
    fn beside(&self, strand: Strand) -> bool {
        self.0.keys().flatten().any(|of| *of != strand)
    }

    /// The first of the list `of` at or after `from`.
    fn after(&self, of: Option<Strand>, from: f64) -> Option<f64> {
        let times = self.0.get(&of)?;
        times.get(times.partition_point(|at| *at < from)).copied()
    }
}

/// What a condition counts its delay from.
pub(super) enum Counted {
    /// The start of the node's container.
    Container,
    /// The start of the node of this id.
    Begin(i64),
    /// The end of it.
    End(i64),
    /// An effect stopping the sounds playing.
    SoundsStopped,
    /// Something that comes while the show runs.
    Comes(Awaited),
    /// Nothing a show brings.
    Never,
}

/// A start a node's conditions ask for, in the time of its container.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ask {
    /// When what it waits for comes.
    pub came: f64,
    /// When it starts the node.
    pub at: f64,
    /// Whether the tree alone gives the time.
    pub timed: bool,
}

/// A condition's delay in ms; `None` for `indefinite` or one that does not read.
pub(super) fn delay_of(cond: &p::TLTimeCondition) -> Option<f64> {
    match &cond.delay {
        Some(p::TLTime::Integer(d)) => Some(*d as f64),
        Some(p::TLTime::TLTimeIndefinite(_) | p::TLTime::Unknown(_)) => None,
        None => Some(0.0),
    }
}

/// Whether the condition waits for what no show brings: `onStopAudio` or `onEnd` on a shape, which
/// PowerPoint 16.114 raised neither for a sound that played out nor for one that was stopped
/// (`testing/powerpoint-probes/time-dials`). What waits for a sound names its media node.
pub(super) fn never_comes(cond: &p::TLTimeCondition) -> bool {
    use p::TLTimeTargetElementChoiceChoice as T;
    matches!(
        cond.evt,
        Some(p::TLTriggerEvent::OnStopAudio | p::TLTriggerEvent::OnEnd)
    ) && matches!(
        &cond.choice,
        Some(p::TLTimeConditionChoiceChoice::TgtEl(target))
            if matches!(target.choice, Some(T::SpTgt(_)))
    )
}

impl<'t> Reader<'t> {
    /// The id the playback knows the shape `spid` of the part being read by; `None` for one the
    /// slide does not draw.
    pub(super) fn named(&self, spid: &str) -> Option<String> {
        match self.names {
            Some(names) => names.get(spid).cloned(),
            None => Some(spid.to_owned()),
        }
    }

    pub(super) fn counted(&self, cond: &p::TLTimeCondition) -> Counted {
        use p::TLTimeConditionChoiceChoice as On;
        use p::TLTriggerEvent as Evt;
        let node = |tn: &p::TLTriggerTimeNodeID, event: TriggerEvent, plain: fn(i64) -> Counted| {
            let Some(id) = tn.val else {
                return Counted::Never;
            };
            match self.media.get(&id) {
                Some(spid) => Counted::Comes(Awaited::On(Fired {
                    spid: spid.clone(),
                    event,
                })),
                None => plain(id),
            }
        };
        match (cond.evt.as_ref(), cond.choice.as_ref()) {
            (None | Some(Evt::OnBegin | Evt::Begin), None) => Counted::Container,
            (Some(Evt::OnBegin | Evt::Begin), Some(On::Tn(tn))) => {
                node(tn, TriggerEvent::MediaBegan, Counted::Begin)
            }
            (Some(Evt::OnEnd | Evt::End), Some(On::Tn(tn))) => {
                node(tn, TriggerEvent::MediaEnded, Counted::End)
            }
            (Some(Evt::OnNext), _) => Counted::Comes(Awaited::Next),
            (Some(Evt::OnPrev), _) => Counted::Comes(Awaited::Previous),
            (Some(evt), Some(On::TgtEl(target))) => {
                if *evt == Evt::OnStopAudio
                    && matches!(
                        target.choice,
                        Some(p::TLTimeTargetElementChoiceChoice::SldTgt(_))
                    )
                {
                    return Counted::SoundsStopped;
                }
                match self.fired_on(evt, target) {
                    Some(fired) => Counted::Comes(Awaited::On(fired)),
                    None => Counted::Never,
                }
            }
            _ => Counted::Never,
        }
    }

    /// The event on a shape or on its media the condition `cond` waits for; `None` for one that
    /// waits for anything else.
    pub(super) fn event_of(&self, cond: &p::TLTimeCondition) -> Option<Fired> {
        match self.counted(cond) {
            Counted::Comes(Awaited::On(fired)) => Some(fired),
            _ => None,
        }
    }

    /// Whether the trigger sequence `ctn` starts by the course of the slide alone: at a time, with
    /// or after another node, or with the click that moves the slide on. PowerPoint 16.114 played
    /// such a sequence from then on beside the main one
    /// (`testing/powerpoint-probes/time-dials`).
    pub(super) fn starts_beside(&self, ctn: &p::TLCommonTimeNodeData) -> bool {
        let conds = ctn.st_cond_lst.as_deref().map_or(&[][..], |l| &l.cond[..]);
        conds.iter().all(|cond| self.event_of(cond).is_none())
            && conds.iter().any(|cond| {
                delay_of(cond).is_some() && !matches!(self.counted(cond), Counted::Never)
            })
    }

    /// What the conditions of the nodes of `parts` name: whether the reading found all of it, and what those
    /// in the steps of a sequence name.
    pub(super) fn named_by_all(&mut self, parts: &[Part<'t>]) -> (bool, BTreeSet<Awaited>) {
        let mut found = true;
        let mut in_steps = BTreeSet::new();
        for (index, part) in parts.iter().enumerate() {
            self.enter(index, part);
            let mut ahead: Vec<(&p::TimeNodeListChoiceChoice, bool)> =
                part.roots().iter().map(|root| (root, false)).collect();
            while let Some((node, in_step)) = ahead.pop() {
                let Some(ctn) = ends::time_node(node) else {
                    continue;
                };
                // What starts a trigger sequence is the sequence's, and no node waits for it.
                let trigger = ctn.node_type == Some(p::TLTimeNodeType::InteractiveSeq)
                    && !self.starts_beside(ctn);
                let starts = ctn.st_cond_lst.as_deref().filter(|_| !trigger);
                let conds = starts
                    .into_iter()
                    .chain(ctn.end_cond_lst.as_deref())
                    .flat_map(|conds| &conds.cond);
                for cond in conds {
                    if let Counted::Comes(what) = self.counted(cond) {
                        found &= self.awaits.contains(&what);
                        if in_step {
                            in_steps.insert(what);
                        }
                    }
                }
                let in_step =
                    in_step || trigger || ctn.node_type == Some(p::TLTimeNodeType::MainSeq);
                let held = ctn.sub_tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
                ahead.extend(children(ctn).iter().chain(held).map(|node| (node, in_step)));
            }
        }
        (found, in_steps)
    }

    /// The event `evt` on the shape or the bookmark `target` names; `None` for one that is not a
    /// shape's or whose shape the slide does not draw.
    fn fired_on(&self, evt: &p::TLTriggerEvent, target: &p::TLTimeTargetElement) -> Option<Fired> {
        use p::TLTimeTargetElementChoiceChoice as T;
        let (spid, event) = match (evt, target.choice.as_ref()?) {
            (p::TLTriggerEvent::OnMediaBookmark, T::BmkTgt(b)) => (
                b.spid?.to_string(),
                TriggerEvent::MediaBookmark(b.bmk_name.clone()?),
            ),
            (evt, T::SpTgt(sp)) => (sp.spid.clone()?, TriggerEvent::on_shape(evt)?),
            _ => return None,
        };
        Some(Fired {
            spid: self.named(&spid)?,
            event,
        })
    }

    /// The times `what` came at or after `from`, in the time of the container being read, as many as
    /// the reading has work left for.
    pub(super) fn comes(&mut self, what: &Awaited, from: f64, times: &NodeTimes) -> Vec<f64> {
        let most = MAX_AGAIN.saturating_sub(self.work).saturating_add(1);
        let mut came = self.came(what, from, times, most.saturating_add(1));
        self.cut |= came.len() > most;
        came.truncate(most);
        self.spend(came.len());
        came
    }

    /// When `what` came, as far as the strand being read can hear it: in order, for nothing comes
    /// earlier on the slide's clock than what came before it.
    pub(super) fn came_until(&self, what: &Awaited) -> &[u32] {
        let came = self.came.get(what).map_or(&[][..], |came| came);
        match self.until {
            Some(until) => &came[..came.partition_point(|at| *at < until)],
            None => came,
        }
    }

    /// The first `most` times `what` came at or after `from`, in the time of the container being
    /// read.
    fn came(&mut self, what: &Awaited, from: f64, times: &NodeTimes, most: usize) -> Vec<f64> {
        if !self.awaits.contains(what) {
            self.awaits.insert(what.clone());
        }
        let Some(start) = self.start.map(|start| start + times.inside()) else {
            self.looked.hear(what, f64::INFINITY);
            return Vec::new();
        };
        // A millisecond before it: what is looked from is counted from another start there.
        self.looked.hear(what, start + from - 1.0);
        let came = self.came_until(what);
        let first = came.partition_point(|at| f64::from(*at) - start < from);
        let since = came[first..].iter().take(most);
        since.map(|at| f64::from(*at) - start).collect()
    }

    /// How much later than the strand being read the strand `strand`, started at `start`, is;
    /// `None` when nothing tells.
    fn later(&self, strand: Strand, start: Option<f64>) -> Option<f64> {
        if strand == self.strand {
            return Some(0.0);
        }
        Some(start? - self.start?)
    }

    /// The time of the node `id` in the time of the container being read; `None` when it has not
    /// started, or stands in a strand of which nothing tells when it did.
    fn stands(&mut self, id: i64, times: &NodeTimes) -> Option<NodeTime> {
        if let Some(time) = times.of(id) {
            return Some(time);
        }
        self.missed = true;
        let stood = self.stood(id);
        self.looked.node(id, stood);
        let Some(stood) = stood else {
            self.linked |= self.holds(id);
            return None;
        };
        self.linked |= stood.strand != self.strand;
        let shift = self.later(stood.strand, stood.start)? - times.inside();
        Some(NodeTime {
            begin: stood.time.begin + shift,
            end: stood.time.end.map(|e| e + shift),
        })
    }

    /// Where the node `id` of the part being read stands: in a strand read before the one being read
    /// as this reading found it, in any other as the reading before this one did.
    pub(super) fn stood(&self, id: i64) -> Option<Stood<NodeTime>> {
        let being_read = self.nth.unwrap_or_default();
        let places = self.memo.places(self.part, id);
        places.iter().rev().find_map(|nth| {
            let standing = if *nth < being_read {
                &self.found
            } else {
                &self.standing
            };
            standing.at(*nth, id)
        })
    }

    /// When the node `id` starts, for a node of a container that starts at `parent`. The root,
    /// the main sequence and a node the part does not hold start it with its container.
    fn begin_of(&mut self, id: i64, parent: f64, times: &NodeTimes) -> Option<f64> {
        if self.lasting.contains(&(self.part, id)) || !self.holds(id) {
            return Some(parent);
        }
        self.stands(id, times).map(|time| time.begin)
    }

    /// Whether the part being read has a time node of this id.
    fn holds(&mut self, id: i64) -> bool {
        let (part, ids) = self
            .ids
            .get_or_insert_with(|| (usize::MAX, BTreeSet::new()));
        if *part != self.part {
            *part = self.part;
            ids.clear();
            let mut ahead: Vec<&p::TimeNodeListChoiceChoice> = self.roots.iter().collect();
            while let Some(node) = ahead.pop() {
                let Some(ctn) = ends::time_node(node) else {
                    continue;
                };
                ids.extend(ctn.id);
                ahead.extend(children(ctn));
                if let Some(after) = ctn.sub_tn_lst.as_deref() {
                    ahead.extend(&after.choice);
                }
            }
        }
        ids.contains(&id)
    }

    /// The starts the conditions `conds` ask for of a node whose container starts at `parent`:
    /// the earliest the tree gives, and one for each time something they wait for came since. A
    /// node of no conditions starts with its container.
    pub(super) fn asks(
        &mut self,
        conds: Option<&p::TLTimeConditionList>,
        parent: f64,
        times: &NodeTimes,
    ) -> Vec<Ask> {
        let timed = |at: f64| Ask {
            came: at,
            at,
            timed: true,
        };
        let Some(conds) = conds else {
            return vec![timed(parent)];
        };
        self.spend_again(1 + looked_at(Some(conds)));
        let mut given: Option<f64> = None;
        let mut asks = Vec::new();
        for cond in &conds.cond {
            let Some(delay) = delay_of(cond) else {
                continue;
            };
            let from = match self.counted(cond) {
                Counted::Container => Some(parent),
                Counted::Begin(id) => self.begin_of(id, parent, times),
                Counted::End(id) => self.stands(id, times).and_then(|node| node.end),
                Counted::SoundsStopped => self.stopped(parent, times),
                Counted::Comes(what) => {
                    // The first is there once for the condition; each one more takes work.
                    let came = self.comes(&what, parent, times);
                    asks.extend(came.into_iter().map(|came| Ask {
                        came,
                        at: came + delay,
                        timed: false,
                    }));
                    None
                }
                Counted::Never => None,
            };
            if let Some(from) = from {
                let at = from + delay;
                given = Some(given.map_or(at, |g| g.min(at)));
            }
        }
        asks.extend(given.map(timed));
        asks
    }

    /// Whether `node` starts on something that comes while the show runs.
    pub(super) fn node_waits(&self, node: &p::TimeNodeListChoiceChoice) -> bool {
        ends::time_node(node)
            .and_then(|ctn| ctn.st_cond_lst.as_deref())
            .is_some_and(|conds| {
                conds.cond.iter().any(|cond| {
                    delay_of(cond).is_some() && matches!(self.counted(cond), Counted::Comes(_))
                })
            })
    }

    /// When the end conditions of `ctn` end the node, which starts at `begin` in a container that
    /// starts at `parent`; [`NEXT_CLICK`] for one that waits for a click which has not come.
    ///
    /// A condition with a delay alone ends the node that long after its container's start, as a
    /// delay alone starts one (PowerPoint 16.114 ended an effect starting 500 ms into its group
    /// with `delay="1300"` at 1300 ms into the group: `testing/vrt/cases/playback-trees`); one
    /// naming a node that long after that node's start or end; one waiting for something that
    /// comes, that long after the first time it comes once the node has started. Of several, the
    /// earliest ends it (`testing/powerpoint-probes/time-dials`).
    pub(super) fn end_by(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        (parent, begin): (f64, f64),
        times: &NodeTimes,
    ) -> Option<f64> {
        let conds = ctn.end_cond_lst.as_deref()?;
        let mut end: Option<f64> = None;
        for cond in &conds.cond {
            let Some(delay) = delay_of(cond) else {
                continue;
            };
            let from = match self.counted(cond) {
                Counted::Container => Some(parent),
                Counted::Begin(id) if ctn.id == Some(id) => Some(begin),
                Counted::Begin(id) => self.stands(id, times).map(|node| node.begin),
                Counted::End(id) => self.stands(id, times).and_then(|node| node.end),
                Counted::SoundsStopped => self.stopped(begin, times),
                Counted::Comes(what) => {
                    let first = self.came(&what, begin, times, 1).into_iter().next();
                    first.or((what == Awaited::Next).then_some(NEXT_CLICK))
                }
                Counted::Never => None,
            };
            if let Some(from) = from {
                let at = from + delay;
                end = Some(end.map_or(at, |e| e.min(at)));
            }
        }
        end
    }

    /// When an effect first stops the sounds playing at or after `from`, both in the time of the
    /// container being read. PowerPoint 16.114 raised the slide's `onStopAudio` for such an
    /// effect alone, not for a sound that had played out.
    fn stopped(&mut self, from: f64, times: &NodeTimes) -> Option<f64> {
        self.missed = true;
        self.looked.stops(&self.stops);
        self.linked |= self.stops.beside(self.strand);
        let inside = times.inside();
        let own = self.stops.after(Some(self.strand), from + inside);
        let other = self.start.and_then(|start| {
            let at = self.stops.after(None, from + inside + start)?;
            Some(at - start)
        });
        let first = own.into_iter().chain(other).reduce(f64::min)?;
        Some(first - inside)
    }
}
