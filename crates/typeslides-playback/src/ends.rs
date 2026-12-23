//! What ends a time node other than its own length (`docs/design/playback.md`, 「시간 노드의
//! 시각」): its end conditions (`p:endCondLst`), the children a container waits for
//! (`p:endSync`), and the click an after effect waits for (`masterRel` of a node in an effect's
//! `p:subTnLst`).

use std::collections::BTreeMap;

use typeslides_model::schema::p;

use crate::time::{NEXT_CLICK, Timing};

/// When a node starts and ends, in the time of the container it stands in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NodeTime {
    pub begin: f64,
    /// No end for a node nothing in its step ends, [`NEXT_CLICK`] for one the next click ends.
    pub end: Option<f64>,
}

/// The times of the nodes read so far, by `p:cTn@id`, as the container being read sees them.
#[derive(Debug, Default)]
pub(crate) struct NodeTimes {
    /// The nodes read inside the innermost container of a time of its own.
    read: BTreeMap<i64, NodeTime>,
    /// The nodes read outside each such container, and where it starts among them.
    outside: Vec<(BTreeMap<i64, NodeTime>, f64)>,
}

impl NodeTimes {
    /// Keeps the time of the node `id`.
    pub(crate) fn note(&mut self, id: Option<i64>, time: NodeTime) {
        if let Some(id) = id {
            self.read.insert(id, time);
        }
    }

    /// The time of the node `id`, when it has been read.
    pub(crate) fn of(&self, id: Option<i64>) -> Option<NodeTime> {
        let id = id?;
        if let Some(time) = self.read.get(&id) {
            return Some(*time);
        }
        let mut inside = 0.0;
        self.outside.iter().rev().find_map(|(read, begin)| {
            inside += begin;
            read.get(&id).map(|time| NodeTime {
                begin: time.begin - inside,
                end: time.end.map(|e| e - inside),
            })
        })
    }

    /// Starts reading a container of a time of its own that starts at `begin`.
    pub(crate) fn enter(&mut self, begin: f64) {
        self.outside.push((std::mem::take(&mut self.read), begin));
    }

    /// Ends reading that container, whose time is `container`: the times of the nodes in it
    /// become times of the container around it.
    pub(crate) fn leave(&mut self, container: &Timing) {
        let Some((outside, _)) = self.outside.pop() else {
            return;
        };
        let inside = std::mem::replace(&mut self.read, outside);
        self.read.extend(inside.into_iter().map(|(id, time)| {
            let time = NodeTime {
                begin: container.first(time.begin),
                end: container.last(time.end),
            };
            (id, time)
        }));
    }
}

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
/// so far timed in `times`; and what of them the playback does not play.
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
    times: &NodeTimes,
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
        let time = match (cond.evt.as_ref(), &cond.choice) {
            (None, None) => Some(parent + delay),
            (
                Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin),
                Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
            ) => times.of(tn.val).map(|n| n.begin + delay),
            (
                Some(p::TLTriggerEvent::OnEnd | p::TLTriggerEvent::End),
                Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
            ) => times.of(tn.val).and_then(|n| n.end).map(|e| e + delay),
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
/// ends last; `p:tn` with the child of that id.
pub(crate) fn synced(
    sync: &p::TLTimeCondition,
    children: &[Option<f64>],
    times: &NodeTimes,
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
        ) => times
            .of(tn.val)
            .and_then(|n| n.end)
            .filter(|e| e.is_finite()),
        _ => {
            return (
                None,
                Some("a p:endSync the playback does not play (an event other than an end)"),
            );
        }
    };
    (end.map(|e| e + delay), None)
}

/// What a node that changes something states about its time and its target (`p:cBhvr`); `None`
/// for a container and a media node.
pub(crate) fn behaviour(node: &p::TimeNodeListChoiceChoice) -> Option<&p::TLCommonBehaviorData> {
    use p::TimeNodeListChoiceChoice as N;
    match node {
        N::Anim(b) => b.c_bhvr.as_deref(),
        N::Set(b) => b.c_bhvr.as_deref(),
        N::AnimEffect(b) => b.c_bhvr.as_deref(),
        N::AnimMotion(b) => b.c_bhvr.as_deref(),
        N::AnimRot(b) => b.c_bhvr.as_deref(),
        N::AnimScale(b) => b.c_bhvr.as_deref(),
        N::AnimClr(b) => b.c_bhvr.as_deref(),
        N::Cmd(b) => b.c_bhvr.as_deref(),
        N::Par(_) | N::Seq(_) | N::Excl(_) | N::Audio(_) | N::Video(_) => None,
    }
}

/// The common time node (`p:cTn`) of a container; `None` for a behaviour and a media node.
pub(crate) fn container(node: &p::TimeNodeListChoiceChoice) -> Option<&p::TLCommonTimeNodeData> {
    use p::TimeNodeListChoiceChoice as N;
    match node {
        N::Par(n) => n.c_tn.as_deref(),
        N::Seq(n) => n.c_tn.as_deref(),
        N::Excl(n) => n.c_tn.as_deref(),
        _ => None,
    }
}

/// The common time node (`p:cTn`) of a container or a behaviour; `None` for a media node.
pub(crate) fn time_node(node: &p::TimeNodeListChoiceChoice) -> Option<&p::TLCommonTimeNodeData> {
    container(node).or_else(|| behaviour(node)?.c_tn.as_deref())
}

/// The `masterRel` of a node in an effect's `p:subTnLst`: what its start is timed from.
pub(crate) fn master_rel(
    node: &p::TimeNodeListChoiceChoice,
) -> Option<p::TLTimeNodeMasterRelation> {
    time_node(node)?.master_rel.clone()
}
