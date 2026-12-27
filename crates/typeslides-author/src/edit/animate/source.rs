//! The effects a slide's `Animate` writes, read from the slide's source.

use std::collections::BTreeMap;
use std::ops::Range;

use typecore_author::edit::{EditError, fail};
use typecore_author::{ChildPart, ElementRanges, IndexedModule, Literal, Value};
use typecore_registry::Source;
use typeslides_registry::effect_presets;

use super::value::EffectValue;
use crate::presentation;

/// An effect as written in the slide's source.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectSource {
    pub range: Range<usize>,
    /// The effect component (`FlyIn`).
    pub component: String,
    /// The shape key it targets, when written as a literal.
    pub target: Option<String>,
    /// How it starts, `onClick` when `start` is not written; none when `start` is computed.
    pub start: Option<String>,
    /// The delay in seconds, 0 when not written; none when computed.
    pub delay: Option<f64>,
    /// The duration in seconds when written as a literal.
    pub duration: Option<f64>,
    /// The side written as `from`, when a literal.
    pub from: Option<String>,
    /// Every prop it writes: the value of a literal, none for a computed one.
    pub props: BTreeMap<String, Option<EffectValue>>,
    /// Whether it takes props from elsewhere with a spread, which `props` does not hold.
    pub spread: bool,
}

impl EffectSource {
    /// What starts it as written, the key of a shape that is clicked or a bookmark of a media;
    /// `None` in the slide's own order and where it is computed.
    pub fn trigger(&self) -> Option<&EffectValue> {
        self.props.get("trigger")?.as_ref()
    }
}

/// The child of `Animate` that holds an imported effect no effect component writes: its
/// order, its start and its trigger may change, nothing else of it.
pub const KEPT: &str = "Kept";

/// The `Animate` element of a slide and its effects in the order written.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimateSource {
    pub range: Range<usize>,
    pub effects: Vec<EffectSource>,
}

/// The child of a slide that writes its effects.
const ANIMATE: &str = "Animate";

/// The `Animate` of a slide with the elements its module holds, read with one parse of the
/// module.
pub(super) struct Written {
    module: IndexedModule,
    pub(super) animate: AnimateSource,
    /// The element each effect is written as.
    elements: Vec<usize>,
}

impl Written {
    /// The `Animate` written directly in the slide element starting at `slide`; none when the
    /// slide writes none there.
    pub(super) fn read(
        path: &str,
        source: &str,
        slide: &Source,
    ) -> Result<Option<Self>, EditError> {
        let module = module_of(path, source)?;
        Ok(effects_of(&module, slide)?.map(|(animate, elements)| Self {
            module,
            animate,
            elements,
        }))
    }

    /// The `Animate` of a slide that has to write one.
    pub(super) fn required(path: &str, source: &str, slide: &Source) -> Result<Self, EditError> {
        Self::read(path, source, slide)?
            .map_or_else(|| fail(format!("{path}: the slide writes no Animate")), Ok)
    }

    /// The element effect `index` is written as.
    pub(super) fn element(&self, index: usize) -> &ElementRanges {
        self.module.ranges(self.elements[index])
    }
}

/// The `Animate` written directly in the slide element of `module` starting at `slide`, with the
/// element each effect is written as; none when the slide writes none there.
fn effects_of(
    module: &IndexedModule,
    slide: &Source,
) -> Result<Option<(AnimateSource, Vec<usize>)>, EditError> {
    let path = &module.file;
    let children = &slide_element(module, slide)?.parts;
    let animate = children.iter().find_map(|part| match part {
        ChildPart::Element(r) => module
            .element_starting(r.start)
            .filter(|element| module.ranges(*element).name == ANIMATE),
        _ => None,
    });
    let Some(animate) = animate else {
        return Ok(None);
    };
    let animate = module.ranges(animate);
    let mut effects = Vec::new();
    let mut elements = Vec::new();
    for part in &animate.parts {
        let element = match part {
            ChildPart::Text(t) if matches!(&t.value, Literal::String(s) if s.trim().is_empty()) => {
                continue;
            }
            ChildPart::Element(r) => module.element_starting(r.start),
            _ => None,
        };
        let Some(element) = element else {
            return fail(format!(
                "{path}: Animate holds a child that is not an effect"
            ));
        };
        effects.push(effect(path, &module.text, module.ranges(element))?);
        elements.push(element);
    }
    let animate = AnimateSource {
        range: animate.range.clone(),
        effects,
    };
    Ok(Some((animate, elements)))
}

/// The module at `path` holding `source`, with the elements it writes.
pub(super) fn module_of(path: &str, source: &str) -> Result<IndexedModule, EditError> {
    IndexedModule::new(path, source.into(), presentation()).or_else(|d| {
        fail(
            d.first()
                .map_or_else(|| format!("{path} does not parse"), ToString::to_string),
        )
    })
}

/// The slide element of `module` that starts at `slide`.
pub(super) fn slide_element<'m>(
    module: &'m IndexedModule,
    slide: &Source,
) -> Result<&'m ElementRanges, EditError> {
    match module.element_at(slide) {
        Some(element) => Ok(module.ranges(element)),
        None => fail(format!("{slide}: no slide element starts here")),
    }
}

/// The effect the element `e` of `source` writes.
fn effect(path: &str, source: &str, e: &ElementRanges) -> Result<EffectSource, EditError> {
    if e.name != KEPT && !effect_presets().any(|p| p.name == e.name) {
        return fail(format!("{path}: Animate holds {}, not an effect", e.name));
    }
    Ok(EffectSource {
        range: e.range.clone(),
        component: e.name.clone(),
        target: string_of(e.value_at(&["target"])),
        start: match e.attribute("start") {
            None => Some("onClick".to_string()),
            Some(a) => string_of(a.value.as_ref()),
        },
        delay: match e.attribute("delay") {
            None => Some(0.0),
            Some(a) => number_of(a.value.as_ref()),
        },
        duration: number_of(e.value_at(&["duration"])),
        from: string_of(e.value_at(&["from"])),
        props: e
            .attributes
            .iter()
            .map(|a| (a.name.clone(), EffectValue::of(source, a.value.as_ref())))
            .collect(),
        spread: spreads(source, e),
    })
}

/// Whether the tag of `e` in `source` holds a spread: what stands between its attributes shows it,
/// since none of them is one.
fn spreads(source: &str, e: &ElementRanges) -> bool {
    let children = e.children.as_ref();
    let end = children.map_or(e.range.end, |children| children.start);
    let starts = e.attributes.iter().map(|a| a.range.start).chain([end]);
    let ends = [e.name_range.end].into_iter();
    let ends = ends.chain(e.attributes.iter().map(|a| a.range.end));
    ends.zip(starts)
        .any(|(from, to)| source[from..to].contains("..."))
}

fn number_of(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Literal(l) => match &l.value {
            Literal::Number(n) => Some(*n),
            _ => None,
        },
        _ => None,
    }
}

fn string_of(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Literal(l) => match &l.value {
            Literal::String(s) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The `Animate` element written directly in the slide element starting at `slide`, with its
/// effects. None when the slide writes none there. A child that is not an effect element
/// (computed, text) is refused: the effects are not all written where they can be edited.
pub fn animate_source(
    path: &str,
    source: &str,
    slide: &Source,
) -> Result<Option<AnimateSource>, EditError> {
    Ok(Written::read(path, source, slide)?.map(|written| written.animate))
}

/// [`animate_source`] of a module read already, whose index a build holds: nothing is parsed.
pub fn animate_source_in(
    module: &IndexedModule,
    slide: &Source,
) -> Result<Option<AnimateSource>, EditError> {
    Ok(effects_of(module, slide)?.map(|(animate, _)| animate))
}
