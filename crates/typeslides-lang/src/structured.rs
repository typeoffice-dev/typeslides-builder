//! A slide an agent returned as a node tree under `catalog/slide.schema.json`, printed as
//! the TSX module that writes it (`docs/design/agent-authoring.md`, structured output).

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use typecore_registry::{Child, Node, Prop};

use typecore_lang::QueryError;

fn invalid(at: &str, what: &str) -> QueryError {
    QueryError::Structured {
        message: format!("{at}: {what}"),
    }
}

/// A `{ value, unit }` object as the length text it stands for (`"2.5cm"`).
fn unit_text(fields: &Map<String, Value>) -> Option<String> {
    if fields.len() != 2 {
        return None;
    }
    let value = fields.get("value")?.as_f64()?;
    let unit = fields.get("unit")?.as_str()?;
    value.is_finite().then(|| format!("{value}{unit}"))
}

pub(crate) fn prop(value: &Value, at: &str) -> Result<Prop, QueryError> {
    Ok(match value {
        Value::Null => Prop::Null,
        Value::Bool(b) => Prop::Bool(*b),
        Value::Number(n) => Prop::Number(
            n.as_f64()
                .ok_or_else(|| invalid(at, "a number out of range"))?,
        ),
        Value::String(s) => Prop::String(s.clone()),
        Value::Array(items) => Prop::List(
            items
                .iter()
                .enumerate()
                .map(|(i, v)| prop(v, &format!("{at}[{i}]")))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(fields) => match unit_text(fields) {
            Some(text) => Prop::String(text),
            None => Prop::Object(
                fields
                    .iter()
                    .map(|(k, v)| Ok((k.clone(), prop(v, &format!("{at}.{k}"))?)))
                    .collect::<Result<BTreeMap<_, _>, QueryError>>()?,
            ),
        },
    })
}

/// The component tree a structured node stands for.
fn node(value: &Value, at: &str) -> Result<Node, QueryError> {
    let fields = value
        .as_object()
        .ok_or_else(|| invalid(at, "a node is an object"))?;
    let component = fields
        .get("component")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(at, "a node names its component"))?;
    let at = format!("{at}/{component}");
    let mut out = Node::new(component);
    for (name, value) in fields {
        match name.as_str() {
            "component" => {}
            "key" => {
                out.key = Some(
                    value
                        .as_str()
                        .ok_or_else(|| invalid(&at, "a key is a string"))?
                        .to_string(),
                );
            }
            "props" => {
                let props = value
                    .as_object()
                    .ok_or_else(|| invalid(&at, "props are an object"))?;
                for (k, v) in props {
                    out.props.insert(k.clone(), prop(v, &format!("{at}.{k}"))?);
                }
            }
            "children" => {
                let children = value
                    .as_array()
                    .ok_or_else(|| invalid(&at, "children are a list"))?;
                for (i, child) in children.iter().enumerate() {
                    out.children.push(match child {
                        Value::String(text) => Child::Text(text.clone()),
                        other => Child::from(node(other, &format!("{at}[{i}]"))?),
                    });
                }
            }
            other => return Err(invalid(&at, &format!("a node has no field `{other}`"))),
        }
    }
    Ok(out)
}

/// The slide module that writes `tree`, a slide under `catalog/slide.schema.json`: its
/// path in the deck folder (`slides/<key>.tsx`) and its TSX, printed as an imported deck's
/// slide modules are ([`typeslides_author::print_deck`]).
pub fn print_structured_slide(tree: &Value) -> Result<(String, String), QueryError> {
    let slide = node(tree, "")?;
    if slide.component != "Slide" {
        return Err(invalid("", "the root is a Slide"));
    }
    let deck = Node::new("Presentation").child(slide);
    let mut files = typeslides_author::print_deck(&deck);
    files.remove("deck.tsx");
    files
        .into_iter()
        .next()
        .ok_or_else(|| invalid("", "the slide printed no module"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_value_with_a_unit_is_written_as_its_text_and_other_objects_stay() {
        let p = prop(
            &json!({ "x": { "value": 2.5, "unit": "cm" }, "fill": { "scheme": "accent1" } }),
            "",
        )
        .expect("a prop");
        let Prop::Object(fields) = p else {
            panic!("an object");
        };
        assert_eq!(fields["x"], Prop::String("2.5cm".into()));
        assert!(matches!(fields["fill"], Prop::Object(_)));
    }

    #[test]
    fn a_node_with_a_field_the_schema_has_not_is_refused() {
        assert!(node(&json!({ "component": "Slide", "colour": 1 }), "").is_err());
        assert!(node(&json!({ "key": "a" }), "").is_err());
    }
}
