//! The timing tree's containers read into steps: the sequences, the click steps, the groups and
//! the effects, each node timed from its step's start.

use std::collections::BTreeMap;

use typecore_model::resolve::Palette;
use typeslides_model::schema::p;

use super::starts::{begin_of, fill_of, simple_ms, starts_with_slide, trigger_start};
use super::{Behaviour, Step, TextRange, Timeline, Trigger, UnitTarget, Unplayed, end_of};
use crate::ends::{self, EndBy};
use crate::graphic::GraphicTarget;
use crate::targets::ShapeText;
use crate::time::{Bend, Fill, Loop, TimeFilter, Warp};

pub(super) fn children(ctn: &p::TLCommonTimeNodeData) -> &[p::TimeNodeListChoiceChoice] {
    ctn.child_tn_lst
        .as_deref()
        .map_or(&[][..], |l| &l.choice[..])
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
        let mut ids = BTreeMap::new();
        match child {
            p::TimeNodeListChoiceChoice::Par(par) => {
                if let Some(ctn) = par.c_tn.as_deref() {
                    // The step's own start is the click; its content is timed from it.
                    self.container(
                        ctn,
                        (0.0, 0.0),
                        None,
                        &mut ids,
                        &mut step.behaviours,
                        &Context::default(),
                        false,
                    );
                }
            }
            other => self.node(
                other,
                0.0,
                None,
                &mut ids,
                &mut step.behaviours,
                &Context::default(),
            ),
        }
        step
    }

    /// A time node of a step, its parent starting at `parent`.
    pub(super) fn node(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        use p::TimeNodeListChoiceChoice as N;
        let (ctn, sequential) = match node {
            N::Par(n) => (n.c_tn.as_deref(), false),
            N::Seq(n) => (n.c_tn.as_deref(), true),
            N::Excl(n) => {
                self.unplayed(None, "p:excl, played as p:par");
                (n.c_tn.as_deref(), false)
            }
            N::Anim(b) => return self.anim(b, parent, cut, ids, out, context),
            N::Set(b) => return self.set(b, parent, cut, ids, out, context),
            N::AnimEffect(b) => return self.effect(b, parent, cut, ids, out, context),
            N::AnimMotion(b) => return self.motion(b, parent, cut, ids, out, context),
            N::AnimRot(b) => return self.rotate(b, parent, cut, ids, out, context),
            N::AnimScale(b) => return self.scale(b, parent, cut, ids, out, context),
            N::AnimClr(b) => return self.colour(b, parent, cut, ids, out, context),
            N::Cmd(b) => return self.command(b, parent, cut, ids, out, context),
            // An effect's sound starts with its node; a media node aimed at a shape states how
            // its media plays (`sound`), and the commands play it.
            N::Audio(a) => return self.effect_sound(a, parent, ids, out),
            N::Video(_) => return,
        };
        let Some(ctn) = ctn else {
            return;
        };
        let Some(begin) = begin_of(ctn.st_cond_lst.as_deref(), parent, ids) else {
            return;
        };
        self.container(ctn, (parent, begin), cut, ids, out, context, sequential);
    }

    /// The children of a container starting at `begin`, its parent at `parent`.
    #[allow(clippy::too_many_arguments)]
    fn container(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        (parent, begin): (f64, f64),
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
        sequential: bool,
    ) {
        let mut context = context.clone();
        if let Some(class) = &ctn.preset_class {
            context.class = Some(class.clone());
        }
        let own = simple_ms(ctn.dur.as_ref());
        let fill = fill_of(ctn.fill.as_ref(), own.is_some());
        let (ended, unread) = ends::end_by(ctn.end_cond_lst.as_deref(), parent, ids);
        if let Some(what) = unread {
            self.unplayed(None, what);
        }
        if matches!(ended, EndBy::NextClick)
            && (ctn.repeat_count.is_some() || ctn.repeat_dur.is_some())
        {
            self.unplayed(
                None,
                "a node repeating until the next click, held where its first play ends once the \
                 click comes",
            );
        }
        let own_end = match (own.map(|d| begin + d), ended.at()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let own_cut = own_end.map(|e| (e, fill));
        let child_cut = match (cut, own_cut) {
            (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
            (a, b) => a.or(b),
        };
        let first = out.len();
        let entrances_before = self.first_effects.clone();
        let mut at = begin;
        let mut child_ends = Vec::new();
        for child in children(ctn) {
            let before = out.len();
            self.node(child, at, child_cut, ids, out, &context);
            if out.len() > before {
                child_ends.push(end_of(&out[before..]));
            }
            if sequential {
                at = end_of(&out[before..]).unwrap_or(at).max(at);
            }
        }
        // A container of no length of its own repeating (`repeatCount`, `repeatDur`, which
        // PowerPoint writes on an effect's p:par) plays its children again, each play as long
        // as they last.
        let simple_end = end_of(&out[first..]);
        let mut period = None;
        if own.is_none()
            && (ctn.repeat_count.is_some() || ctn.repeat_dur.is_some())
            && let Some(simple_end) = simple_end
            && simple_end > begin
        {
            let length = simple_end - begin;
            let count = match &ctn.repeat_count {
                Some(p::TLTime::Integer(n)) => Some(*n as f64 / 1000.0 * length),
                Some(_) => None,
                None => Some(length),
            };
            let limit = match &ctn.repeat_dur {
                Some(p::TLTime::Integer(d)) => Some(*d as f64),
                _ => None,
            };
            let lasts = match (count, limit) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let looped = Loop {
                begin,
                period: length,
                until: lasts.map(|l| begin + l),
            };
            for b in &mut out[first..] {
                if b.timing.looped.is_some() {
                    self.unplayed(
                        None,
                        "repeats on two nested containers, played as the outer one",
                    );
                }
                b.timing.looped = Some(looped);
            }
            period = Some(length);
        }
        // A container of no length of its own ends as its p:endSync says, and cuts the
        // children still playing then.
        let synced = match ctn.end_sync.as_deref() {
            // An end condition at the next click leaves the children's own end to p:endSync.
            Some(sync) if own.is_none() && !matches!(ended, EndBy::At(_)) => {
                let (end, unread) = ends::synced(sync, &child_ends, ids);
                if let Some(what) = unread {
                    self.unplayed(None, what);
                }
                if let Some(end) = end {
                    for b in &mut out[first..] {
                        if b.timing.cut.is_none_or(|(c, _)| end < c) {
                            b.timing.cut = Some((end, fill));
                        }
                    }
                }
                end
            }
            _ => None,
        };
        // The length acceleration spreads over: the container's play, not the next click that
        // may stop it.
        let played_end = own
            .map(|d| begin + d)
            .or(synced)
            .or_else(|| end_of(&out[first..]));
        let accel = ctn.accel.map_or(0.0, |a| a.0 as f64 / 100_000.0);
        let decel = ctn.decel.map_or(0.0, |d| d.0 as f64 / 100_000.0);
        if (accel > 0.0 || decel > 0.0)
            && let Some(length) = period.or(played_end.map(|e| e - begin))
        {
            let warp = Warp {
                begin,
                length,
                accel,
                decel,
            };
            let mut nested = false;
            for b in &mut out[first..] {
                nested |= b.timing.warp.is_some();
                b.timing.warp = Some(warp);
            }
            if nested {
                self.unplayed(
                    None,
                    "acceleration on two nested containers, played as the outer one",
                );
            }
        }
        // A time filter on a container (PowerPoint keeps one on an effect's p:par and plays
        // it, `testing/vrt/cases/playback-trees`) bends the time its children see, over one play.
        if let Some(text) = ctn.tm_filter.as_deref() {
            match (
                TimeFilter::parse(text),
                period.or(played_end.map(|e| e - begin)),
            ) {
                (Some(filter), Some(length)) => {
                    let bend = Bend {
                        begin,
                        length,
                        filter,
                    };
                    for b in &mut out[first..] {
                        if b.timing.bend.is_some() {
                            self.unplayed(
                                None,
                                "time filters on two nested containers, played as the outer one",
                            );
                        }
                        b.timing.bend = Some(bend.clone());
                    }
                }
                _ => self.unplayed(None, "a time filter (tmFilter) that does not read"),
            }
        }
        // A container that plays its children unit by unit (`p:iterate`) accelerates each
        // unit's play, and removes their values when the last unit ends: PowerPoint 16.114 moved
        // each word of a motion path by word with the effect's accel and decel over the word's
        // own play, and held a font colour by word with fill="remove" on every word until the
        // last one ended (`testing/vrt/cases/playback-iterated`).
        if let Some(iterate) = ctn.iterate.as_deref() {
            self.iterate(iterate, begin, out, first, &entrances_before);
        }
        let end = match (own_end, synced) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
        .or_else(|| end_of(&out[first..]));
        if ctn.spd.is_some_and(|s| s.0 != 100_000) || ctn.auto_rev == Some(true) {
            self.unplayed(None, "speed or reversal on a container (p:par, p:seq)");
        }
        if fill == Fill::Remove
            && let Some(end) = end
        {
            for b in &mut out[first..] {
                if b.timing.cut.is_none_or(|(c, _)| end < c) {
                    b.timing.cut = Some((end, Fill::Remove));
                }
            }
        }
        if let Some(id) = ctn.id {
            ids.insert(id, (begin, end));
        }
        if let Some(after) = ctn.sub_tn_lst.as_deref() {
            for node in &after.choice {
                self.after_effect(node, begin, cut, ids, out, &context);
            }
        }
    }

    /// A node of an effect's `p:subTnLst` (an after effect: hide after the effect, hide or dim
    /// on the next click), the effect beginning at `begin`. One timed from the effect
    /// (`masterRel="sameClick"`, PowerPoint's for 「애니메이션 후 숨기기」, starting when the
    /// effect ends) plays in the effect's step; one waiting for the next click
    /// (`masterRel="nextClick"`) plays from the start of the step that click starts.
    fn after_effect(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        begin: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        match ends::master_rel(node) {
            Some(p::TLTimeNodeMasterRelation::NextClick) => {
                let mut later = Vec::new();
                self.node(node, 0.0, None, &mut BTreeMap::new(), &mut later, context);
                self.next_click.extend(later);
            }
            Some(p::TLTimeNodeMasterRelation::LastClick) => {
                self.unplayed(
                    None,
                    "an after effect timed from the last click (masterRel=\"lastClick\"), \
                     played with its effect",
                );
                self.node(node, begin, cut, ids, out, context);
            }
            Some(p::TLTimeNodeMasterRelation::Unknown(_)) => {
                self.unplayed(
                    None,
                    "an after effect timed from a click the schema does not list, played with its \
                     effect",
                );
                self.node(node, begin, cut, ids, out, context);
            }
            Some(p::TLTimeNodeMasterRelation::SameClick) | None => {
                self.node(node, begin, cut, ids, out, context);
            }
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
