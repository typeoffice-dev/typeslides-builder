//! Rename (`docs/design/agent-authoring.md`, language server, features): a slide layout id,
//! a slide key or a shape key renamed where it is defined and wherever the deck refers to it.

use std::ops::Range;

use lsp_server::ErrorCode;
use lsp_types::{RenameParams, TextEdit, Uri, WorkspaceEdit};
use typecore_author::{ElementRanges, Tag, Value, element_at, position};
use typecore_registry::{Node, Source};

use super::slide_of;
use crate::Slides;
use crate::slides::said;
use typecore_lsp::LineIndex;
use typecore_lsp::{
    Server, add, at, current, edit_of, invalid, literal_text, node_of, nodes, prop_str, value_at,
};

/// A slide layout id, a slide key or a shape key renamed where it is defined and wherever
/// the deck refers to it, as one workspace edit.
pub(crate) fn rename(
    server: &mut Server<'_, Slides>,
    p: RenameParams,
) -> Result<Option<WorkspaceEdit>, (ErrorCode, String)> {
    let pos = p.text_document_position;
    let Some(at) = at(server, &pos.text_document.uri, pos.position) else {
        return Ok(None);
    };
    let language = server.language();
    let refused = |key| said(key, Vec::new()).text(language);
    let (deck, _) = server
        .deck(&at.root)
        .ok_or_else(|| invalid(refused("rename-no-deck")))?;
    let snapshot = deck
        .good()
        .ok_or_else(|| (ErrorCode::ContentModified, refused("rename-not-built")))?;
    let tree = snapshot
        .tree
        .as_ref()
        .ok_or_else(|| (ErrorCode::RequestFailed, refused("rename-not-evaluated")))?;
    let index = deck
        .index(&at.path)
        .ok_or_else(|| (ErrorCode::ContentModified, refused("rename-not-parsed")))?;
    let v = value_at(&index, at.offset).ok_or_else(|| invalid(refused("rename-nothing-here")))?;
    let old = literal_text(&v.literal).ok_or_else(|| invalid(refused("rename-nothing-here")))?;
    let tag = index.elements[v.element].tag.clone();
    let is = |name: &str| tag == Tag::Runtime(name.to_string());
    // (node, attribute, object key or list) to rewrite.
    let mut sites: Vec<(&Node, &str)> = Vec::new();
    if (v.attribute == "id" && is("Layout")) || (v.attribute == "layout" && is("Slide")) {
        for n in nodes(tree, &|n| {
            n.component == "Layout" && prop_str(n, "id") == Some(&old)
        }) {
            sites.push((n, "id"));
        }
        for n in nodes(tree, &|n| {
            n.component == "Slide" && prop_str(n, "layout") == Some(&old)
        }) {
            sites.push((n, "layout"));
        }
    } else if v.attribute == "key" && is("Slide") || v.attribute == "slides" {
        for n in nodes(tree, &|n| {
            n.component == "Slide" && n.key.as_deref() == Some(&old)
        }) {
            sites.push((n, "key"));
        }
        for n in nodes(tree, &|n| n.component == "CustomShow") {
            sites.push((n, "slides"));
        }
    } else if matches!(v.attribute.as_str(), "key" | "target" | "anchor") {
        let here = node_of(deck, &snapshot, &index, &at.path, v.element)
            .ok_or_else(|| (ErrorCode::ContentModified, refused("rename-not-in-build")))?;
        let slide = slide_of(tree, here).unwrap_or(tree);
        for n in nodes(slide, &|n| n.key.as_deref() == Some(&old)) {
            sites.push((n, "key"));
        }
        for attr in ["target", "anchor"] {
            for n in nodes(slide, &|n| prop_str(n, attr) == Some(&old)) {
                sites.push((n, attr));
            }
        }
    } else {
        return Err(invalid(
            said(
                "rename-not-a-name",
                vec![("attribute", v.attribute.clone())],
            )
            .text(language),
        ));
    }
    let mut changes: Vec<(Uri, Vec<TextEdit>)> = Vec::new();
    let mut seen: Vec<(String, Range<usize>)> = Vec::new();
    for (node, attr) in sites {
        let Some(source) = &node.source else { continue };
        let Some(built) = snapshot.text(&source.file) else {
            continue;
        };
        let Ok(Some(element)) = element_at(&source.file, built, source) else {
            continue;
        };
        let ranges = literal_ranges(&element, attr, &old);
        if ranges.is_empty() && element.attribute(attr).is_some() && attr != "slides" {
            return Err((
                ErrorCode::RequestFailed,
                said(
                    "rename-not-literal",
                    vec![
                        ("attribute", attr.to_string()),
                        ("file", source.file.clone()),
                        ("line", source.line.to_string()),
                    ],
                )
                .text(language),
            ));
        }
        for r in ranges {
            let s = Source {
                file: source.file.clone(),
                line: 0,
                column: 0,
                end_line: 0,
                end_column: 0,
            };
            let (line, column) = position(built, r.start);
            let (end_line, end_column) = position(built, r.end);
            let s = Source {
                line,
                column,
                end_line,
                end_column,
                ..s
            };
            let Some(now) = current(deck, &snapshot, &s) else {
                return Err((ErrorCode::ContentModified, refused("rename-edited")));
            };
            if seen.contains(&(source.file.clone(), now.clone())) {
                continue;
            }
            seen.push((source.file.clone(), now.clone()));
            let text = deck
                .text(&source.file)
                .map(|t| t.into_owned())
                .unwrap_or_default();
            let lines = LineIndex::new(&text);
            let quoted = text[now.clone()].starts_with(['"', '\'', '`']);
            let inner = if quoted {
                now.start + 1..now.end - 1
            } else {
                now
            };
            if let Some(uri) = deck.uri(&source.file) {
                add(
                    &mut changes,
                    uri,
                    TextEdit::new(lines.range(&text, inner), p.new_name.clone()),
                );
            }
        }
    }
    Ok(Some(edit_of(changes)))
}

/// The ranges of the literals equal to `old` an attribute is written with: the value, or
/// the items of a list.
fn literal_ranges(element: &ElementRanges, attr: &str, old: &str) -> Vec<Range<usize>> {
    let Some(value) = element.attribute(attr).and_then(|a| a.value.as_ref()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut stack = vec![value];
    while let Some(v) = stack.pop() {
        match v {
            Value::Literal(l) if literal_text(&l.value).as_deref() == Some(old) => {
                out.push(l.range.clone());
            }
            Value::Array { items, .. } => stack.extend(items),
            _ => {}
        }
    }
    out
}
