//! `Animate`: a slide's effects in the order they play, each one written with the time nodes
//! PowerPoint writes for it (`testing/powerpoint-probes/effects`,
//! `testing/powerpoint-probes/effect-options`). An effect starts on a click, with the previous
//! effect or after it; a first effect that starts with or after the previous one starts with
//! the slide. An effect that names a `trigger` plays in the sequence a click on that shape
//! or that bookmark of a media starts, and the effect before it is the one before it there. An effect with a `build` plays
//! its target's text part by part. The registry adds what depends on the shapes the effects
//! target ([`crate::builds`]): the parts a text is played by, the build list and each effect's
//! build group. A `Kept` child holds an imported effect no component writes: its time node as
//! read, numbered and started where it stands like the others. With `groupKinds` the steps and
//! their groups state their kinds, as PowerPoint saves a presentation it opened in the binary
//! format (`testing/powerpoint-probes/binary-ppt`).

use std::collections::BTreeMap;

use super::{Call, Expanded, node};
use effect::Entry;
use tree::time_nodes;
use typecore_registry::node::{Child, Prop};

mod behaviours;
mod divide;
mod effect;
mod length;
mod listed;
mod nodes;
mod own;
mod parts;
mod play;
mod presets;
mod props;
mod read;
pub(crate) mod saved;
pub(super) mod sequence;
#[cfg(test)]
mod tests;
mod tree;
mod trigger;

pub(crate) use divide::{ParagraphText, ShapeText, TOGETHER, divided, started, target};
pub(super) use effect::is_effect;
pub(crate) use listed::Listed;
pub(crate) use nodes::number_nodes;
pub use presets::{EffectPreset, effect_presets};
pub(crate) use read::{effects_of, states_kinds};
pub(crate) use trigger::{Trigger, bookmarks_of};

/// The prop of a timing whose effects wait for the slide's shapes, the text they play on and
/// the bookmarks that start them: the effects as the call states them, which [`divided`] writes
/// the timing from. It is taken off the timing with the build list, and no deck holds it.
pub(crate) const WAITING: &str = "waiting";

/// The prop of `Animate` that says whether the steps and groups of its timing state their kinds.
pub(crate) const GROUP_KINDS: &str = "groupKinds";

/// A slide's effects, played in order, as the slide's timing.
pub(super) fn animate(call: Call<'_>) -> Expanded {
    let mut entries = Vec::new();
    for child in call.children {
        match child {
            Child::Node(n) => entries.push(Entry::of(n)?),
            Child::Text(t) if t.trim().is_empty() => {}
            Child::Text(_) => return Err("Animate holds effects only".into()),
        }
    }
    if entries.is_empty() {
        return Err("Animate holds at least one effect".into());
    }
    let mut props = BTreeMap::new();
    if entries.iter().any(Entry::waits) {
        let down = entries.iter().map(Entry::put_down).collect();
        props.insert(WAITING.to_string(), Prop::List(down));
    }
    let kinds = props::truth(call.get(GROUP_KINDS), GROUP_KINDS)?;
    props.insert("tnLst".to_string(), time_nodes(entries, kinds));
    Ok(node("SlideTiming", props, Vec::new()))
}
