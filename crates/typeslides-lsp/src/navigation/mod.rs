//! The presentation's navigation (`docs/design/agent-authoring.md`, language server,
//! features): what a value of the deck goes to (a slide layout, a placeholder of the slide's
//! layout, the theme, a keyed element of the slide, a slide), the rename of a layout id or a
//! key, and the deck's structure as symbols, over the server's positions.

mod rename;
mod symbols;

use std::ptr;

use lsp_server::ErrorCode;
use lsp_types::{GotoDefinitionParams, GotoDefinitionResponse};
use typecore_registry::Node;

use crate::Slides;
use crate::values::enclosing_slide;
use typecore_lsp::{
    Server, at, attribute_text, component_of, literal_text, node_of, nodes, prop_number, prop_str,
    tag_location, value_at,
};

pub(crate) use rename::rename;
pub(crate) use symbols::{document_symbols, workspace_symbols};

/// The slide node holding a node of the tree.
pub(crate) fn slide_of<'t>(tree: &'t Node, target: &Node) -> Option<&'t Node> {
    nodes(tree, &|n| n.component == "Slide")
        .into_iter()
        .find(|s| !nodes(s, &|n| ptr::eq(n, target)).is_empty())
}

/// Where a deck value written at the position is defined: a slide layout, a placeholder of
/// the slide's layout, the theme, a keyed element of the slide, a slide.
pub(crate) fn definition(
    server: &mut Server<'_, Slides>,
    p: GotoDefinitionParams,
) -> Result<Option<GotoDefinitionResponse>, (ErrorCode, String)> {
    let pos = p.text_document_position_params;
    let Some(at) = at(server, &pos.text_document.uri, pos.position) else {
        return Ok(None);
    };
    let Some((deck, product)) = server.deck(&at.root) else {
        return Ok(None);
    };
    let Some(snapshot) = deck.good() else {
        return Ok(None);
    };
    let Some(tree) = snapshot.tree.as_ref() else {
        return Ok(None);
    };
    let Some(index) = deck.index(&at.path) else {
        return Ok(None);
    };
    let Some(v) = value_at(&index, at.offset) else {
        return Ok(None);
    };
    let Some(value) = literal_text(&v.literal) else {
        return Ok(None);
    };
    let component = component_of(deck, &at.path, &index, v.element, product).unwrap_or_default();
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
            let here = node_of(deck, &snapshot, &index, &at.path, v.element);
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
    let Some(source) = target.and_then(|n| n.source.clone()) else {
        return Ok(None);
    };
    Ok(tag_location(deck, &snapshot, &source).map(GotoDefinitionResponse::Scalar))
}

fn layout_node<'t>(tree: &'t Node, id: &str) -> Option<&'t Node> {
    nodes(tree, &|n| {
        n.component == "Layout" && prop_str(n, "id") == Some(id)
    })
    .into_iter()
    .next()
}
