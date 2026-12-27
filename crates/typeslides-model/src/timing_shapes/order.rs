//! The slide's own order of effects once shapes have left the slide: what a click on one of them,
//! or a bookmark of one, started plays in it, and every step starts as its first effect says.
//!
//! PowerPoint 16.114 puts the steps of a sequence whose shape is deleted after the last step of the
//! slide's own order, each effect with its own start. A step left without the effect a click started
//! has the next effect first: one that starts with or after the previous effect then starts with the
//! slide where no step stands before it.

use std::mem::take;

use super::{Shapes, behaviour, waits_on};
use crate::effects::first_effect;
use crate::plays::{Plays, whole};
use crate::schema::p;
use p::TimeNodeListChoiceChoice as N;

/// Hands the steps of each sequence of `root` that a shape of `gone` starts to the slide's own
/// order. Answers whether there was one.
pub(super) fn handed_over(root: &mut p::TLCommonTimeNodeData, gone: &Shapes<'_>) -> bool {
    let Some(nodes) = root.child_tn_lst.as_deref_mut() else {
        return false;
    };
    let mut freed = Vec::new();
    let mut kept = Vec::new();
    for node in take(&mut nodes.choice) {
        match node {
            N::Seq(sequence) if is_started_by(&sequence, gone) => freed.push(sequence),
            other => kept.push(other),
        }
    }
    let any = !freed.is_empty();
    let mut freed = freed.into_iter();
    if main_order(&mut kept).is_none()
        && let Some(first) = freed.next()
    {
        kept.insert(0, N::Seq(own_order(first)));
    }
    if let Some(main) = main_order(&mut kept) {
        let steps = freed
            .filter_map(|mut sequence| sequence.c_tn.take()?.child_tn_lst)
            .flat_map(|list| list.choice);
        let list = main.child_tn_lst.get_or_insert_default();
        list.choice.extend(steps);
    }
    nodes.choice = kept;
    any
}

fn is_started_by(sequence: &p::TLTimeNodeSequence, gone: &Shapes<'_>) -> bool {
    sequence.c_tn.as_deref().is_some_and(|node| {
        node.node_type == Some(p::TLTimeNodeType::InteractiveSeq) && waits_on(node, gone)
    })
}

/// The time node of the slide's own order among `nodes`.
fn main_order(nodes: &mut [N]) -> Option<&mut p::TLCommonTimeNodeData> {
    nodes.iter_mut().find_map(|node| match node {
        N::Seq(sequence) => sequence
            .c_tn
            .as_deref_mut()
            .filter(|c| c.node_type == Some(p::TLTimeNodeType::MainSeq)),
        _ => None,
    })
}

/// `sequence`, which a shape started, as the slide's own order: a step for each click on the slide.
fn own_order(mut sequence: Box<p::TLTimeNodeSequence>) -> Box<p::TLTimeNodeSequence> {
    if let Some(node) = sequence.c_tn.as_deref_mut() {
        node.node_type = Some(p::TLTimeNodeType::MainSeq);
        node.dur = Some(indefinite());
        node.restart = None;
        node.fill = None;
        node.evt_filter = None;
        node.st_cond_lst = None;
        node.end_sync = None;
    }
    let on_slide = |event| {
        let target = p::TLTimeTargetElement {
            choice: Some(p::TLTimeTargetElementChoiceChoice::SldTgt(Box::default())),
            ..Default::default()
        };
        conditions(vec![p::TLTimeCondition {
            evt: Some(event),
            delay: Some(p::TLTime::Integer(0)),
            choice: Some(p::TLTimeConditionChoiceChoice::TgtEl(Box::new(target))),
            ..Default::default()
        }])
    };
    sequence.prev_cond_lst = on_slide(p::TLTriggerEvent::OnPrev);
    sequence.next_cond_lst = on_slide(p::TLTriggerEvent::OnNext);
    sequence
}

/// Has every step of the slide's own order under `root` start as its first effect says: on a click,
/// or, for one that starts with or after the previous effect, within the step before it or with the
/// slide.
pub(super) fn in_line(root: &mut p::TLCommonTimeNodeData) {
    let nodes = root.child_tn_lst.as_deref_mut();
    let Some(main) = nodes.and_then(|nodes| main_order(&mut nodes.choice)) else {
        return;
    };
    let id = main.id;
    let Some(list) = main.child_tn_lst.as_deref_mut() else {
        return;
    };
    let mut steps: Vec<N> = Vec::new();
    for mut step in take(&mut list.choice) {
        let follows = first_start(&step).filter(|start| *start != p::TLTimeNodeType::ClickEffect);
        match (follows, steps.last_mut()) {
            (Some(start), Some(before)) => {
                if joined(before, &mut step, &start) {
                    continue;
                }
            }
            (Some(_), None) => starts(&mut step, vec![click(), with_order(id)], |cond| {
                cond.evt == Some(p::TLTriggerEvent::OnBegin)
            }),
            (None, _) => starts(&mut step, vec![click()], |cond| {
                matches!(cond.delay, Some(p::TLTime::TLTimeIndefinite(_)))
            }),
        }
        steps.push(step);
    }
    list.choice = steps;
}

fn indefinite() -> p::TLTime {
    p::TLTime::TLTimeIndefinite(p::TLTimeIndefinite::Indefinite)
}

fn conditions(cond: Vec<p::TLTimeCondition>) -> Option<Box<p::TLTimeConditionList>> {
    Some(Box::new(p::TLTimeConditionList {
        cond,
        ..Default::default()
    }))
}

/// What a step waits for that a click starts.
fn click() -> p::TLTimeCondition {
    p::TLTimeCondition {
        delay: Some(indefinite()),
        ..Default::default()
    }
}

/// The start of the slide's own order, the time node `id`.
fn with_order(id: Option<i64>) -> p::TLTimeCondition {
    let node = p::TLTriggerTimeNodeID {
        val: id,
        ..Default::default()
    };
    p::TLTimeCondition {
        evt: Some(p::TLTriggerEvent::OnBegin),
        delay: Some(p::TLTime::Integer(0)),
        choice: id.map(|_| p::TLTimeConditionChoiceChoice::Tn(Box::new(node))),
        ..Default::default()
    }
}

/// How the first effect of `step` starts.
fn first_start(step: &N) -> Option<p::TLTimeNodeType> {
    let N::Par(step) = step else {
        return None;
    };
    first_effect(step.c_tn.as_deref()?)?.node_type.clone()
}

/// Starts `step` as `conds` say, unless one of its own start conditions is `stated`.
fn starts(
    step: &mut N,
    conds: Vec<p::TLTimeCondition>,
    stated: impl Fn(&p::TLTimeCondition) -> bool,
) {
    let N::Par(step) = step else {
        return;
    };
    let Some(node) = step.c_tn.as_deref_mut() else {
        return;
    };
    let own = node.st_cond_lst.as_deref();
    if !own.is_some_and(|own| own.cond.iter().any(stated)) {
        node.st_cond_lst = conditions(conds);
    }
}

/// The start groups of `step`; none where it holds anything else.
fn groups(step: &mut N) -> Option<&mut Vec<N>> {
    let N::Par(step) = step else {
        return None;
    };
    let list = step.c_tn.as_deref_mut()?.child_tn_lst.as_deref_mut()?;
    let is_group = |node: &N| matches!(node, N::Par(group) if group.c_tn.as_deref().is_some_and(|c| c.node_type.is_none()));
    list.choice.iter().all(is_group).then_some(&mut list.choice)
}

fn node_of(group: &N) -> Option<&p::TLCommonTimeNodeData> {
    match group {
        N::Par(group) => group.c_tn.as_deref(),
        _ => None,
    }
}

/// Puts what `step` plays, whose first effect starts as `start` says, at the end of the step
/// `before`: its first group with the last one there, or where that one ends. Answers whether
/// both hold start groups alone, without which nothing is moved.
fn joined(before: &mut N, step: &mut N, start: &p::TLTimeNodeType) -> bool {
    let (Some(there), Some(here)) = (groups(before), groups(step)) else {
        return false;
    };
    let after = *start == p::TLTimeNodeType::AfterEffect;
    let Some(last) = there.last().and_then(node_of) else {
        return false;
    };
    let at = if after { group_end(last) } else { delay(last) };
    let own = here.first().and_then(node_of).map_or(0, delay);
    let mut moved = take(here).into_iter();
    if !after && let Some(first) = moved.next() {
        there.push(first);
        merge_last(there);
    }
    for mut group in moved {
        let starts = node_of(&group).map_or(0, delay) + at - own;
        if let N::Par(group) = &mut group
            && let Some(node) = group.c_tn.as_deref_mut()
        {
            node.st_cond_lst = conditions(vec![p::TLTimeCondition {
                delay: Some(p::TLTime::Integer(starts)),
                ..Default::default()
            }]);
        }
        there.push(group);
    }
    true
}

/// Has the last group of `groups` play in the one before it.
fn merge_last(groups: &mut Vec<N>) {
    let Some(N::Par(mut last)) = groups.pop() else {
        return;
    };
    let effects = last.c_tn.as_deref_mut().and_then(|c| c.child_tn_lst.take());
    let Some(N::Par(before)) = groups.last_mut() else {
        return;
    };
    if let (Some(node), Some(effects)) = (before.c_tn.as_deref_mut(), effects) {
        let list = node.child_tn_lst.get_or_insert_default();
        list.choice.extend(effects.choice);
    }
}

/// How long `node` waits after its parent starts, in milliseconds.
fn delay(node: &p::TLCommonTimeNodeData) -> i64 {
    let starts = node.st_cond_lst.as_deref();
    match starts.and_then(|starts| starts.cond.first()?.delay.as_ref()) {
        Some(p::TLTime::Integer(ms)) => *ms,
        _ => 0,
    }
}

/// When the group `node` ends in its step, in milliseconds: with the longest of its effects, one
/// that plays until something else ends it left out.
fn group_end(node: &p::TLCommonTimeNodeData) -> i64 {
    let effects = node.child_tn_lst.as_deref();
    let longest = effects
        .into_iter()
        .flat_map(|list| &list.choice)
        .filter_map(|effect| end(time_node(effect)?))
        .fold(0.0, f64::max);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "whole milliseconds of a slide are far inside the range of i64"
    )]
    let longest = whole(longest) as i64;
    delay(node) + longest
}

/// The time node of `node`, one that holds others or a behaviour.
fn time_node(node: &N) -> Option<&p::TLCommonTimeNodeData> {
    match node {
        N::Par(held) => held.c_tn.as_deref(),
        other => behaviour(other)?.c_tn.as_deref(),
    }
}

/// From the start of the parent of `node` to the end PowerPoint counts for it, in milliseconds
/// ([`Plays`]); none where a pass of it has no end.
fn end(node: &p::TLCommonTimeNodeData) -> Option<f64> {
    let play = match &node.dur {
        Some(p::TLTime::Integer(ms)) => *ms as f64,
        Some(_) => return None,
        None => {
            let held = node.child_tn_lst.as_deref();
            let mut nodes = held.into_iter().flat_map(|list| &list.choice);
            nodes.try_fold(0.0_f64, |last, child| {
                Some(match time_node(child) {
                    Some(child) => last.max(end(child)?),
                    None => last,
                })
            })?
        }
    };
    let plays = Plays {
        back: node.auto_rev == Some(true),
        count: match &node.repeat_count {
            Some(p::TLTime::Integer(thousandths)) => Some(*thousandths as f64 / 1000.0),
            Some(_) => None,
            None => Some(1.0),
        },
    };
    Some(delay(node) as f64 + play * plays.passes())
}

#[cfg(test)]
mod tests;
