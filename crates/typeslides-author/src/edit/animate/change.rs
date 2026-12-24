//! Several changes of a slide's effects made as one: the effects in another order, and props of
//! theirs written or taken out.
//!
//! The module is read once however many effects change, and only the effects that leave their
//! places among the others are written again elsewhere, each on lines of its own where the
//! effects around it stand on theirs. What is written between the effects stays where it is.

use std::collections::BTreeSet;
use std::ops::Range;

use typecore_author::Value;
use typecore_author::edit::{EditError, Patch, fail, import_name, lifted, reindent, whole_lines};
use typecore_registry::Source;
use typeslides_registry::effect_presets;

use super::source::{KEPT, Written};
use super::value::EffectValue;
use super::{KEPT_EDITS, apply, diff, effect_at};
use crate::{RUNTIME_SOURCE, is_component_source};

/// A change of the effects a slide writes, each named by its place before the change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectChange {
    /// The effects in their new order; empty when it stays.
    pub order: Vec<usize>,
    /// The props that change: the effect, the prop and its value, none to take it out.
    pub sets: Vec<(usize, String, Option<EffectValue>)>,
    /// The effects written as another component; their props change by `sets` alone.
    pub kinds: Vec<(usize, String)>,
}

impl EffectChange {
    /// Whether it changes nothing.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty() && self.sets.is_empty() && self.kinds.is_empty()
    }

    /// Where the effect at `place` stands once the change is made.
    pub fn place_after(&self, place: usize) -> usize {
        let at = self.order.iter().position(|was| *was == place);
        at.unwrap_or(place)
    }

    /// Makes `other` as well, a change of other effects of the same slide: each puts its own
    /// effects in the places they stood at among themselves.
    pub fn join(&mut self, other: Self) {
        self.sets.extend(other.sets);
        self.kinds.extend(other.kinds);
        if self.order.is_empty() {
            self.order = other.order;
            return;
        }
        for (at, (own, place)) in self.order.iter_mut().zip(other.order).enumerate() {
            if place != at {
                *own = place;
            }
        }
    }
}

/// Makes `change` of the effects the slide element starting at `slide` writes, as one patch.
///
/// # Errors
///
/// An order that does not name each effect once, an effect that is not there, a prop the source
/// computes, a prop of an effect kept as imported other than its start and its trigger, and
/// another component for a kept effect or one that is not an effect component.
pub fn change_effects(
    path: &str,
    source: &str,
    slide: &Source,
    change: &EffectChange,
) -> Result<Vec<Patch>, EditError> {
    let written = Written::required(path, source, slide)?;
    let effects = &written.animate.effects;
    let named: BTreeSet<usize> = change.order.iter().copied().collect();
    if !change.order.is_empty()
        && (change.order.len() != effects.len() || !named.into_iter().eq(0..effects.len()))
    {
        return fail(format!(
            "{path}: the new order does not name each of the {} effects once",
            effects.len()
        ));
    }
    let mut own: Vec<Vec<Patch>> = vec![Vec::new(); effects.len()];
    for (index, name, value) in &change.sets {
        let patch = prop_patch(path, source, &written, *index, name, value.as_ref())?;
        own[*index].extend(patch);
    }
    for (index, component) in &change.kinds {
        own[*index].extend(kind_patches(path, source, &written, *index, component)?);
    }
    let stay = staying(&change.order);
    let stays = |index: &usize| change.order.is_empty() || stay.contains(index);
    let mut patches: Vec<Patch> = Vec::new();
    for (index, sets) in own.iter().enumerate() {
        let range = &effects[index].range;
        match stays(&index) {
            true => patches.extend(sets.iter().cloned()),
            false => patches.push(Patch::new(path, whole_lines(source, range), "")),
        }
    }
    // The ones that leave, after the effect that stays before their new place, or before the
    // first one that stays.
    let mut after: Option<usize> = None;
    let mut arriving: Vec<(Option<usize>, Vec<usize>)> = Vec::new();
    for index in &change.order {
        if stays(index) {
            after = Some(*index);
            continue;
        }
        match arriving.last_mut() {
            Some((place, moved)) if *place == after => moved.push(*index),
            _ => arriving.push((after, vec![*index])),
        }
    }
    let first = change.order.iter().find(|index| stays(index));
    for (after, moved) in arriving {
        let Some(beside) = after.or(first.copied()) else {
            continue;
        };
        let range = &effects[beside].range;
        let lines = whole_lines(source, range);
        let alone = lines != *range;
        let indent = &source[line_start(source, range.start)..];
        let indent = &indent[..indent.len() - indent.trim_start_matches([' ', '\t']).len()];
        let text: String = moved
            .iter()
            .map(|index| {
                let text = reindent(&taken(source, &effects[*index].range, &own[*index]), indent);
                match alone {
                    true => format!("{indent}{text}\n"),
                    false => text,
                }
            })
            .collect();
        let at = match after {
            Some(_) => lines.end,
            None => lines.start,
        };
        patches.push(Patch::insert(path, at, text));
    }
    let mut edited = apply(source, &patches);
    for (_, component) in &change.kinds {
        let import = import_name(
            path,
            &edited,
            component,
            RUNTIME_SOURCE,
            &is_component_source,
        )?;
        if let Some(import) = import {
            edited = apply(&edited, &[import]);
        }
    }
    Ok(diff(path, source, &edited))
}

/// The patches that write effect `index` as `component`: its name where it opens, and where it
/// closes in a tag of its own.
fn kind_patches(
    path: &str,
    source: &str,
    written: &Written,
    index: usize,
    component: &str,
) -> Result<Vec<Patch>, EditError> {
    let effect = effect_at(path, &written.animate, index)?;
    if effect.component == KEPT {
        return fail(format!(
            "{path}: effect {index} is kept as imported and takes no other component"
        ));
    }
    if !effect_presets().any(|preset| preset.name == component) {
        return fail(format!("{component} is not an effect component"));
    }
    let opens = written.element(index).name_range.clone();
    let text = &source[effect.range.clone()];
    let closes = (!text.ends_with("/>"))
        .then(|| text.rfind("</"))
        .flatten()
        .map(|at| effect.range.start + at + 2)
        .map(|at| at..at + effect.component.len());
    let names = [Some(opens), closes].into_iter().flatten();
    Ok(names.map(|at| Patch::new(path, at, component)).collect())
}

/// The byte where the line holding `at` starts.
fn line_start(source: &str, at: usize) -> usize {
    source[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// The effect at `range` with the patches `own` of its props made, its lines after the first as
/// [`reindent`] takes them.
fn taken(source: &str, range: &Range<usize>, own: &[Patch]) -> String {
    let line = line_start(source, range.start);
    let inside: Vec<Patch> = own
        .iter()
        .map(|p| Patch::new(&p.file, p.range.start - line..p.range.end - line, &p.text))
        .collect();
    let edited = apply(&source[line..range.end], &inside);
    let whole = range.start - line..edited.len();
    lifted(&edited, &whole)
}

/// The effects that stay in place while the others are moved into `order`: the longest run of
/// them that already stands in it.
fn staying(order: &[usize]) -> BTreeSet<usize> {
    // Of the runs of each length found so far, where in `order` the one with the least last
    // effect ends, and what stands before each effect in its run.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; order.len()];
    for (at, effect) in order.iter().enumerate() {
        let length = ends.partition_point(|end| order[*end] < *effect);
        before[at] = length.checked_sub(1).map(|shorter| ends[shorter]);
        match ends.get_mut(length) {
            Some(end) => *end = at,
            None => ends.push(at),
        }
    }
    let mut stay = BTreeSet::new();
    let mut at = ends.last().copied();
    while let Some(here) = at {
        stay.insert(order[here]);
        at = before[here];
    }
    stay
}

/// The patch that writes prop `name` of effect `index` as `value`, or takes it out for none;
/// none when it is not written and stays so.
fn prop_patch(
    path: &str,
    source: &str,
    written: &Written,
    index: usize,
    name: &str,
    value: Option<&EffectValue>,
) -> Result<Option<Patch>, EditError> {
    let effect = effect_at(path, &written.animate, index)?;
    // A kept effect's time node is written as imported.
    if effect.component == KEPT && !KEPT_EDITS.contains(&name) {
        return fail(format!(
            "{path}: effect {index} is kept as imported; only its order, start and trigger change"
        ));
    }
    let e = written.element(index);
    Ok(Some(match (e.attribute(name), value) {
        (Some(a), _) if matches!(&a.value, Some(Value::Computed(_))) => {
            return fail(format!(
                "{path}: `{name}` is computed, not written on the effect"
            ));
        }
        (Some(a), Some(v)) => Patch::new(path, a.range.clone(), v.attribute(name)),
        (Some(a), None) => {
            let before = source[..a.range.start].trim_end_matches([' ', '\t', '\r', '\n']);
            Patch::new(path, before.len()..a.range.end, "")
        }
        (None, Some(v)) => {
            let at = e
                .attributes
                .last()
                .map_or(e.name_range.end, |a| a.range.end);
            Patch::insert(path, at, format!(" {}", v.attribute(name)))
        }
        (None, None) => return Ok(None),
    }))
}
