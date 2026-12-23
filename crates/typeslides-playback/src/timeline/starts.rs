//! When the nodes of a timing tree start, how long and how often they play and what they leave
//! (`p:stCondLst`, `dur`, `repeatCount`, `repeatDur`, `fill`).

use typeslides_model::schema::p;

use crate::ends::NodeTimes;
use crate::input::TriggerEvent;
use crate::time::{Fill, Repeat};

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
    times: &NodeTimes,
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
            match (c.evt.as_ref(), &c.choice) {
                (None, None) => Some(parent + delay),
                (
                    Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin),
                    Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
                ) => Some(times.of(tn.val).map_or(parent, |n| n.begin) + delay),
                (Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin), None) => {
                    Some(parent + delay)
                }
                (
                    Some(p::TLTriggerEvent::OnEnd | p::TLTriggerEvent::End),
                    Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
                ) => times.of(tn.val).and_then(|n| n.end).map(|e| e + delay),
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

/// How often a node plays (`repeatCount`) and the most its plays may last (`repeatDur`). A length
/// alone plays the node again until it has passed (PowerPoint 16.114,
/// `testing/powerpoint-probes/time-dials`).
pub(super) fn repeats_of(ctn: &p::TLCommonTimeNodeData) -> (Repeat, Option<f64>) {
    let lasts = match &ctn.repeat_dur {
        Some(p::TLTime::Integer(ms)) => Some(*ms as f64),
        _ => None,
    };
    let count = match &ctn.repeat_count {
        Some(p::TLTime::Integer(n)) => Repeat::Count(*n as f64 / 1000.0),
        Some(p::TLTime::TLTimeIndefinite(_)) => Repeat::Indefinite,
        Some(p::TLTime::Unknown(_)) => Repeat::Count(1.0),
        None => match &ctn.repeat_dur {
            Some(p::TLTime::Integer(_) | p::TLTime::TLTimeIndefinite(_)) => Repeat::Indefinite,
            Some(p::TLTime::Unknown(_)) | None => Repeat::Count(1.0),
        },
    };
    (count, lasts)
}

/// What a node leaves when it ends (`fill`): what it changed for `hold` and `freeze`, nothing for
/// any other and for a node that states none (PowerPoint 16.114 took back what a behaviour, an
/// effect, a group and a click step without `fill` had changed as each ended,
/// `testing/powerpoint-probes/time-dials`). [`stays_with_parent`] is the exception.
pub(super) fn fill_of(ctn: &p::TLCommonTimeNodeData) -> Fill {
    match &ctn.fill {
        Some(p::TLTimeNodeFillType::Hold | p::TLTimeNodeFillType::Freeze) => Fill::Hold,
        Some(
            p::TLTimeNodeFillType::Remove
            | p::TLTimeNodeFillType::Transition
            | p::TLTimeNodeFillType::Unknown(_),
        )
        | None => Fill::Remove,
    }
}

/// Whether the container `ctn` keeps what its children changed until its own container ends: one
/// that states how often it plays and no `fill` that holds. PowerPoint 16.114 left what an effect
/// and a group with a `repeatCount` had changed until the group or the step around it ended, with
/// a `dur` or without, and for good where that did not end; one with a `repeatDur`, an `autoRev` or
/// a `spd` alone lost it at its own end (`testing/powerpoint-probes/time-dials`).
pub(super) fn stays_with_parent(ctn: &p::TLCommonTimeNodeData) -> bool {
    ctn.repeat_count.is_some() && fill_of(ctn) == Fill::Remove
}
