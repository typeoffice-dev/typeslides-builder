//! The timing tree's containers read into steps: the sequences, the click steps, the groups and
//! the effects, each node timed from its step's start.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use typecore_model::resolve::Palette;
use typeslides_model::schema::p;

use super::starts::{
    begin_of, fill_of, repeats_of, simple_ms, starts_with_slide, stays_with_parent, trigger_start,
};
use super::{Behaviour, Step, TextRange, Timeline, Trigger, UnitTarget, Unplayed};
use crate::ends::{self, EndBy, NodeTime, NodeTimes};
use crate::graphic::GraphicTarget;
use crate::targets::ShapeText;
use crate::time::{Fill, Reverse, TimeFilter, Timing};

pub(super) fn children(ctn: &p::TLCommonTimeNodeData) -> &[p::TimeNodeListChoiceChoice] {
    ctn.child_tn_lst
        .as_deref()
        .map_or(&[][..], |l| &l.choice[..])
}

/// How a container plays its children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// `p:par`: side by side.
    Parallel,
    /// `p:seq`: one after another.
    Sequence,
    /// `p:excl`: one at a time.
    Exclusive,
    /// The `p:par` a click starts: its children side by side, played forwards only.
    Click,
}

/// A child a container has read: when it plays, what it leaves when it ends, and its behaviours
/// among those read.
struct Turn {
    time: NodeTime,
    fill: Fill,
    behaviours: Range<usize>,
}

/// Ends each child of an exclusive group (`p:excl`) when another starts after it: PowerPoint
/// 16.114 stopped the child playing where it stood, its `fill` keeping or removing what it had
/// changed, and did not take it up again once the later one had ended
/// (`testing/powerpoint-probes/time-dials`). Of two starting together the later one plays.
fn take_turns(turns: &mut [Turn], out: &mut [Behaviour]) {
    let begins: Vec<f64> = turns.iter().map(|turn| turn.time.begin).collect();
    for (i, turn) in turns.iter_mut().enumerate() {
        let begin = turn.time.begin;
        let stop = begins
            .iter()
            .enumerate()
            .filter(|&(j, &other)| other > begin || (other == begin && j > i))
            .map(|(_, &other)| other)
            .reduce(f64::min);
        let Some(stop) = stop.filter(|s| turn.time.end.is_none_or(|e| *s < e)) else {
            continue;
        };
        turn.time.end = Some(stop);
        let stopped = Arc::new(Timing {
            cut: Some(stop),
            fill: turn.fill,
            ..Timing::open(0.0)
        });
        for b in &mut out[turn.behaviours.clone()] {
            b.time.put_in(&stopped);
        }
    }
}

/// What an effect node tells the behaviours under it.
#[derive(Clone, Default)]
pub(super) struct Context {
    /// The effect's class (`presetClass`), from the nearest node stating one.
    pub(super) class: Option<p::TLTimeNodePresetClassType>,
}

pub(super) struct Reader<'t> {
    pub(super) order: usize,
    /// The behaviour copies the slide's iterates have made so far.
    pub(super) copies: usize,
    /// The after effects of the step being read that start on the next click
    /// (`masterRel="nextClick"`), which that click's step plays from its start.
    next_click: Vec<Behaviour>,
    /// Each target's first effect, in sequence order, and whether it is an entrance.
    pub(super) first_effects: BTreeMap<String, bool>,
    pub(super) ranges: BTreeMap<String, TextRange>,
    pub(super) units: BTreeMap<String, UnitTarget>,
    pub(super) graphics: BTreeMap<String, GraphicTarget>,
    pub(super) unplayed: Vec<Unplayed>,
    /// The texts asked so far, by shape.
    pub(super) texts: BTreeMap<String, Option<ShapeText>>,
    pub(super) text: &'t mut dyn FnMut(&str) -> Option<ShapeText>,
    pub(super) palette: Option<&'t Palette>,
}

impl<'t> Reader<'t> {
    /// A reader that has read nothing, asking `text` for the texts of the shapes effects play
    /// word by word or letter by letter and resolving colours in `palette`.
    pub(super) fn new(
        text: &'t mut dyn FnMut(&str) -> Option<ShapeText>,
        palette: Option<&'t Palette>,
    ) -> Self {
        Self {
            order: 0,
            copies: 0,
            next_click: Vec::new(),
            first_effects: BTreeMap::new(),
            ranges: BTreeMap::new(),
            units: BTreeMap::new(),
            graphics: BTreeMap::new(),
            unplayed: Vec::new(),
            texts: BTreeMap::new(),
            text,
            palette,
        }
    }
}

impl Reader<'_> {
    pub(super) fn unplayed(&mut self, target: Option<&str>, what: &'static str) {
        self.unplayed.push(Unplayed {
            target: target.map(str::to_owned),
            what,
        });
    }

    /// A `p:seq` under the root: the main sequence's steps or a trigger sequence's clicks.
    pub(super) fn sequence(&mut self, seq: &p::TLTimeNodeSequence, out: &mut Timeline) {
        let Some(ctn) = seq.c_tn.as_deref() else {
            return;
        };
        match ctn.node_type {
            Some(p::TLTimeNodeType::MainSeq) => {
                let main_id = ctn.id;
                self.next_click.clear();
                for (index, child) in children(ctn).iter().enumerate() {
                    let carried = std::mem::take(&mut self.next_click);
                    let mut step = self.step(child);
                    step.behaviours.splice(0..0, carried);
                    let auto = index == 0 && starts_with_slide(child, main_id);
                    if auto {
                        out.steps[0].behaviours.extend(step.behaviours);
                    } else {
                        out.steps.push(step);
                    }
                }
            }
            Some(p::TLTimeNodeType::InteractiveSeq) => {
                let Some((shape, event)) = trigger_start(ctn) else {
                    self.unplayed(
                        None,
                        "a trigger sequence started by something other than an event on a shape",
                    );
                    return;
                };
                self.next_click.clear();
                let mut clicks = Vec::new();
                for child in children(ctn) {
                    let carried = std::mem::take(&mut self.next_click);
                    let mut click = self.step(child);
                    click.behaviours.splice(0..0, carried);
                    clicks.push(click);
                }
                // An after effect waiting for a click after the sequence's last never plays.
                self.next_click.clear();
                out.triggers.push(Trigger {
                    shape,
                    event,
                    clicks,
                });
            }
            _ => self.unplayed(
                None,
                "a sequence that is neither the main sequence nor a trigger sequence",
            ),
        }
    }

    /// One child of a sequence, read as a step that starts at 0.
    fn step(&mut self, child: &p::TimeNodeListChoiceChoice) -> Step {
        let mut step = Step::default();
        let mut times = NodeTimes::default();
        let context = Context::default();
        match child {
            p::TimeNodeListChoiceChoice::Par(par) => {
                if let Some(ctn) = par.c_tn.as_deref() {
                    // The step's own start is the click; its content is timed from it.
                    self.container(
                        ctn,
                        (0.0, 0.0),
                        Kind::Click,
                        &mut times,
                        &mut step.behaviours,
                        &context,
                    );
                }
            }
            other => {
                self.node(other, 0.0, &mut times, &mut step.behaviours, &context);
            }
        }
        step
    }

    /// A time node of a container that starts at `parent`, and when it starts and ends; `None`
    /// for one that does not start in its step.
    pub(super) fn node(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        parent: f64,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Option<NodeTime> {
        use p::TimeNodeListChoiceChoice as N;
        let kind = match node {
            N::Par(_) => Kind::Parallel,
            N::Seq(_) => Kind::Sequence,
            N::Excl(_) => Kind::Exclusive,
            // An effect's sound starts with its node; a media node aimed at a shape states how
            // its media plays (`sound`), and the commands play it.
            N::Audio(audio) => {
                self.effect_sound(audio, parent, times, out);
                return None;
            }
            N::Video(_) => return None,
            _ => return self.behaviour(node, parent, times, out, context),
        };
        let ctn = ends::time_node(node)?;
        let begin = self.begin(ctn, parent, times, None)?;
        let end = self.container(ctn, (parent, begin), kind, times, out, context);
        Some(NodeTime { begin, end })
    }

    /// When a node of a container that starts at `parent` starts; `None`, reported, for one that
    /// waits for an event. `target` is the shape the node changes.
    pub(super) fn begin(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        parent: f64,
        times: &NodeTimes,
        target: Option<&str>,
    ) -> Option<f64> {
        let begin = begin_of(ctn.st_cond_lst.as_deref(), parent, times);
        if begin.is_none() {
            self.unplayed(target, "a node that waits for an event to start");
        }
        begin
    }

    /// The time `ctn` states for a node that starts at `begin` in a container that starts at
    /// `parent`. `target` is the shape the node changes.
    pub(super) fn timing(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        (parent, begin): (f64, f64),
        times: &NodeTimes,
        target: Option<&str>,
    ) -> Timing {
        let (ended, unread) = ends::end_by(ctn.end_cond_lst.as_deref(), parent, times);
        if let Some(what) = unread {
            self.unplayed(target, what);
        }
        // A node repeating until the next click stops where the click finds it, a time the
        // position does not hold; it rests where its first play ends.
        if ended == EndBy::NextClick && (ctn.repeat_count.is_some() || ctn.repeat_dur.is_some()) {
            self.unplayed(
                target,
                "a node repeating until the next click, held where its first play ends once the \
                 click comes",
            );
        }
        let filter = ctn.tm_filter.as_deref().and_then(|text| {
            let filter = TimeFilter::parse(text);
            if filter.is_none() {
                self.unplayed(target, "a time filter (tmFilter) that does not read");
            }
            filter
        });
        let (repeat, repeat_dur) = repeats_of(ctn);
        Timing {
            begin,
            simple: simple_ms(ctn.dur.as_ref()),
            repeat,
            repeat_dur,
            reverse: (ctn.auto_rev == Some(true)).then_some(Reverse::Back),
            accel: ctn.accel.map_or(0.0, |a| a.0 as f64 / 100_000.0),
            decel: ctn.decel.map_or(0.0, |d| d.0 as f64 / 100_000.0),
            speed: ctn.spd.map_or(1.0, |s| s.0 as f64 / 100_000.0),
            fill: fill_of(ctn),
            cut: ended.at(),
            filter,
        }
    }

    /// A container starting at `begin`, its own container at `parent`: its children are read
    /// into `out`, and its end is returned.
    ///
    /// A container that states no more than its start hands its children its own container's
    /// time. One that repeats, reverses, changes the pace, ends at a time of its own or takes its
    /// children's values with it, or whose end takes a child's, has a clock of its own, which its
    /// children read.
    fn container(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        (parent, begin): (f64, f64),
        kind: Kind,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Option<f64> {
        let mut context = context.clone();
        if let Some(class) = &ctn.preset_class {
            context.class = Some(class.clone());
        }
        let mut timing = self.timing(ctn, (parent, begin), times, None);
        if kind == Kind::Click {
            timing.reverse = timing.reverse.map(|_| Reverse::Blank);
        } else if stays_with_parent(ctn) {
            timing.fill = Fill::WithParent;
        }
        let own_clock = !timing.only_starts()
            || ctn.end_sync.is_some()
            || children(ctn)
                .iter()
                .any(|child| ends::container(child).is_some_and(stays_with_parent));
        let entrances_before = ctn.iterate.as_deref().map(|_| self.first_effects.clone());
        let first = out.len();
        let start = if own_clock {
            times.enter(begin);
            0.0
        } else {
            begin
        };
        let mut at = start;
        let mut played = Vec::new();
        for child in children(ctn) {
            let from = out.len();
            let Some(time) = self.node(child, at, times, out, &context) else {
                continue;
            };
            if kind == Kind::Sequence {
                at = time.end.filter(|e| e.is_finite()).unwrap_or(at).max(at);
            }
            played.push(Turn {
                time,
                fill: ends::time_node(child).map_or(Fill::Hold, fill_of),
                behaviours: from..out.len(),
            });
        }
        if kind == Kind::Exclusive {
            take_turns(&mut played, out);
        }
        let ends: Vec<Option<f64>> = played
            .iter()
            .map(|turn| turn.time.end.filter(|e| e.is_finite()))
            .collect();
        // One play lasts until the last child ends.
        let last = ends
            .iter()
            .try_fold(start, |last, end| end.map(|e| last.max(e)));
        let mut play = last.map(|last| last - start);
        // A container of no length of its own plays as long as its p:endSync says, else as its
        // children last.
        if let Some(sync) = ctn.end_sync.as_deref()
            && timing.simple.is_none()
        {
            let (end, unread) = ends::synced(sync, &ends, times);
            if let Some(what) = unread {
                self.unplayed(None, what);
            }
            play = end.or(play);
        }
        if let (Some(iterate), Some(before)) = (ctn.iterate.as_deref(), &entrances_before) {
            play = self.iterate(iterate, play, &mut timing, out, first, before);
        }
        let end = if own_clock {
            timing.simple = timing.simple.or(play);
            times.leave(&timing);
            let end = timing.end();
            let timing = Arc::new(timing);
            for b in &mut out[first..] {
                b.time.put_in(&timing);
            }
            end
        } else {
            play.map(|play| begin + play)
        };
        times.note(ctn.id, NodeTime { begin, end });
        if let Some(after) = ctn.sub_tn_lst.as_deref() {
            for node in &after.choice {
                self.after_effect(node, begin, times, out, &context);
            }
        }
        end
    }

    /// A node of an effect's `p:subTnLst` (its sound, or an after effect: hide after the effect,
    /// hide or dim on the next click), the effect beginning at `begin`. One timed from the effect
    /// (`masterRel="sameClick"`, PowerPoint's for 「애니메이션 후 숨기기」, starting when the
    /// effect ends) plays in the effect's step; one waiting for the next click
    /// (`masterRel="nextClick"`) plays from the start of the step that click starts. PowerPoint
    /// 16.114 played no after effect of another `masterRel` (`lastClick`) or of none
    /// (`testing/powerpoint-probes/time-dials`).
    fn after_effect(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        begin: f64,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        match (node, ends::master_rel(node)) {
            (_, Some(p::TLTimeNodeMasterRelation::NextClick)) => {
                let mut later = Vec::new();
                self.node(node, 0.0, &mut NodeTimes::default(), &mut later, context);
                self.next_click.extend(later);
            }
            (p::TimeNodeListChoiceChoice::Audio(_), _)
            | (_, Some(p::TLTimeNodeMasterRelation::SameClick)) => {
                self.node(node, begin, times, out, context);
            }
            _ => {}
        }
    }
}

/// The shape a media node draws only while it plays (`showWhenStopped="0"`, ECMA-376 Part 1,
/// 19.5.7).
pub(super) fn hidden_when_stopped(node: &p::TimeNodeListChoiceChoice) -> Option<String> {
    let media = match node {
        p::TimeNodeListChoiceChoice::Audio(a) => a.c_media_node.as_deref()?,
        p::TimeNodeListChoiceChoice::Video(v) => v.c_media_node.as_deref()?,
        _ => return None,
    };
    if media.show_when_stopped != Some(false) {
        return None;
    }
    match media.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}
