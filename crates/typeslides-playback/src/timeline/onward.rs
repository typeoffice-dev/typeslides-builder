//! A sequence inside a group (`p:seq` in an effect; `docs/design/playback.md`, 「시퀀스와 단계」).
//!
//! PowerPoint 16.114 plays it as it plays the main sequence
//! (`testing/powerpoint-probes/time-dials`, 「Waiting inside a step」): its steps one after another,
//! moved on by its own `p:nextCondLst` and back by its own `p:prevCondLst`. The step of the slide it
//! stands in has no end while one of its steps still waits.

use std::collections::BTreeMap;
use std::sync::Arc;

use typeslides_model::schema::p;

use super::again::looked_at;
use super::conditions::{Counted, delay_of};
use super::reader::{Children, Context, Leaving, Names, Reader, stop};
use super::starts::fill_of;
use super::{Action, Behaviour};
use crate::course::Awaited;
use crate::ends::{self, NodeTime, NodeTimes};
use crate::time::{Fill, Skip, Timing};

/// Something that moved the sequence, in the time its steps are read in.
#[derive(Clone, Copy, Debug)]
struct Move {
    came: f64,
    /// When the step it moves on to starts; `None` for a move back.
    starts: Option<f64>,
}

/// A step of the sequence that has started.
struct Played {
    index: usize,
    /// When what it is timed by started, and when it did.
    begins: (f64, f64),
    /// When the sequence moved on from it.
    left: Option<f64>,
    /// What it plays, once it is read.
    read: Option<StepRead>,
}

/// What a step that has started plays.
struct StepRead {
    time: NodeTime,
    fill: Fill,
    behaviours: Vec<Behaviour>,
    /// When a step after it that waits for nothing starts.
    next: f64,
    /// The copies of behaviours its iterates have made, and how many after effects waited for the
    /// next click before it.
    copies: usize,
    later: usize,
}

/// The steps of a sequence and those of them that have played.
struct Steps<'n> {
    nodes: &'n [&'n p::TimeNodeListChoiceChoice],
    leaving: Leaving,
    context: &'n Context,
    played: Vec<Played>,
    /// The step the sequence stands before.
    index: usize,
    /// How many of its steps it has stood before at least once, and how many have been read.
    met: usize,
    known: usize,
}

impl StepRead {
    /// Moves on from the step at `at`: what is left of it is skipped, played on or stopped, as
    /// `leaving` says of a step of any sequence. One that nothing ends plays on.
    fn leave(&mut self, leaving: Leaving, at: f64) {
        match (leaving, self.time.end) {
            (Leaving::PlaysOn, _) | (Leaving::Ends, None) => return,
            (_, Some(end)) if end <= at || end.is_infinite() => return,
            (Leaving::Ends, Some(to)) => {
                let skips = Arc::new(Timing {
                    skip: Some(Skip { at, to }),
                    ..Timing::open(0.0)
                });
                self.behaviours
                    .retain(|b| !matches!(b.action, Action::Command(_)) || b.time.begin() <= at);
                for b in &mut self.behaviours {
                    b.time.put_in(&skips);
                }
            }
            (Leaving::Stops, _) => stop(&mut self.behaviours, at, self.fill),
        }
        self.time.end = Some(at);
        self.next = at;
    }
}

/// Whether the step `node` never starts by itself.
fn only_moved_on(node: &p::TimeNodeListChoiceChoice) -> bool {
    ends::time_node(node)
        .and_then(|ctn| ctn.st_cond_lst.as_deref())
        .is_some_and(|conds| conds.cond.iter().all(|cond| delay_of(cond).is_none()))
}

impl Reader<'_> {
    /// The steps `nodes` of the sequence `seq`, which starts at `start`, read into `out` as they
    /// have played. A step starts by its own conditions once the one before it has ended, or
    /// with what moves the sequence on; a move back takes the step it stands in away.
    ///
    /// A step is read once it is known to stay, or once the start of the one after it depends on
    /// it: one taken back before that is never read.
    pub(super) fn play_through(
        &mut self,
        seq: &p::TLTimeNodeSequence,
        nodes: &[&p::TimeNodeListChoiceChoice],
        start: f64,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Children {
        let (moves, unread) = self.moves_of(seq, start, times);
        let mut moves = moves.into_iter().peekable();
        let mut steps = Steps {
            nodes,
            leaving: Leaving::of(seq),
            context,
            played: Vec::new(),
            index: 0,
            met: 0,
            known: 0,
        };
        // When the sequence came to where it stands: nothing that came before moves it.
        let mut stood = start;
        let mut back = f64::NEG_INFINITY;
        loop {
            while moves.next_if(|moved| moved.came <= stood).is_some() {}
            let node = nodes.get(steps.index).copied();
            let conds = node
                .and_then(ends::time_node)
                .and_then(|ctn| ctn.st_cond_lst.as_deref());
            let seen = steps.index < steps.met;
            steps.met = steps.met.max(steps.index + 1);
            if seen {
                if self.spent() {
                    self.cut = true;
                    break;
                }
                self.spend(looked_at(conds));
            }
            let own = match node {
                Some(node) if !only_moved_on(node) => {
                    if !self.read_steps(&mut steps, times) {
                        break;
                    }
                    let last = steps.played.last().and_then(|step| step.read.as_ref());
                    let parent = last.map_or(start, |step| step.next);
                    let around = self.again;
                    self.again |= seen;
                    let asks = self.asks(conds, parent, times);
                    self.again = around;
                    let own = asks.iter().map(|ask| ask.at).reduce(f64::min);
                    // A step taken back starts again at once where it waits for nothing.
                    own.map(|own| (parent, own.max(back)))
                }
                _ => None,
            };
            let first = steps.played.is_empty();
            let moved =
                moves.next_if(|moved| own.is_none_or(|(_, own)| moved.came < own && !first));
            let begins = match (moved, own) {
                (Some(Move { starts: None, came }), _) => {
                    if steps.played.len() > 1
                        && let Some(step) = steps.played.pop()
                    {
                        steps.index = step.index;
                        if let Some(read) = step.read {
                            self.copies -= read.copies;
                            self.next_click.truncate(read.later);
                        }
                        (stood, back) = (came, came);
                    }
                    continue;
                }
                (
                    Some(Move {
                        starts: Some(at), ..
                    }),
                    _,
                ) => {
                    if node.is_none() {
                        continue;
                    }
                    if let Some(step) = steps.played.last_mut()
                        && step.left.is_none()
                    {
                        step.left = Some(at);
                        if let Some(read) = &mut step.read {
                            read.leave(steps.leaving, at);
                        }
                    }
                    (at, at)
                }
                (None, Some(own)) => own,
                (None, None) => break,
            };
            let Some(node) = node else {
                break;
            };
            let step = Played {
                index: steps.index,
                begins,
                left: None,
                read: None,
            };
            if ends::container(node).is_some() {
                steps.played.push(step);
                stood = begins.1;
            } else {
                // Only its reading tells whether the sequence counts a node that is no container.
                if !self.read_steps(&mut steps, times) {
                    break;
                }
                let mut behaviours = Vec::new();
                let read = self.read_step(&step, &mut steps, times, &mut behaviours);
                match read {
                    Some(Some(read)) => {
                        steps.played.push(Played {
                            read: Some(StepRead { behaviours, ..read }),
                            ..step
                        });
                        stood = begins.1;
                    }
                    // An effect's sound, which the sequence does not wait for.
                    Some(None) => out.append(&mut behaviours),
                    None => break,
                }
            }
            steps.index += 1;
        }
        self.read_steps(&mut steps, times);
        let waiting = &nodes[steps.index.min(nodes.len())..];
        if !waiting.is_empty() {
            if unread {
                self.unplayed(
                    None,
                    "a p:seq inside a group moved on by something other than an event",
                );
            }
            // A step that has not started still hides the shapes it brings in.
            if self.names_read == Names::ToRead {
                self.read_names(waiting, stood, context);
                self.names_read = Names::ToRead;
            }
        }
        let mut read = Children {
            ends: Vec::new(),
            open: !waiting.is_empty(),
        };
        for step in steps.played.into_iter().filter_map(|step| step.read) {
            read.ends.push(step.time.end.filter(|end| end.is_finite()));
            out.extend(step.behaviours);
        }
        read
    }

    /// Reads the steps of `steps` that have played and are not read yet. `false` once the reading has
    /// done all it does again: the sequence then stands before the first one left unread.
    fn read_steps(&mut self, steps: &mut Steps<'_>, times: &mut NodeTimes) -> bool {
        let from = steps.played.iter().position(|step| step.read.is_none());
        for at in from.unwrap_or(steps.played.len())..steps.played.len() {
            let step = Played {
                read: None,
                ..steps.played[at]
            };
            let mut behaviours = Vec::new();
            let Some(read) = self.read_step(&step, steps, times, &mut behaviours) else {
                steps.index = step.index;
                steps.played.truncate(at);
                return false;
            };
            steps.played[at].read = read.map(|mut read| {
                read.behaviours = behaviours;
                if let Some(left) = step.left {
                    read.leave(steps.leaving, left);
                }
                read
            });
        }
        true
    }

    /// What the step `step` plays, its behaviours read into `out`: `None` where it was read before
    /// and the reading has done all it does again, `Some(None)` for one the sequence does not count.
    fn read_step(
        &mut self,
        step: &Played,
        steps: &mut Steps<'_>,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
    ) -> Option<Option<StepRead>> {
        let node = steps.nodes.get(step.index)?;
        let (copies, later) = (self.copies, self.next_click.len());
        let context = steps.context;
        let again = step.index < steps.known;
        let around = self.again;
        if (around || again) && self.spent() {
            self.cut = true;
            return None;
        }
        self.again |= again;
        let time = self.started(node, step.begins, times, out, context);
        self.again = around;
        if again && self.spent() {
            // The step was cut short, and the one read whole is taken back already.
            self.cut = true;
            self.copies = copies;
            self.next_click.truncate(later);
            return None;
        }
        steps.known = steps.known.max(step.index + 1);
        Some(time.map(|time| {
            let end = time.end.filter(|end| end.is_finite());
            let begin = step.begins.0;
            StepRead {
                time,
                fill: ends::time_node(node).map_or(Fill::Hold, fill_of),
                behaviours: Vec::new(),
                next: end.unwrap_or(begin).max(begin),
                copies: self.copies - copies,
                later,
            }
        }))
    }

    /// The events of `list` that move a sequence, each with the least delay it is given, and whether
    /// something else would move it.
    fn movers(&self, list: Option<&p::TLTimeConditionList>) -> (BTreeMap<Awaited, f64>, bool) {
        let mut movers: BTreeMap<Awaited, f64> = BTreeMap::new();
        let mut unread = false;
        for cond in list.map_or(&[][..], |list| &list.cond[..]) {
            match (self.counted(cond), delay_of(cond)) {
                (Counted::Comes(what), Some(delay)) => {
                    let least = movers.entry(what).or_insert(delay);
                    *least = least.min(delay);
                }
                (Counted::Never, _) | (_, None) => {}
                _ => unread = true,
            }
        }
        (movers, unread)
    }

    /// What moved the sequence `seq`, which starts at `start`, in order, and whether it is moved on by
    /// something that is no event. Of two that came at once the one that moves it on is first.
    fn moves_of(
        &mut self,
        seq: &p::TLTimeNodeSequence,
        start: f64,
        times: &NodeTimes,
    ) -> (Vec<Move>, bool) {
        let (mut back, _) = self.movers(seq.prev_cond_lst.as_deref());
        let (on, unread) = self.movers(seq.next_cond_lst.as_deref());
        back.retain(|what, _| !on.contains_key(what));
        let mut moves = Vec::new();
        for (what, delay) in on {
            let came = self.comes(&what, start, times).into_iter();
            moves.extend(came.map(|came| Move {
                came,
                starts: Some(came + delay),
            }));
        }
        for what in back.into_keys() {
            let came = self.comes(&what, start, times).into_iter();
            moves.extend(came.map(|came| Move { came, starts: None }));
        }
        moves.sort_by(|a, b| a.came.total_cmp(&b.came));
        (moves, unread)
    }
}
