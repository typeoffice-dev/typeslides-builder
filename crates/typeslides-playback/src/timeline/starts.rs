//! When the nodes of a timing tree start, how long one play of them lasts and what they leave
//! (`p:stCondLst`, `dur`, `fill`).

use std::collections::BTreeMap;

use typeslides_model::schema::p;

use crate::input::TriggerEvent;
use crate::time::Fill;

/// Whether the main sequence's child `child` starts with the slide: a start condition other
/// than a click, such as PowerPoint's `evt="onBegin"` on the main sequence (`p:tn`) that it
/// writes beside `delay="indefinite"` for an effect that starts with or after the previous
/// one when nothing comes before it.
pub(super) fn starts_with_slide(child: &p::TimeNodeListChoiceChoice, main: Option<i64>) -> bool {
    let p::TimeNodeListChoiceChoice::Par(par) = child else {
        return false;
    };
    let Some(conds) = par.c_tn.as_deref().and_then(|c| c.st_cond_lst.as_deref()) else {
        return true;
    };
    conds.cond.iter().any(|c| {
        let timed = !matches!(c.delay, Some(p::TLTime::TLTimeIndefinite(_)));
        match (c.evt.as_ref(), &c.choice) {
            (None, None) => timed,
            (
                Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin),
                Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
            ) => timed && (main.is_none() || tn.val == main),
            (Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin), None) => timed,
            _ => false,
        }
    })
}

/// The shape a trigger sequence starts on and the event it waits for: the first start condition
/// naming a shape (`p:spTgt`) with a pointer or sound event, or a media bookmark (`p14:bmkTgt`).
pub(super) fn trigger_start(ctn: &p::TLCommonTimeNodeData) -> Option<(String, TriggerEvent)> {
    ctn.st_cond_lst.as_deref()?.cond.iter().find_map(|c| {
        let evt = c.evt.as_ref()?;
        let p::TLTimeConditionChoiceChoice::TgtEl(t) = c.choice.as_ref()? else {
            return None;
        };
        match (evt, t.choice.as_ref()?) {
            (p::TLTriggerEvent::OnMediaBookmark, p::TLTimeTargetElementChoiceChoice::BmkTgt(b)) => {
                Some((
                    b.spid?.to_string(),
                    TriggerEvent::MediaBookmark(b.bmk_name.clone()?),
                ))
            }
            (evt, p::TLTimeTargetElementChoiceChoice::SpTgt(sp)) => {
                Some((sp.spid.clone()?, TriggerEvent::on_shape(evt)?))
            }
            _ => None,
        }
    })
}

/// When a node with start conditions `conds` starts, its parent starting at `parent`; the
/// earliest condition that does not wait for an event outside the step. `None` when every one
/// waits (a click, a trigger, a media bookmark).
pub(super) fn begin_of(
    conds: Option<&p::TLTimeConditionList>,
    parent: f64,
    ids: &BTreeMap<i64, (f64, Option<f64>)>,
) -> Option<f64> {
    let Some(conds) = conds else {
        return Some(parent);
    };
    conds
        .cond
        .iter()
        .filter_map(|c| {
            let delay = match &c.delay {
                Some(p::TLTime::Integer(d)) => *d as f64,
                Some(p::TLTime::TLTimeIndefinite(_)) => return None,
                Some(p::TLTime::Unknown(_)) => return None,
                None => 0.0,
            };
            let node = |id: Option<i64>| id.and_then(|id| ids.get(&id).copied());
            match (c.evt.as_ref(), &c.choice) {
                (None, None) => Some(parent + delay),
                (
                    Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin),
                    Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
                ) => Some(node(tn.val).map_or(parent, |(b, _)| b) + delay),
                (Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin), None) => {
                    Some(parent + delay)
                }
                (
                    Some(p::TLTriggerEvent::OnEnd | p::TLTriggerEvent::End),
                    Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
                ) => node(tn.val).and_then(|(_, e)| e).map(|e| e + delay),
                _ => None,
            }
        })
        .reduce(f64::min)
}

/// One play's length in ms; `None` for `indefinite` or none stated.
pub(super) fn simple_ms(dur: Option<&p::TLTime>) -> Option<f64> {
    match dur {
        Some(p::TLTime::Integer(d)) => Some(*d as f64),
        _ => None,
    }
}

/// A node's fill: as stated, else SMIL's `auto`, which holds a node that states no length of
/// its own and removes one that does.
pub(super) fn fill_of(fill: Option<&p::TLTimeNodeFillType>, timed: bool) -> Fill {
    match fill {
        Some(p::TLTimeNodeFillType::Hold | p::TLTimeNodeFillType::Freeze) => Fill::Hold,
        Some(p::TLTimeNodeFillType::Remove | p::TLTimeNodeFillType::Transition) => Fill::Remove,
        Some(_) | None if timed => Fill::Remove,
        Some(_) | None => Fill::Hold,
    }
}
