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

/// The edits after which nothing `slide` keeps names a shape of `gone`, the keys that leave it:
/// an effect on such a shape leaves with it, one its click starts plays in the slide's own order,
/// and a connector lets go of it and stays where it stands. `leaves` tells the elements that are
/// taken out themselves.
pub(crate) fn without_shapes(
    slide: &Node,
    gone: &BTreeSet<&str>,
    leaves: &dyn Fn(&Node) -> bool,
) -> Vec<AstEdit> {
    let at = |node: &Node| Target::Path {
        element: node.path.to_string(),
    };
    let without = |node: &Node, prop: &str| AstEdit::RemoveProp {
        target: at(node),
        prop: prop.to_string(),
    };
    let mut edits = Vec::new();
    for node in elements(slide).filter(|n| !leaves(n)) {
        if node.component == ANIMATE {
            let on_gone = |effect: &&Node| {
                is_one(effect.props.get(TARGET), gone)
                    || effect.props.values().any(|v| plays_on(v, gone))
            };
            let (leaving, staying): (Vec<&Node>, Vec<&Node>) = elements(node).partition(on_gone);
            if staying.is_empty() && !leaving.is_empty() {
                edits.push(AstEdit::Remove { target: at(node) });
                continue;
            }
            edits.extend(leaving.iter().map(|e| AstEdit::Remove { target: at(e) }));
            let started = staying
                .iter()
                .filter(|e| is_one(e.props.get(TRIGGER), gone));
            edits.extend(started.map(|e| without(e, TRIGGER)));
            continue;
        }
        if node.component == CONNECTOR {
            let held = ENDS.iter().filter(|end| match node.props.get(**end) {
                Some(Prop::Object(entries)) => is_one(entries.get(SHAPE), gone),
                _ => false,
            });
            edits.extend(held.map(|end| without(node, end)));
        }
        edits.extend(without_shapes(node, gone, leaves));
    }
    edits
}
