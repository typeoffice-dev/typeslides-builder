//! The literal colors of a deck written as a color of its theme, which a kit's theme then
//! carries (`docs/design/component-model.md`, 「키트」).

use std::collections::{BTreeMap, BTreeSet};

use typecore_color::SchemeColorKey;
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, Target, lower, node_at};
use typecore_registry::{Node, Prop};
use typeslides_author::print_value;
use typeslides_doc::{SourceEdit, hex_colors};

use super::KitApplyPlan;
use crate::ast::SLIDES_LANG;

/// The edits that write the literal colors of `plan` as the theme color `color`, each where its
/// element's source states it, its transforms kept. An element a list makes writes its color
/// once.
pub(super) fn recolored(
    files: &Files,
    tree: &Node,
    plan: &KitApplyPlan,
    color: SchemeColorKey,
) -> Result<Vec<SourceEdit>, QueryError> {
    let taken_out = |element: &str, prop: &str| {
        let mut calls = plan.calls.iter().filter(|call| call.element == element);
        calls.any(|call| call.removed.iter().any(|removed| removed == prop))
    };
    let props: BTreeSet<(&str, &str)> = plan
        .colors
        .iter()
        .map(|c| (c.element.as_str(), c.prop.as_str()))
        .filter(|(element, prop)| !taken_out(element, prop))
        .collect();
    let mut out: Vec<SourceEdit> = Vec::new();
    for (element, prop) in props {
        let Some(value) = node_at(tree, element).and_then(|n| n.props.get(prop)) else {
            continue;
        };
        let mut found = Vec::new();
        literals(
            value,
            &mut vec![prop.to_owned()],
            color.as_str(),
            &mut found,
        );
        for (path, value) in found {
            let edit = AstEdit::SetValue {
                target: Target::Path {
                    element: element.to_owned(),
                },
                path,
                value: print_value(&value),
            };
            // A value the element's own source does not state is not this element's to change.
            let Ok(edits) = lower(&SLIDES_LANG, files, Some(tree), &[edit]) else {
                continue;
            };
            for edit in edits {
                if !out.contains(&edit) {
                    out.push(edit);
                }
            }
        }
    }
    Ok(out)
}

/// Each literal color `value`, which stands at `path`, states ([`hex_colors`]): where the color
/// stands and the theme color `color` in the form it is written in.
fn literals(value: &Prop, path: &mut Vec<String>, color: &str, out: &mut Vec<(Vec<String>, Prop)>) {
    let states = |value: &Prop| {
        let mut found = Vec::new();
        hex_colors(value, &mut found);
        !found.is_empty()
    };
    match value {
        Prop::String(_) if states(value) => {
            out.push((path.clone(), named("scheme", color, &BTreeMap::new(), "")));
        }
        Prop::Object(fields) => match (fields.get("rgb"), fields.get("srgbClr")) {
            // `{ rgb: "#1F4E79", lumMod: "75%" }`
            (Some(rgb), _) if states(rgb) => {
                out.push((path.clone(), named("scheme", color, fields, "rgb")));
            }
            // `{ srgbClr: { val: "1F4E79", lumMod: { val: "75%" } } }`
            (_, Some(Prop::Object(srgb))) if states(value) => {
                let mut whole = BTreeMap::new();
                whole.insert("schemeClr".into(), named("val", color, srgb, "val"));
                out.push((path.clone(), Prop::Object(whole)));
            }
            _ => {
                for (name, value) in fields {
                    path.push(name.clone());
                    literals(value, path, color, out);
                    path.pop();
                }
            }
        },
        Prop::List(items) => {
            for (at, value) in items.iter().enumerate() {
                path.push(at.to_string());
                literals(value, path, color, out);
                path.pop();
            }
        }
        _ => {}
    }
}

/// The theme color `color` under `name`, with the transforms `fields` states beside `literal`.
fn named(name: &str, color: &str, fields: &BTreeMap<String, Prop>, literal: &str) -> Prop {
    let mut out = BTreeMap::new();
    out.insert(name.into(), Prop::String(color.into()));
    for (field, value) in fields {
        if field != literal {
            out.insert(field.clone(), value.clone());
        }
    }
    Prop::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object<const N: usize>(fields: [(&str, Prop); N]) -> Prop {
        let owned = fields.map(|(name, value)| (name.to_owned(), value));
        Prop::Object(owned.into_iter().collect())
    }

    fn text(value: &str) -> Prop {
        Prop::String(value.to_owned())
    }

    fn written(value: &Prop) -> Vec<(String, String)> {
        let mut out = Vec::new();
        literals(value, &mut vec!["fill".to_owned()], "accent1", &mut out);
        let one = |(path, value): (Vec<String>, Prop)| (path.join("."), print_value(&value));
        out.into_iter().map(one).collect()
    }

    #[test]
    fn every_form_of_a_literal_color_becomes_the_theme_color_with_its_transforms() {
        let accent = print_value(&object([("scheme", text("accent1"))]));
        assert_eq!(written(&text("#1f4e79")), [("fill".into(), accent.clone())]);
        let darker = object([("rgb", text("#1F4E79")), ("lumMod", text("75%"))]);
        let expected = object([("scheme", text("accent1")), ("lumMod", text("75%"))]);
        assert_eq!(written(&darker), [("fill".into(), print_value(&expected))]);
        let stated = object([("srgbClr", object([("val", text("1F4E79"))]))]);
        let expected = object([("schemeClr", object([("val", text("accent1"))]))]);
        assert_eq!(written(&stated), [("fill".into(), print_value(&expected))]);
        let stops = object([(
            "gradient",
            Prop::List(vec![text("#1F4E79"), object([("scheme", text("accent2"))])]),
        )]);
        assert_eq!(written(&stops), [("fill.gradient.0".into(), accent)]);
    }

    #[test]
    fn a_value_that_states_no_literal_color_is_left() {
        assert_eq!(written(&text("none")), []);
        assert_eq!(written(&object([("scheme", text("accent2"))])), []);
    }
}
