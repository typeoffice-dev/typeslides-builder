//! What a slide writes that names a shape of it by its key, written so that the slide still
//! builds once shapes leave it: an effect of `Animate` with its target and the shape whose click
//! starts it, and the two ends of a connector (`docs/design/components.md`, 「효과 컴포넌트」).

use std::collections::BTreeSet;

use typecore_lang::ast::{AstEdit, Target};
use typecore_registry::{Child, Node, Prop};

const ANIMATE: &str = "Animate";
const CONNECTOR: &str = "Connector";
const TARGET: &str = "target";
const TRIGGER: &str = "trigger";
/// The ends of a connector, each an object that names its shape under [`SHAPE`].
const ENDS: [&str; 2] = ["from", "to"];
const SHAPE: &str = "shape";
/// What names the media of a bookmark that starts an effect.
const MEDIA: &str = "media";
/// What names the shape in the time node of an effect kept as imported.
const SHAPE_ID: &str = "spid";

fn elements(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

/// The keys of `node` and of what stands in it.
pub(crate) fn keys_in(node: &Node) -> BTreeSet<&str> {
    let mut keys: BTreeSet<&str> = node.key.as_deref().into_iter().collect();
    keys.extend(elements(node).flat_map(keys_in));
    keys
}

fn is_one(value: Option<&Prop>, keys: &BTreeSet<&str>) -> bool {
    matches!(value, Some(Prop::String(key)) if keys.contains(key.as_str()))
}

/// Whether `value`, what starts an effect, is a shape of `keys` or a bookmark of one.
fn started_by(value: Option<&Prop>, keys: &BTreeSet<&str>) -> bool {
    is_one(value, keys)
        || matches!(value, Some(Prop::Object(bookmark)) if is_one(bookmark.get(MEDIA), keys))
}

/// Whether a time node in `value` plays on a shape of `keys`.
fn plays_on(value: &Prop, keys: &BTreeSet<&str>) -> bool {
    match value {
        Prop::Object(entries) => {
            is_one(entries.get(SHAPE_ID), keys) || entries.values().any(|v| plays_on(v, keys))
        }
        Prop::List(items) => items.iter().any(|v| plays_on(v, keys)),
        _ => false,
    }
}

/// A name of a shape that is taken out where it is written.
#[derive(Debug, Clone, Copy)]
pub enum NameTaken<'n> {
    /// This element goes: an effect, or an `Animate` no effect stays in.
    Element(&'n Node),
    /// This prop of the element goes.
    Prop(&'n Node, &'static str),
}

impl From<NameTaken<'_>> for AstEdit {
    fn from(taken: NameTaken<'_>) -> Self {
        let at = |node: &Node| Target::Path {
            element: node.path.to_string(),
        };
        match taken {
            NameTaken::Element(node) => AstEdit::Remove { target: at(node) },
            NameTaken::Prop(node, prop) => AstEdit::RemoveProp {
                target: at(node),
                prop: prop.to_string(),
            },
        }
    }
}

/// What is taken out so that nothing `slide` keeps names a shape of `gone`, the keys that leave it:
/// an effect on such a shape leaves with it, one that its click or a bookmark of it starts plays in
/// the slide's own order, and a connector lets go of it and stays where it stands. `leaves` tells
/// the elements that are taken out themselves. Reads `slide` alone.
pub fn without_shapes<'n>(
    slide: &'n Node,
    gone: &BTreeSet<&str>,
    leaves: &dyn Fn(&Node) -> bool,
) -> Vec<NameTaken<'n>> {
    let mut taken = Vec::new();
    for node in elements(slide).filter(|n| !leaves(n)) {
        if node.component == ANIMATE {
            let on_gone = |effect: &&Node| {
                is_one(effect.props.get(TARGET), gone)
                    || effect.props.values().any(|v| plays_on(v, gone))
            };
            let (leaving, staying): (Vec<&Node>, Vec<&Node>) = elements(node).partition(on_gone);
            if staying.is_empty() && !leaving.is_empty() {
                taken.push(NameTaken::Element(node));
                continue;
            }
            taken.extend(leaving.into_iter().map(NameTaken::Element));
            let started = staying
                .iter()
                .filter(|e| started_by(e.props.get(TRIGGER), gone));
            taken.extend(started.map(|e| NameTaken::Prop(e, TRIGGER)));
            continue;
        }
        if node.component == CONNECTOR {
            let held = ENDS.iter().filter(|end| match node.props.get(**end) {
                Some(Prop::Object(entries)) => is_one(entries.get(SHAPE), gone),
                _ => false,
            });
            taken.extend(held.map(|end| NameTaken::Prop(node, end)));
        }
        taken.extend(without_shapes(node, gone, leaves));
    }
    taken
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_effect_a_bookmark_of_a_shape_taken_out_starts_plays_in_the_slides_own_order() {
        let text = |value: &str| Prop::String(value.to_string());
        let zoom = |media: &str| {
            let bookmark = [("media", text(media)), ("bookmark", text("chorus"))];
            let bookmark = bookmark.map(|(name, value)| (name.to_string(), value));
            let mut effect = Node::new("Zoom");
            effect.props.insert(TARGET.into(), text("box"));
            let trigger = Prop::Object(bookmark.into_iter().collect());
            effect.props.insert(TRIGGER.into(), trigger);
            effect
        };
        let mut animate = Node::new(ANIMATE);
        animate.children.push(zoom("song").into());
        animate.children.push(zoom("film").into());
        let mut slide = Node::new("Slide");
        slide.children.push(animate.into());
        let taken = without_shapes(&slide, &BTreeSet::from(["song"]), &|_| false);
        let [NameTaken::Prop(effect, TRIGGER)] = taken[..] else {
            panic!("{taken:?}");
        };
        assert_eq!(effect.props, zoom("song").props);
    }
}
