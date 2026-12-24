//! The effects a slide's `Animate` writes, read from the slide's source.

use std::collections::BTreeMap;
use std::ops::Range;

use typecore_author::edit::{EditError, fail};
use typecore_author::{ChildPart, ElementRanges, Literal, Value, element_at, position};
use typecore_registry::Source;
use typeslides_registry::effect_presets;

use super::copy::EffectCopy;
use super::value::EffectValue;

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
    /// What writes it again for another shape; none for a kept effect, whose time node names its
    /// own shape, and for one with a prop the source computes.
    pub copy: Option<EffectCopy>,
}

impl EffectSource {
    /// The key of the shape whose click starts it, `None` in the slide's own order.
    pub fn trigger(&self) -> Option<&str> {
        match self.props.get("trigger") {
            Some(Some(EffectValue::Text(key))) => Some(key),
            _ => None,
        }
    }
}

/// The child of `Animate` that holds an imported effect no effect component writes: its
/// order, its start and the shape that triggers it may change, nothing else of it.
pub const KEPT: &str = "Kept";

/// The `Animate` element of a slide and its effects in the order written.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimateSource {
    pub range: Range<usize>,
    pub effects: Vec<EffectSource>,
}

pub(super) fn element(path: &str, source: &str, offset: usize) -> Result<ElementRanges, EditError> {
    let (line, column) = position(source, offset);
    let at = Source {
        file: path.to_string(),
        line,
        column,
        end_line: line,
        end_column: column,
    };
    match element_at(path, source, &at) {
        Ok(Some(e)) => Ok(e),
        Ok(None) => fail(format!("{path}: no element starts at byte {offset}")),
        Err(d) => fail(
            d.first()
                .map_or_else(|| format!("{path} does not parse"), ToString::to_string),
        ),
    }
}

pub(super) fn slide_element(
    path: &str,
    source: &str,
    slide: &Source,
) -> Result<ElementRanges, EditError> {
    match element_at(path, source, slide) {
        Ok(Some(e)) => Ok(e),
        Ok(None) => fail(format!("{slide}: no slide element starts here")),
        Err(d) => fail(
            d.first()
                .map_or_else(|| format!("{path} does not parse"), ToString::to_string),
        ),
    }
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
    let slide = slide_element(path, source, slide)?;
    let animate = slide.parts.iter().find_map(|p| match p {
        ChildPart::Element(r) if source[r.clone()].starts_with("<Animate") => Some(r.start),
        _ => None,
    });
    let Some(start) = animate else {
        return Ok(None);
    };
    let animate = element(path, source, start)?;
    let mut effects = Vec::new();
    for part in &animate.parts {
        match part {
            ChildPart::Text(t) if matches!(&t.value, Literal::String(s) if s.trim().is_empty()) => {
            }
            ChildPart::Element(r) => {
                let e = element(path, source, r.start)?;
                if e.name != KEPT && !effect_presets().any(|p| p.name == e.name) {
                    return fail(format!("{path}: Animate holds {}, not an effect", e.name));
                }
                let start = match e.attribute("start") {
                    None => Some("onClick".to_string()),
                    Some(a) => string_of(a.value.as_ref()),
                };
                effects.push(EffectSource {
                    range: e.range.clone(),
                    component: e.name.clone(),
                    target: string_of(e.value_at(&["target"])),
                    start,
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
                    copy: EffectCopy::of(source, &e),
                });
            }
            _ => {
                return fail(format!(
                    "{path}: Animate holds a child that is not an effect"
                ));
            }
        }
    }
    Ok(Some(AnimateSource {
        range: animate.range,
        effects,
    }))
}
