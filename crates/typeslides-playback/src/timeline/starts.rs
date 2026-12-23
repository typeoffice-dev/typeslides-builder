//! Which steps wait for a click, how long and how often the nodes of a timing tree play and what
//! they leave (`dur`, `repeatCount`, `repeatDur`, `fill`).

use typeslides_model::schema::p;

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
