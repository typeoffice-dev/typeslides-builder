//! A slide's effects edited where they are written: the effect components inside the
//! slide's `Animate` element. An effect is taken out, moved among the others, given another
//! start, delay, duration, side or another of its props, added for a shape, or written again
//! for another one; the slide's timing follows because `Animate` writes it from the effects in
//! the order they stand.
//!
//! Every operation answers the one [`Patch`] that turns the source into its edited form,
//! covering only the text that differs, so what is written around the effects is kept. An
//! effect that stands first and starts with or after the previous one starts with the slide.

mod attributes;
mod change;
mod copy;
mod follow;
mod source;
mod value;
mod writers;

use std::slice;

use typecore_author::edit::{
    EditError, Patch, ensure_element_key, fail, move_element, whole_lines,
};
use typecore_author::offset;
use typecore_registry::{KeyRules, Source};
use typeslides_registry::effect_presets;

pub use attributes::{Attributes, Unfit};
pub use change::{EffectChange, change_effects};
pub use copy::{EffectCopy, PastedOn, paste_effects};
pub use follow::{code_without_prop, effects_after};
pub use source::{AnimateSource, EffectSource, KEPT, animate_source, animate_source_in};
pub use value::EffectValue;
pub use writers::sequence;

use source::Written;

use crate::presentation;

/// The props of a [`KEPT`] an edit writes.
const KEPT_EDITS: &[&str] = &["start", "trigger"];

/// The patch from `old` to `new`: the text between their common prefix and suffix.
fn diff(file: &str, old: &str, new: &str) -> Vec<Patch> {
    if old == new {
        return Vec::new();
    }
    let prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let prefix = (0..=prefix)
        .rev()
        .find(|i| old.is_char_boundary(*i) && new.is_char_boundary(*i))
        .unwrap_or(0);
    let max_suffix = old.len().min(new.len()) - prefix;
    let suffix = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = (0..=suffix)
        .rev()
        .find(|s| old.is_char_boundary(old.len() - s) && new.is_char_boundary(new.len() - s))
        .unwrap_or(0);
    vec![Patch::new(
        file,
        prefix..old.len() - suffix,
        &new[prefix..new.len() - suffix],
    )]
}

fn apply(source: &str, patches: &[Patch]) -> String {
    let mut sorted: Vec<&Patch> = patches.iter().collect();
    sorted.sort_by_key(|p| (p.range.start, p.range.end));
    let mut out = source.to_string();
    for p in sorted.into_iter().rev() {
        out.replace_range(p.range.clone(), &p.text);
    }
    out
}

fn effect_at<'a>(
    path: &str,
    animate: &'a AnimateSource,
    index: usize,
) -> Result<&'a EffectSource, EditError> {
    animate.effects.get(index).map_or_else(
        || {
            fail(format!(
                "{path}: Animate has {} effects, so there is no effect {index}",
                animate.effects.len()
            ))
        },
        Ok,
    )
}

/// Takes effect `index` out of the slide's `Animate`; the last effect takes the whole
/// `Animate` with it.
pub fn remove_effect(
    path: &str,
    source: &str,
    slide: &Source,
    index: usize,
) -> Result<Vec<Patch>, EditError> {
    let animate = Written::required(path, source, slide)?.animate;
    let effect = effect_at(path, &animate, index)?;
    let range = if animate.effects.len() == 1 {
        whole_lines(source, &animate.range)
    } else {
        whole_lines(source, &effect.range)
    };
    let removed = apply(source, &[Patch::new(path, range, "")]);
    Ok(diff(path, source, &removed))
}

/// Moves effect `index` to `to`, counted among the effects once it is taken out.
pub fn move_effect(
    path: &str,
    source: &str,
    slide: &Source,
    index: usize,
    to: usize,
) -> Result<Vec<Patch>, EditError> {
    let animate = Written::required(path, source, slide)?.animate;
    let effect = effect_at(path, &animate, index)?;
    if to >= animate.effects.len() {
        return fail(format!(
            "{path}: Animate has {} effects, so no effect moves to {to}",
            animate.effects.len()
        ));
    }
    let patches = move_element(
        path,
        source,
        effect.range.start,
        path,
        source,
        animate.range.start,
        Some(to),
    )?;
    let moved = apply(source, &patches);
    Ok(diff(path, source, &moved))
}

/// Writes prop `name` of effect `index` as `value`, or takes it out for none. A prop the
/// source computes is refused: its value is not written on the effect.
pub fn set_effect_prop(
    path: &str,
    source: &str,
    slide: &Source,
    index: usize,
    name: &str,
    value: Option<&EffectValue>,
) -> Result<Vec<Patch>, EditError> {
    let change = EffectChange {
        sets: vec![(index, name.to_string(), value.cloned())],
        ..EffectChange::default()
    };
    change_effects(path, source, slide, &change)
}

/// The effect component `component` as an effect added writes it: `from` only where it takes a side.
fn added(component: &str, from: Option<&str>) -> Result<EffectCopy, EditError> {
    let Some(preset) = effect_presets().find(|p| p.name == component) else {
        return fail(format!("{component} is not an effect component"));
    };
    let side = from.filter(|_| preset.directional);
    let side = side.map(|side| ("from".to_string(), EffectValue::Text(side.to_string())));
    Ok(EffectCopy {
        component: component.to_string(),
        props: side.into_iter().collect(),
    })
}

/// Adds effect component `component` for the shape keyed `target` at `index` of the slide's
/// `Animate` (last for none), writing `Animate` as the slide's last child when it has none.
/// `from` is written only for an effect that takes a side.
pub fn add_effect(
    path: &str,
    source: &str,
    slide: &Source,
    index: Option<usize>,
    component: &str,
    target: &str,
    from: Option<&str>,
) -> Result<Vec<Patch>, EditError> {
    let effect = added(component, from)?;
    let on = PastedOn::Key(target.to_string());
    paste_effects(path, source, slide, index, &[], &[effect], &on)
}

/// [`add_effect`] for the element of the slide's own source that starts at `shape`, which is
/// given a `key` first when it has none, so the effect's `target` names it. The key and the
/// effect are one patch of the source. The element must stand in the slide element's source,
/// after its start, so the slide's position holds.
pub fn add_effect_for_shape(
    path: &str,
    source: &str,
    slide: &Source,
    shape: &Source,
    index: Option<usize>,
    component: &str,
    from: Option<&str>,
) -> Result<Vec<Patch>, EditError> {
    let effect = added(component, from)?;
    let on = PastedOn::Written(shape.clone());
    paste_effects(path, source, slide, index, &[], &[effect], &on)
}

/// How a slide's source names what starts an effect.
#[derive(Debug, Clone, PartialEq)]
pub enum WrittenTrigger {
    /// As the value of the effect's `trigger`.
    Value(EffectValue),
    /// By the place of an element written without a key, and the bookmark of its media: the
    /// edit gives the element a key first, so the `trigger` can name it.
    ByShape {
        shape: Source,
        bookmark: Option<String>,
    },
}

/// Has `by` start the effects at `indices`: each names it as its `trigger`, and the first of
/// them starts by itself whatever it waited for before, as PowerPoint 16.114 writes an effect
/// that started with the one before it (measured); the key of a shape without one is part of
/// the same change of the source.
fn trigger_effects(
    path: &str,
    source: &str,
    slide: &Source,
    by: &WrittenTrigger,
    indices: &[usize],
) -> Result<Vec<Patch>, EditError> {
    let (keyed_source, trigger) = match by {
        WrittenTrigger::Value(value) => (None, value.clone()),
        WrittenTrigger::ByShape { shape, bookmark } => {
            let (keyed_source, key) = keyed(path, source, slide, shape)?;
            let trigger = EffectValue::trigger(&key, bookmark.as_deref());
            (Some(keyed_source), trigger)
        }
    };
    let set = |index: &usize| (*index, "trigger".to_string(), Some(trigger.clone()));
    let own_start = indices.first().map(|first| (*first, "start".into(), None));
    let change = EffectChange {
        sets: indices.iter().map(set).chain(own_start).collect(),
        ..EffectChange::default()
    };
    let Some(keyed_source) = keyed_source else {
        return change_effects(path, source, slide, &change);
    };
    let patches = change_effects(path, &keyed_source, slide, &change)?;
    Ok(diff(path, source, &apply(&keyed_source, &patches)))
}

/// `source` with a key on the element of the slide's own source that starts at `shape`, and that
/// key. The element must stand in the slide element's source, after its start, so the slide's
/// position holds.
fn keyed(
    path: &str,
    source: &str,
    slide: &Source,
    shape: &Source,
) -> Result<(String, String), EditError> {
    if shape.file != path || slide.file != path {
        return fail(format!(
            "{path}: the shape and the slide are not both written here"
        ));
    }
    let slide_at = offset(source, slide.line, slide.column);
    let shape_at = offset(source, shape.line, shape.column);
    if !matches!((slide_at, shape_at), (Some(s), Some(e)) if e > s) {
        return fail(format!(
            "{shape}: the shape is not written inside the slide element"
        ));
    }
    let keyed = ensure_element_key(path, source, shape, &KeyRules::default(), presentation())?;
    let mut keyed_source = source.to_string();
    if let Some(p) = &keyed.patch {
        keyed_source = apply(source, slice::from_ref(p));
    }
    Ok((keyed_source, keyed.key))
}

/// One change to a slide's effects, as the animation pane asks for it.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectEdit {
    /// Takes effect `index` out.
    Remove { index: usize },
    /// Moves effect `index` to `to`, counted among the effects once it is taken out.
    Move { index: usize, to: usize },
    /// Writes prop `name` of effect `index`, or takes it out for none.
    Set {
        index: usize,
        name: String,
        value: Option<EffectValue>,
    },
    /// Has `by` start the effects at `indices`, as one change.
    Trigger {
        indices: Vec<usize>,
        by: WrittenTrigger,
    },
    /// Adds `component` for the shape keyed `target` at `index` (last for none).
    Add {
        index: Option<usize>,
        component: String,
        target: String,
        from: Option<String>,
    },
    /// Adds `component` for the element written at `shape`, giving it a key first when it
    /// has none, as one change.
    AddForShape {
        index: Option<usize>,
        component: String,
        shape: Source,
        from: Option<String>,
    },
    /// Writes `effects` at `index` (last for none), in the order they stand, in place of the
    /// effects `replaced`.
    Paste {
        index: Option<usize>,
        replaced: Vec<usize>,
        effects: Vec<EffectCopy>,
        on: PastedOn,
    },
}

/// The patches that make `edit` of the slide element starting at `slide`.
pub fn edit_effects(
    path: &str,
    source: &str,
    slide: &Source,
    edit: &EffectEdit,
) -> Result<Vec<Patch>, EditError> {
    match edit {
        EffectEdit::Remove { index } => remove_effect(path, source, slide, *index),
        EffectEdit::Move { index, to } => move_effect(path, source, slide, *index, *to),
        EffectEdit::Set { index, name, value } => {
            set_effect_prop(path, source, slide, *index, name, value.as_ref())
        }
        EffectEdit::Trigger { indices, by } => trigger_effects(path, source, slide, by, indices),
        EffectEdit::Add {
            index,
            component,
            target,
            from,
        } => add_effect(
            path,
            source,
            slide,
            *index,
            component,
            target,
            from.as_deref(),
        ),
        EffectEdit::AddForShape {
            index,
            component,
            shape,
            from,
        } => add_effect_for_shape(
            path,
            source,
            slide,
            shape,
            *index,
            component,
            from.as_deref(),
        ),
        EffectEdit::Paste {
            index,
            replaced,
            effects,
            on,
        } => paste_effects(path, source, slide, *index, replaced, effects, on),
    }
}

#[cfg(test)]
mod tests;
