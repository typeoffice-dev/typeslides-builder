//! The values a deck gives a prop at a completion position: slide layout ids, a
//! placeholder's `type` and `idx`, keys, theme colors and fonts, from the last build's deck
//! context.

use std::collections::BTreeMap;
use std::ops::Range;

use lsp_types::CompletionItemKind;
use typecore_author::{Literal, LiteralRange, StructureIndex, Tag, Value};
use typecore_model::language::Language;
use typeslides_lang::{ElementReport, MasterInfo};
use typeslides_registry::Registry;
use typeslides_registry::meta::{DeckValues, PropSource};

use crate::Slides;
use crate::slides::said;
use typecore_lsp::{
    CompletionContext, CompletionEntry, Documents, ProductCompletion, attribute_text, component_of,
};

/// Which of the deck's values a prop takes: where they come from, with the slide layout or the
/// slide they are of where they are one's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValuesOf {
    pub source: DeckValues,
    /// The layout named by the slide around the element, for its placeholders.
    pub layout: Option<String>,
    /// The key of the slide around the element, for its shapes' keys.
    pub slide: Option<String>,
}

/// A prop value the deck decides, at a completion position: which values it takes, and the
/// bytes of the module the one chosen takes the place of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueAsked {
    pub of: ValuesOf,
    pub replace: Range<usize>,
}

/// What the values are listed from, of the deck's last build that built. A list reads what its
/// source is made of alone.
#[derive(Debug, Clone, Copy, Default)]
pub struct ValueFacts<'a> {
    pub masters: &'a [MasterInfo],
    /// The key and the title of every slide.
    pub slides: &'a [(String, Option<String>)],
    /// The elements of the slide the values are of.
    pub elements: &'a [ElementReport],
}

/// A value a deck gives a prop and what the list shows beside it, empty for nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckValue {
    pub value: String,
    pub detail: String,
}

/// The prop value of `index`, the module at `path`, that holds byte `offset`, where the prop's
/// record names where its values come from.
pub fn value_asked(
    documents: &mut Documents<Slides>,
    product: &Slides,
    path: &str,
    index: &StructureIndex,
    offset: usize,
) -> Option<ValueAsked> {
    let (element, attribute) = index.elements.iter().enumerate().find_map(|(i, e)| {
        e.ranges
            .attributes
            .iter()
            .find(|a| a.value.as_ref().is_some_and(|v| inside(&v.range(), offset)))
            .map(|a| (i, a))
    })?;
    let value = attribute.value.as_ref()?;
    // The innermost literal holding the offset, and the object key it stands under.
    let (literal, key) = literal_at(value, offset, None)?;
    let component = component_of(documents, path, index, element, product).ok()?;
    let source = if key.as_deref() == Some("scheme") {
        Some(DeckValues::ThemeColor)
    } else if key.is_none() {
        prop_values(&product.registry, &component, &attribute.name)
    } else {
        None
    }?;
    let quoted = matches!(literal.value, Literal::String(_));
    let replace = if quoted {
        literal.range.start + 1
            ..literal
                .range
                .end
                .saturating_sub(1)
                .max(literal.range.start + 1)
    } else {
        literal.range.clone()
    };
    let of_slide =
        |name| enclosing_slide(index, element).and_then(|s| attribute_text(index, s, name));
    let of = match source {
        DeckValues::PlaceholderType | DeckValues::PlaceholderIdx => ValuesOf {
            source,
            layout: Some(of_slide("layout")?),
            slide: None,
        },
        DeckValues::ShapeKey => ValuesOf {
            source,
            layout: None,
            slide: Some(of_slide("key")?),
        },
        DeckValues::LayoutId
        | DeckValues::SlideKey
        | DeckValues::ThemeColor
        | DeckValues::FontName => ValuesOf {
            source,
            layout: None,
            slide: None,
        },
    };
    Some(ValueAsked { of, replace })
}

/// The values `of` names, listed from `facts`, their details in `language`; none where the
/// deck has no such layout or no master.
pub fn values_of(
    of: &ValuesOf,
    facts: ValueFacts<'_>,
    language: Language,
) -> Option<Vec<DeckValue>> {
    let layouts = || facts.masters.iter().flat_map(|m| &m.layouts);
    let placeholders = || {
        let layout = of.layout.as_deref()?;
        Some(layouts().find(|l| l.id == layout)?.placeholders.iter())
    };
    let values: Vec<(String, String)> = match of.source {
        DeckValues::LayoutId => layouts()
            .map(|l| (l.id.clone(), l.name.clone().unwrap_or_default()))
            .collect(),
        DeckValues::PlaceholderType => placeholders()?
            .map(|p| (p.kind.clone(), p.name.clone().unwrap_or_default()))
            .collect::<BTreeMap<_, _>>()
            .into_iter()
            .collect(),
        DeckValues::PlaceholderIdx => placeholders()?
            .filter_map(|p| {
                Some((
                    p.idx?.to_string(),
                    format!("{} {}", p.kind, p.name.clone().unwrap_or_default()),
                ))
            })
            .collect(),
        DeckValues::ShapeKey => facts
            .elements
            .iter()
            .filter_map(|e| Some((e.key.clone()?, e.component.clone().unwrap_or_default())))
            .collect(),
        DeckValues::SlideKey => facts
            .slides
            .iter()
            .map(|(key, title)| (key.clone(), title.clone().unwrap_or_default()))
            .collect(),
        DeckValues::ThemeColor => facts
            .masters
            .first()?
            .theme
            .colors
            .iter()
            .map(|c| {
                (
                    c.slot.clone(),
                    c.hex.clone().map(|h| format!("#{h}")).unwrap_or_default(),
                )
            })
            .collect(),
        DeckValues::FontName => {
            let theme = &facts.masters.first()?.theme;
            let detail = |key| said(key, Vec::new()).text(language);
            let mut out = vec![
                ("+mj-lt".to_string(), detail("value-theme-heading-font")),
                ("+mn-lt".to_string(), detail("value-theme-body-font")),
                (
                    "+mj-ea".to_string(),
                    detail("value-theme-heading-font-east-asian"),
                ),
                (
                    "+mn-ea".to_string(),
                    detail("value-theme-body-font-east-asian"),
                ),
            ];
            out.extend(
                theme
                    .heading_fonts
                    .iter()
                    .chain(&theme.body_fonts)
                    .map(|f| {
                        (
                            f.typeface.clone(),
                            said("value-script-font", vec![("script", f.script.clone())])
                                .text(language),
                        )
                    }),
            );
            out.dedup();
            out
        }
    };
    let listed = |(value, detail)| DeckValue { value, detail };
    Some(values.into_iter().map(listed).collect())
}

/// The completions that write each of `values` over the bytes `replace`, in their order.
pub fn value_entries(values: Vec<DeckValue>, replace: &Range<usize>) -> Vec<CompletionEntry> {
    values
        .into_iter()
        .enumerate()
        .map(|(i, DeckValue { value, detail })| CompletionEntry {
            label: value.clone(),
            kind: CompletionItemKind::VALUE,
            detail: (!detail.is_empty()).then_some(detail),
            sort_text: format!("{i:04}"),
            filter_text: None,
            replace: replace.clone(),
            text: value,
            snippet: false,
            also: Vec::new(),
        })
        .collect()
}

/// The values the deck gives the prop whose value holds the position asked about, from the
/// layout report and the context of the last build that built.
fn deck_values(c: CompletionContext<'_, Slides>) -> Option<Vec<CompletionEntry>> {
    let asked = value_asked(c.documents, c.product, c.path, c.index, c.offset)?;
    let snapshot = c.documents.good()?;
    let context = snapshot.context.as_ref()?;
    let slides: Vec<(String, Option<String>)> = match asked.of.source {
        DeckValues::SlideKey => context
            .slides
            .iter()
            .map(|s| (s.key.clone(), s.title.clone()))
            .collect(),
        _ => Vec::new(),
    };
    let elements = match &asked.of.slide {
        Some(key) => {
            let slides = &snapshot.layout.as_ref()?.slides;
            &slides.iter().find(|s| s.key == *key)?.elements[..]
        }
        None => &[],
    };
    let facts = ValueFacts {
        masters: &context.masters,
        slides: &slides,
        elements,
    };
    let values = values_of(&asked.of, facts, c.language)?;
    Some(value_entries(values, &asked.replace))
}

fn inside(range: &Range<usize>, offset: usize) -> bool {
    range.start < offset && offset <= range.end
}

/// The literal of `value` holding `offset`, and the object key it is the value of.
fn literal_at(
    value: &Value,
    offset: usize,
    key: Option<String>,
) -> Option<(LiteralRange, Option<String>)> {
    match value {
        Value::Literal(l) if inside(&l.range, offset) => Some((l.clone(), key)),
        Value::Object { entries, .. } => entries
            .iter()
            .find_map(|(k, v)| literal_at(v, offset, Some(k.clone()))),
        Value::Array { items, .. } => items.iter().find_map(|v| literal_at(v, offset, None)),
        _ => None,
    }
}

/// Where a component's prop takes its values from in the deck.
fn prop_values(registry: &Registry, component: &str, prop: &str) -> Option<DeckValues> {
    let meta = registry.meta(component)?;
    let declared = match meta.props {
        PropSource::Declared(list) | PropSource::DeclaredOver { declared: list, .. } => list,
        PropSource::Schema(_) => return None,
    };
    declared.iter().find(|p| p.name == prop)?.deck_values
}

/// The `Slide` element around `element`.
pub(crate) fn enclosing_slide(index: &StructureIndex, element: usize) -> Option<usize> {
    let mut at = Some(element);
    while let Some(i) = at {
        if index.elements[i].tag == Tag::Runtime("Slide".to_string()) {
            return Some(i);
        }
        at = index.elements[i].parent;
    }
    None
}

/// A presentation's: slide layout ids, a placeholder's `type` and `idx`, and the other values
/// a deck gives a prop.
pub const PRESENTATION_COMPLETION: ProductCompletion<Slides> = ProductCompletion {
    complete: deck_values,
};
