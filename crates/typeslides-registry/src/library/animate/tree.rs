//! The time nodes a slide's effects are written as: sequences of the steps clicks play, each
//! step's groups of effects that start together, and the effects.

use std::collections::BTreeMap;

use super::super::{num, obj, text};
use super::effect::{Entry, Start};
use super::sequence::{held, main_sequence, on_click, triggered_sequence, with_slide};
use super::trigger::Trigger;
use super::{length, nodes};
use typecore_registry::node::Prop;
use typeslides_model::plays::whole;

/// Effects that start together: where the group begins and ends from its step's start, in
/// milliseconds, how its first effect starts, and its effects' time nodes.
struct Group {
    at: f64,
    end: f64,
    start: Start,
    nodes: Vec<Prop>,
}

/// What one click plays.
#[derive(Default)]
struct Step {
    /// Whether the step opens with an effect that starts with or after the previous one, where
    /// none stands before it.
    unclicked: bool,
    groups: Vec<Group>,
}

/// The effects one sequence plays: the main one, or one a click on a shape starts.
#[derive(Default)]
struct Sequence {
    steps: Vec<Step>,
}

impl Sequence {
    fn add(&mut self, entry: Entry) {
        let clicked = entry.start == Start::OnClick;
        if clicked || self.steps.is_empty() {
            self.steps.push(Step {
                unclicked: !clicked,
                groups: Vec::new(),
            });
        }
        if let Some(step) = self.steps.last_mut() {
            step.add(entry);
        }
    }
}

impl Step {
    fn add(&mut self, entry: Entry) {
        if entry.start != Start::WithPrevious || self.groups.is_empty() {
            let at = self.groups.last().map_or(0.0, |g| g.end);
            self.groups.push(Group {
                at,
                end: at,
                start: entry.start,
                nodes: Vec::new(),
            });
        }
        let Some(group) = self.groups.last_mut() else {
            return;
        };
        let mut ctn = entry.ctn;
        ctn.insert("nodeType".to_string(), text(entry.start.node_type()));
        let ctn = Prop::Object(ctn);
        let end = length::end(&ctn, entry.turns).unwrap_or(0.0);
        // The file counts in whole milliseconds.
        group.end = group.end.max(whole(group.at + end));
        group.nodes.push(obj([("cTn", ctn)]));
    }

    /// The step as a time node that starts as `conds` say; with `kinds` it and its groups state
    /// their kinds.
    fn node(self, conds: Prop, kinds: bool) -> Prop {
        let groups = self
            .groups
            .into_iter()
            .map(|g| {
                let kind = match g.start {
                    Start::AfterPrevious => "afterGroup",
                    Start::OnClick | Start::WithPrevious => "withGroup",
                };
                held(kinds.then_some(kind), nodes::delay_cond(num(g.at)), g.nodes)
            })
            .collect();
        held(kinds.then_some("clickPar"), conds, groups)
    }
}

/// The time node list (`p:tnLst`) that plays `entries` in their order: the main sequence, then
/// one for each trigger of effects, in the order the triggers come first. With `kinds` each step
/// and group states its kind, as PowerPoint saves a presentation it opened in the binary format.
pub(super) fn time_nodes(entries: impl IntoIterator<Item = Entry>, kinds: bool) -> Prop {
    let mut main = Sequence::default();
    let mut triggered: Vec<(Trigger, Sequence)> = Vec::new();
    for entry in entries {
        let Some(trigger) = entry.trigger.clone() else {
            main.add(entry);
            continue;
        };
        match triggered.iter_mut().find(|(of, _)| *of == trigger) {
            Some((_, sequence)) => sequence.add(entry),
            None => {
                let mut sequence = Sequence::default();
                sequence.add(entry);
                triggered.push((trigger, sequence));
            }
        }
    }
    let mut sequences = Vec::new();
    if !main.steps.is_empty() {
        let steps = main.steps.into_iter().map(|step| {
            let conds = match step.unclicked {
                true => with_slide(),
                false => on_click(),
            };
            step.node(conds, kinds)
        });
        sequences.push(main_sequence(steps.collect()));
    }
    for (trigger, sequence) in triggered {
        // What starts the sequence plays its first step; the next ones wait for clicks of
        // their own.
        let steps = sequence.steps.into_iter().enumerate().map(|(i, step)| {
            let conds = match i {
                0 => nodes::delay_cond(num(0.0)),
                _ => on_click(),
            };
            step.node(conds, kinds)
        });
        sequences.push(triggered_sequence(&trigger, steps.collect()));
    }
    let mut root = obj([(
        "cTn",
        obj([
            ("dur", text("indefinite")),
            ("restart", text("never")),
            ("nodeType", text("tmRoot")),
            ("childTnLst", obj([("seq", nodes::repeated(sequences))])),
        ]),
    )]);
    let mut last = 0.0;
    nodes::number_nodes(&mut root, &mut || {
        last += 1.0;
        last
    });
    Prop::Object(BTreeMap::from([("par".to_string(), root)]))
}
