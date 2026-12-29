//! The presentation's navigation (`docs/design/agent-authoring.md`, language server,
//! features): what a value of the deck goes to (a slide layout, a placeholder of the slide's
//! layout, the theme, a keyed element of the slide, a slide), the rename of a layout id or a
//! key, and the deck's structure as symbols, over the server's positions.

mod rename;
#[cfg(feature = "server")]
mod server;
#[cfg(feature = "server")]
mod symbols;

use std::ptr;

use typecore_registry::{Child, Node};
use typeslides_registry::restructure::PART_COMPONENTS;

use crate::Slides;
use crate::values::enclosing_slide;
use typecore_lsp::{
    Documents, Place, attribute_text, component_of, literal_text, node_of, nodes, prop_number,
    prop_str, tag_place, value_at,
};

pub use rename::rename_at;
#[cfg(feature = "server")]
pub(crate) use server::{definition, rename};
#[cfg(feature = "server")]
pub(crate) use symbols::{document_symbols, workspace_symbols};

/// The slide node holding a node of the tree.
pub(crate) fn slide_of<'t>(tree: &'t Node, target: &Node) -> Option<&'t Node> {
    nodes(tree, &|n| n.component == "Slide")
        .into_iter()
        .find(|s| !nodes(s, &|n| ptr::eq(n, target)).is_empty())
}

/// The node of the part `target` stands on, itself for one that makes a part; the root for a node
/// of no part.
fn part_of<'t>(tree: &'t Node, target: &Node) -> &'t Node {
    let parts = nodes(tree, &|n| PART_COMPONENTS.contains(&n.component.as_str()));
    let holds = |part: &&Node| standing_on(part).into_iter().any(|n| ptr::eq(n, target));
    parts.into_iter().find(holds).unwrap_or(tree)
}

/// `part` and the nodes that stand on it, in tree order: what a part inside it holds, as the notes
/// page of a slide does, stands on that part.
fn standing_on(part: &Node) -> Vec<&Node> {
    let mut out = Vec::new();
    let mut left = vec![part];
    while let Some(node) = left.pop() {
        out.push(node);
        let inside = node.children.iter().filter_map(|child| match child {
            Child::Node(n) => Some(&**n),
            Child::Text(_) => None,
        });
        let own = inside.filter(|n| !PART_COMPONENTS.contains(&n.component.as_str()));
        left.extend(own.collect::<Vec<_>>().into_iter().rev());
    }
    out
}

/// Where a deck value written at byte `offset` of the module at `path` is defined: a slide
/// layout, a placeholder of the slide's layout, the theme, a keyed element of the slide, a slide.
pub fn definition_at(
    docs: &mut Documents<Slides>,
    product: &Slides,
    path: &str,
    offset: usize,
) -> Option<Place> {
    let snapshot = docs.good()?;
    let tree = snapshot.tree.as_ref()?;
    let index = docs.index(path)?;
    let v = value_at(&index, offset)?;
    let value = literal_text(&v.literal)?;
    let component = component_of(docs, path, &index, v.element, product).unwrap_or_default();
    let target: Option<&Node> = match (v.key.as_deref(), v.attribute.as_str()) {
        (Some("scheme"), _) => nodes(tree, &|n| n.component == "Theme").into_iter().next(),
        (None, "layout") => layout_node(tree, &value),
        (None, "idx") => {
            let layout = enclosing_slide(&index, v.element)
                .and_then(|s| attribute_text(&index, s, "layout"));
            let idx: f64 = value.parse().unwrap_or(f64::NAN);
            layout.and_then(|l| layout_node(tree, &l)).and_then(|l| {
                nodes(l, &|n| {
                    prop_number(n, "idx") == Some(idx) || prop_number(n, "placeholder") == Some(idx)
                })
                .into_iter()
                .next()
            })
        }
        (None, "target" | "anchor") => {
            let here = node_of(docs, &snapshot, &index, path, v.element);
            here.and_then(|h| slide_of(tree, h)).and_then(|s| {
                nodes(s, &|n| n.key.as_deref() == Some(value.as_str()))
                    .into_iter()
                    .next()
            })
        }
        (None, "slides") if component == "CustomShow" => nodes(tree, &|n| {
            n.component == "Slide" && n.key.as_deref() == Some(value.as_str())
        })
        .into_iter()
        .next(),
        _ => None,
    };
    let source = target.and_then(|n| n.source.clone())?;
    tag_place(docs, &snapshot, &source)
}

fn layout_node<'t>(tree: &'t Node, id: &str) -> Option<&'t Node> {
    nodes(tree, &|n| {
        n.component == "Layout" && prop_str(n, "id") == Some(id)
    })
    .into_iter()
    .next()
}
