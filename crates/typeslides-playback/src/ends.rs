//! The times of the nodes of a timing tree as they are read, the end a container takes from its
//! children (`p:endSync`; `docs/design/playback.md`, 「시간 노드의 시각」), and what a node of any
//! kind states about its time.

use std::collections::BTreeMap;

use typeslides_model::schema::p;

use crate::time::Timing;

/// When a node starts and ends, in the time of the container it stands in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NodeTime {
    pub begin: f64,
    /// No end for a node nothing in its step ends, [`NEXT_CLICK`] for one the next click ends.
    ///
    /// [`NEXT_CLICK`]: crate::time::NEXT_CLICK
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

    /// How long after its strand's start the innermost container of a time of its own starts.
    pub(crate) fn inside(&self) -> f64 {
        self.outside.iter().map(|(_, begin)| begin).sum()
    }

    /// The times of the nodes read, once every container has been left.
    pub(crate) fn into_read(self) -> BTreeMap<i64, NodeTime> {
        self.read
    }

    /// The time of the node `id`, when it has been read.
    pub(crate) fn of(&self, id: i64) -> Option<NodeTime> {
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
    let delay = match &sync.delay {
        Some(p::TLTime::Integer(ms)) => *ms as f64,
        Some(p::TLTime::TLTimeIndefinite(_) | p::TLTime::Unknown(_)) | None => 0.0,
    };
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
        ) => tn
            .val
            .and_then(|id| times.of(id))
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
