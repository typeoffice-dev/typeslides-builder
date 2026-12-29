//! The texts of a component's props that name a slide or a shape by its key: what is written anew
//! with a key that changes.

use std::borrow::Cow;
use std::collections::BTreeMap;

use typecore_registry::units::number;
use typecore_registry::{Node, Prop};
use typeslides_model::references::SHAPE_REFERENCES;

use crate::Registry;

/// What a link to a slide writes before the slide's key.
pub const SLIDE_LINK: &str = "slide:";

/// A text by which a prop names a slide or a shape.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyName<'n> {
    pub prop: &'n str,
    /// The entries of the prop's value the text stands in, the outermost first. An item of a list
    /// stands where the list does.
    pub entries: Vec<&'n str>,
    /// The key of what it names.
    pub key: String,
    /// The text: the key, or a link to the slide.
    pub text: String,
}

/// The texts by which `node` names a slide, each with how often it stands there: the keys that a
/// `SlideRef` and a `CustomShow` take, and every link to a slide.
pub fn slides_named(node: &Node) -> BTreeMap<KeyName<'_>, usize> {
    named(node, |way, text| match (node.component.as_str(), way) {
        ("SlideRef", ["to"]) | ("CustomShow", ["slides"]) => Some(text),
        _ => text.strip_prefix(SLIDE_LINK),
    })
}

/// The texts by which `node` names a shape of the part it stands on, each with how often it stands
/// there: what an effect plays on and what starts it, the element an annotation stands at, the two
/// ends of a connector, the events of a recording, and every element of the schema that names a
/// shape.
pub fn shapes_named(node: &Node) -> BTreeMap<KeyName<'_>, usize> {
    named(node, |way, text| {
        let names = match way {
            ["target" | "trigger" | "anchor"]
            | ["trigger", "media"]
            | ["from" | "to", "shape"]
            | ["events", "target"] => true,
            [.., element, attribute] => SHAPE_REFERENCES.iter().any(|(of, names)| {
                names == attribute && of.split_once(':').is_some_and(|(_, name)| name == *element)
            }),
            [attribute] => {
                let registry = Registry::shared();
                let ct = registry.ct_of(&node.component);
                ct.is_some_and(|ct| registry.is_shape_reference(ct, attribute))
            }
            [] => false,
        };
        names.then_some(text)
    })
}

/// The texts of `node`'s props for which `key_of`, given the prop with the entries of its value on
/// the way to the text and the text, answers the key it names.
fn named<'n>(
    node: &'n Node,
    key_of: impl for<'t> Fn(&[&str], &'t str) -> Option<&'t str>,
) -> BTreeMap<KeyName<'n>, usize> {
    let mut out = BTreeMap::new();
    for (prop, value) in &node.props {
        texts(value, &mut vec![prop], &mut |way, text| {
            if let Some(key) = key_of(way, &text) {
                let name = KeyName {
                    prop,
                    entries: way[1..].to_vec(),
                    key: key.to_string(),
                    text: text.to_string(),
                };
                *out.entry(name).or_insert(0) += 1;
            }
        });
    }
    out
}

/// Gives `each` every text `value` holds, a number as its text, with the way to it.
fn texts<'v>(
    value: &'v Prop,
    way: &mut Vec<&'v str>,
    each: &mut impl FnMut(&[&'v str], Cow<'v, str>),
) {
    match value {
        Prop::String(text) => each(way, Cow::Borrowed(text)),
        Prop::Number(n) => each(way, Cow::Owned(number(*n))),
        Prop::List(items) => items.iter().for_each(|item| texts(item, way, each)),
        Prop::Object(entries) => {
            for (name, entry) in entries {
                way.push(name);
                texts(entry, way, each);
                way.pop();
            }
        }
        Prop::Null | Prop::Bool(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use typecore_registry::node::object;

    use super::*;

    /// The names of `found` as `prop.entry = text`, each as often as it stands there.
    fn told(found: BTreeMap<KeyName<'_>, usize>) -> Vec<String> {
        let told = found.into_iter().flat_map(|(name, times)| {
            let way: Vec<&str> = [name.prop].into_iter().chain(name.entries).collect();
            vec![format!("{} = {} ({})", way.join("."), name.text, name.key); times]
        });
        told.collect()
    }

    fn list(items: &[&str]) -> Prop {
        Prop::List(items.iter().map(|item| Prop::from(*item)).collect())
    }

    #[test]
    fn a_slide_is_named_by_links_to_it_and_by_what_takes_keys() {
        let shape = Node::new("Shape")
            .prop("name", "plan".into())
            .prop("href", "slide:plan".into())
            .prop(
                "hyperlink",
                object([("to", "slide:end".into()), ("tooltip", "plan".into())]),
            );
        assert_eq!(
            told(slides_named(&shape)),
            ["href = slide:plan (plan)", "hyperlink.to = slide:end (end)"]
        );
        let show = Node::new("CustomShow")
            .prop("name", "plan".into())
            .prop("slides", list(&["plan", "end", "plan"]));
        assert_eq!(
            told(slides_named(&show)),
            [
                "slides = end (end)",
                "slides = plan (plan)",
                "slides = plan (plan)"
            ]
        );
        let reference = Node::new("SlideRef").prop("to", "plan".into());
        assert_eq!(told(slides_named(&reference)), ["to = plan (plan)"]);
    }

    #[test]
    fn a_shape_is_named_by_effects_connectors_and_the_elements_of_the_schema() {
        let effect = Node::new("Fade")
            .prop("target", "box".into())
            .prop("start", "onClick".into())
            .prop(
                "trigger",
                object([("media", "clip".into()), ("bookmark", "box".into())]),
            );
        assert_eq!(
            told(shapes_named(&effect)),
            ["target = box (box)", "trigger.media = clip (clip)"]
        );
        let end = |key: &str| object([("shape", key.into()), ("site", Prop::Number(1.0))]);
        let connector = Node::new("Connector")
            .prop("from", end("a"))
            .prop("to", end("b"));
        assert_eq!(
            told(shapes_named(&connector)),
            ["from.shape = a (a)", "to.shape = b (b)"]
        );
        let target = object([("spTgt", object([("spid", Prop::Number(7.0))]))]);
        let slide = Node::new("Slide").prop("timing", object([("tgtEl", target)]));
        assert_eq!(
            told(shapes_named(&slide)),
            ["timing.tgtEl.spTgt.spid = 7 (7)"]
        );
        assert_eq!(told(shapes_named(&Node::new("Shape"))), [""; 0]);
    }
}
