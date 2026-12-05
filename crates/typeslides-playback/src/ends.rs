//! What ends a time node other than its own length (`docs/design/playback.md`, 「시간 노드의
//! 시각」): its end conditions (`p:endCondLst`), the children a container waits for
//! (`p:endSync`), and the click an after effect waits for (`masterRel` of a node in an effect's
//! `p:subTnLst`).

use std::collections::BTreeMap;

use typeslides_model::schema::p;

use crate::timeline::NEXT_CLICK;

/// When an end condition ends a node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EndBy {
    /// Nothing in the conditions ends it.
    Nothing,
    /// At this time, from the step's start.
    At(f64),
    /// At the next click (`evt="onNext"`): the node plays until the step ends.
    NextClick,
}

impl EndBy {
    /// The time the node ends at, when a condition gives one: [`NEXT_CLICK`] for the next
    /// click, which ends the node when the step after it starts.
    pub(crate) fn at(self) -> Option<f64> {
        match self {
            Self::At(t) => Some(t),
            Self::NextClick => Some(NEXT_CLICK),
            Self::Nothing => None,
        }
    }
}

/// A condition's delay in ms; `None` for `indefinite` or one that does not read.
fn delay_of(cond: &p::TLTimeCondition) -> Option<f64> {
    match &cond.delay {
        Some(p::TLTime::Integer(d)) => Some(*d as f64),
        Some(p::TLTime::TLTimeIndefinite(_) | p::TLTime::Unknown(_)) => None,
        None => Some(0.0),
    }
}

/// When the end conditions `conds` end a node whose parent began at `parent`, the nodes read
/// so far timed in `ids`; and what of them the playback does not play.
///
/// A condition with a delay alone ends the node that long after its parent's begin, as a
/// delay alone starts one (PowerPoint 16.114 ended an effect starting 500 ms into its group with
/// `delay="1300"` at 1300 ms into the group: `testing/vrt/cases/playback-trees`); one naming a node
/// (`p:tn`) that long after that node's begin (`onBegin`, `begin`) or end (`onEnd`, `end`);
/// `onNext` at the next click, where the node holds what a whole play leaves (PowerPoint
/// 16.114: `testing/vrt/cases/playback-conditions`). Of several, the earliest time ends it.
pub(crate) fn end_by(
    conds: Option<&p::TLTimeConditionList>,
    parent: f64,
    ids: &BTreeMap<i64, (f64, Option<f64>)>,
) -> (EndBy, Option<&'static str>) {
    let Some(conds) = conds else {
        return (EndBy::Nothing, None);
    };
    let mut at: Option<f64> = None;
    let mut next_click = false;
    let mut unplayed = None;
    for cond in &conds.cond {
        let Some(delay) = delay_of(cond) else {
            continue;
        };
        let node = |id: Option<i64>| id.and_then(|id| ids.get(&id).copied());
        let time = match (cond.evt.as_ref(), &cond.choice) {
            (None, None) => Some(parent + delay),
            (
                Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin),
                Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
            ) => node(tn.val).map(|(b, _)| b + delay),
            (
                Some(p::TLTriggerEvent::OnEnd | p::TLTriggerEvent::End),
                Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
            ) => node(tn.val).and_then(|(_, e)| e).map(|e| e + delay),
            (Some(p::TLTriggerEvent::OnNext), _) => {
                next_click = true;
                None
            }
            _ => {
                unplayed = Some(
                    "an end condition the playback does not play (onPrev, a click on a shape, \
                     media, a node not yet timed)",
                );
                None
            }
        };
        if let Some(t) = time {
            at = Some(at.map_or(t, |a| a.min(t)));
        }
    }
    let ended = match (at, next_click) {
        (Some(t), _) => EndBy::At(t),
        (None, true) => EndBy::NextClick,
        (None, false) => EndBy::Nothing,
    };
    (ended, unplayed)
}

/// When a container whose children end at `children` (in document order, `None` for one that
/// does not end by itself) ends by its `p:endSync`; `None` when it waits for a child that does
/// not end, or the condition is one the playback does not read (the second value says so).
///
/// `rtn="first"` ends it with the child that ends first, `last` and `all` with the one that
/// ends last; `p:tn` with the child of that id (`ids`).
pub(crate) fn synced(
    sync: &p::TLTimeCondition,
    children: &[Option<f64>],
    ids: &BTreeMap<i64, (f64, Option<f64>)>,
) -> (Option<f64>, Option<&'static str>) {
    let delay = delay_of(sync).unwrap_or(0.0);
    let end = match (&sync.evt, &sync.choice) {
        (
            Some(p::TLTriggerEvent::End | p::TLTriggerEvent::OnEnd) | None,
            Some(p::TLTimeConditionChoiceChoice::Rtn(rtn)),
        ) => match rtn.val {
            Some(p::TLTriggerRuntimeNode2::First) => {
                children.iter().flatten().copied().reduce(f64::min)
            }
            Some(p::TLTriggerRuntimeNode2::Unknown(_)) => {
                return (
                    None,
                    Some("a p:endSync naming a node kind the schema does not list"),
                );
            }
            Some(p::TLTriggerRuntimeNode2::Last | p::TLTriggerRuntimeNode2::All) | None => children
                .iter()
                .try_fold(None::<f64>, |end, c| {
                    c.map(|c| Some(end.map_or(c, |e: f64| e.max(c))))
                })
                .flatten(),
        },
        (
            Some(p::TLTriggerEvent::End | p::TLTriggerEvent::OnEnd) | None,
            Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
        ) => tn.val.and_then(|id| ids.get(&id)).and_then(|(_, e)| *e),
        _ => {
            return (
                None,
                Some("a p:endSync the playback does not play (an event other than an end)"),
            );
        }
    };
    (end.map(|e| e + delay), None)
}

/// The `masterRel` of a node in an effect's `p:subTnLst`: what its start is timed from.
pub(crate) fn master_rel(
    node: &p::TimeNodeListChoiceChoice,
) -> Option<p::TLTimeNodeMasterRelation> {
    use p::TimeNodeListChoiceChoice as N;
    let ctn = match node {
        N::Par(n) => n.c_tn.as_deref(),
        N::Seq(n) => n.c_tn.as_deref(),
        N::Excl(n) => n.c_tn.as_deref(),
        N::Anim(b) => b.c_bhvr.as_deref().and_then(|c| c.c_tn.as_deref()),
        N::Set(b) => b.c_bhvr.as_deref().and_then(|c| c.c_tn.as_deref()),
        N::AnimEffect(b) => b.c_bhvr.as_deref().and_then(|c| c.c_tn.as_deref()),
        N::AnimMotion(b) => b.c_bhvr.as_deref().and_then(|c| c.c_tn.as_deref()),
        N::AnimRot(b) => b.c_bhvr.as_deref().and_then(|c| c.c_tn.as_deref()),
        N::AnimScale(b) => b.c_bhvr.as_deref().and_then(|c| c.c_tn.as_deref()),
        N::AnimClr(b) => b.c_bhvr.as_deref().and_then(|c| c.c_tn.as_deref()),
        N::Cmd(b) => b.c_bhvr.as_deref().and_then(|c| c.c_tn.as_deref()),
        N::Audio(_) | N::Video(_) => None,
    };
    ctn.and_then(|c| c.master_rel.clone())
}
