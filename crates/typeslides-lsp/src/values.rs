//! The values a deck gives a prop at a completion position: slide layout ids, a
//! placeholder's `type` and `idx`, keys, theme colors and fonts, from the last build's deck
//! context.

use std::collections::BTreeMap;
use std::ops::Range;

use lsp_types::{CompletionItem, CompletionItemKind, CompletionTextEdit, TextEdit};
use typecore_author::{Literal, LiteralRange, StructureIndex, Tag, Value};
use typeslides_registry::Registry;
use typeslides_registry::meta::{DeckValues, PropSource};

use crate::Slides;
use crate::slides::said;
use typecore_lsp::LineIndex;
use typecore_lsp::{Deck, ProductCompletion, attribute_text, component_of};
use typecore_model::language::Language;

/// The values the deck gives the prop whose value holds `offset`, where its record names
/// where they come from.
#[allow(clippy::too_many_arguments)]
pub(crate) fn deck_values(
    deck: &mut Deck<Slides>,
    product: &Slides,
    path: &str,
    index: &StructureIndex,
    text: &str,
    lines: &LineIndex,
    offset: usize,
    language: Language,
) -> Option<Vec<CompletionItem>> {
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
    let component = component_of(deck, path, index, element, product).ok()?;
    let source = if key.as_deref() == Some("scheme") {
        Some(DeckValues::ThemeColor)
    } else if key.is_none() {
        prop_values(&product.registry, &component, &attribute.name)
    } else {
        None
    }?;
    let snapshot = deck.good()?;
    let context = snapshot.context.as_ref()?;
    let quoted = matches!(literal.value, Literal::String(_));
    let replace = if quoted {
        lines.range(
            text,
            literal.range.start + 1
                ..literal
                    .range
                    .end
                    .saturating_sub(1)
                    .max(literal.range.start + 1),
        )
    } else {
        lines.range(text, literal.range.clone())
    };
    let slide_layout =
        || enclosing_slide(index, element).and_then(|s| attribute_text(index, s, "layout"));
    let values: Vec<(String, String)> = match source {
        DeckValues::LayoutId => context
            .masters
            .iter()
            .flat_map(|m| &m.layouts)
            .map(|l| (l.id.clone(), l.name.clone().unwrap_or_default()))
            .collect(),
        DeckValues::PlaceholderType | DeckValues::PlaceholderIdx => {
            let layout = slide_layout()?;
            let placeholders = context
                .masters
                .iter()
                .flat_map(|m| &m.layouts)
                .find(|l| l.id == layout)?
                .placeholders
                .iter();
            if source == DeckValues::PlaceholderType {
                placeholders
                    .map(|p| (p.kind.clone(), p.name.clone().unwrap_or_default()))
                    .collect::<BTreeMap<_, _>>()
                    .into_iter()
                    .collect()
            } else {
                placeholders
                    .filter_map(|p| {
                        Some((
                            p.idx?.to_string(),
                            format!("{} {}", p.kind, p.name.clone().unwrap_or_default()),
                        ))
                    })
                    .collect()
            }
        }
        DeckValues::ShapeKey => {
            let slide =
                enclosing_slide(index, element).and_then(|s| attribute_text(index, s, "key"))?;
            snapshot
                .layout
                .as_ref()?
                .slides
                .iter()
                .find(|s| s.key == slide)?
                .elements
                .iter()
                .filter_map(|e| Some((e.key.clone()?, e.component.clone().unwrap_or_default())))
                .collect()
        }
        DeckValues::SlideKey => context
            .slides
            .iter()
            .map(|s| (s.key.clone(), s.title.clone().unwrap_or_default()))
            .collect(),
        DeckValues::ThemeColor => context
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
            let theme = &context.masters.first()?.theme;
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
    Some(
        values
            .into_iter()
            .enumerate()
            .map(|(i, (value, detail))| CompletionItem {
                label: value.clone(),
                kind: Some(CompletionItemKind::VALUE),
                detail: (!detail.is_empty()).then_some(detail),
                sort_text: Some(format!("{i:04}")),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(replace, value))),
                ..CompletionItem::default()
            })
            .collect(),
    )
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
    complete: |c| {
        deck_values(
            c.deck, c.product, c.path, c.index, c.text, c.lines, c.offset, c.language,
        )
    },
};
