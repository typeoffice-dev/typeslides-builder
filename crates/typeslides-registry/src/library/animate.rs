//! `Animate`: a slide's effects in the order they play, each one written with the time nodes
//! PowerPoint writes for it (`testing/powerpoint-probes/effects`,
//! `testing/powerpoint-probes/effect-options`). An effect starts on a click, with the previous
//! effect or after it; a first effect that starts with or after the previous one starts with
//! the slide. An effect that names a `trigger` plays in the sequence a click on that shape
//! starts, and the effect before it is the one before it there. The registry adds the build
//! list and each effect's build group, which depend on the kind of shape the effect targets. A
//! `Kept` child holds an imported effect no component writes: its time node as read, numbered
//! and started where it stands like the others.

use std::collections::BTreeMap;

use super::{Call, Expanded, node, num, obj, text};
use effect::{Entry, Start};
use sequence::{hold, main_sequence, on_click, triggered_sequence, with_slide};
use typecore_registry::node::{Child, Prop};

mod effect;
mod length;
mod nodes;
mod play;
mod presets;
mod read;
pub(super) mod sequence;
#[cfg(test)]
mod tests;

pub(super) use effect::is_effect;
pub(crate) use nodes::number_nodes;
pub use presets::{EffectPreset, effect_presets};
pub(crate) use read::effects_of;

/// Effects that start together: where the group begins and ends from its step's start, in
/// milliseconds, and its effects' time nodes.
struct Group {
    at: f64,
    end: f64,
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
                nodes: Vec::new(),
            });
        }
        let Some(group) = self.groups.last_mut() else {
            return;
        };
        let mut ctn = entry.ctn;
        ctn.insert("nodeType".to_string(), text(entry.start.node_type()));
        let ctn = Prop::Object(ctn);
        group.end = group.end.max(group.at + length::end(&ctn).unwrap_or(0.0));
        group.nodes.push(obj([("cTn", ctn)]));
    }

    /// The step as a time node that starts as `conds` say.
    fn node(self, conds: Prop) -> Prop {
        let groups = self
            .groups
            .into_iter()
            .map(|g| hold(nodes::delay_cond(num(g.at)), g.nodes))
            .collect();
        hold(conds, groups)
    }
}

/// A slide's effects, played in order, as the slide's timing.
pub(super) fn animate(call: Call<'_>) -> Expanded {
    let mut main = Sequence::default();
    let mut triggered: Vec<(String, Sequence)> = Vec::new();
    for child in call.children {
        let entry = match child {
            Child::Node(n) => Entry::of(n)?,
            Child::Text(t) if t.trim().is_empty() => continue,
            Child::Text(_) => return Err("Animate holds effects only".into()),
        };
        let Some(shape) = entry.trigger.clone() else {
            main.add(entry);
            continue;
        };
        match triggered.iter_mut().find(|(key, _)| *key == shape) {
            Some((_, sequence)) => sequence.add(entry),
            None => {
                let mut sequence = Sequence::default();
                sequence.add(entry);
                triggered.push((shape, sequence));
            }
        }
    }
    if main.steps.is_empty() && triggered.is_empty() {
        return Err("Animate holds at least one effect".into());
    }
    let mut sequences = Vec::new();
    if !main.steps.is_empty() {
        let steps = main.steps.into_iter().map(|step| {
            let conds = match step.unclicked {
                true => with_slide(),
                false => on_click(),
            };
            step.node(conds)
        });
        sequences.push(main_sequence(steps.collect()));
    }
    for (shape, sequence) in triggered {
        // The click that starts the sequence plays its first step; the next ones wait for
        // clicks of their own.
        let steps = sequence.steps.into_iter().enumerate().map(|(i, step)| {
            let conds = match i {
                0 => nodes::delay_cond(num(0.0)),
                _ => on_click(),
            };
            step.node(conds)
        });
        sequences.push(triggered_sequence(&shape, steps.collect()));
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
    number_nodes(&mut root, &mut || {
        last += 1.0;
        last
    });
    let props = BTreeMap::from([("tnLst".to_string(), obj([("par", root)]))]);
    Ok(node("SlideTiming", props, Vec::new()))
}
