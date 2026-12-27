//! Rename (`docs/design/agent-authoring.md`, language server, features): a slide layout id,
//! a slide key or a shape key renamed where it is defined and wherever the deck refers to it.

use std::ops::Range;

use typecore_author::edit::{is_plain_string, js_string, literal_text as literal_written};
use typecore_author::{ElementRanges, Tag, Value, element_at, position};
use typecore_registry::{Node, Source};

use super::slide_of;
use crate::Slides;
use crate::slides::said;
use typecore_lsp::{
    Documents, Refusal, RefusalKind, TextChange, current, literal_text, node_of, nodes, prop_str,
    value_at,
};

/// The slide layout id, slide key or shape key written at byte `offset` of the module at
/// `path` renamed to `new_name` where it is defined and wherever the deck refers to it: the
/// changes of each module, by its path. A name of no letters, and one another layout, slide or
/// shape of the slide has already, are refused.
pub fn rename_at(
    docs: &mut Documents<Slides>,
    path: &str,
    offset: usize,
    new_name: &str,
) -> Result<Vec<(String, TextChange)>, Refusal> {
    use RefusalKind::{Changed, Failed, Invalid};
    let refused = |kind, key| Refusal::new(kind, said(key, Vec::new()));
    let snapshot = docs
        .good()
        .ok_or_else(|| refused(Changed, "rename-not-built"))?;
    let tree = snapshot
        .tree
        .as_ref()
        .ok_or_else(|| refused(Failed, "rename-not-evaluated"))?;
    let index = docs
        .index(path)
        .ok_or_else(|| refused(Changed, "rename-not-parsed"))?;
    let v = value_at(&index, offset).ok_or_else(|| refused(Invalid, "rename-nothing-here"))?;
    let old = literal_text(&v.literal).ok_or_else(|| refused(Invalid, "rename-nothing-here"))?;
    let tag = index.elements[v.element].tag.clone();
    let is = |name: &str| tag == Tag::Runtime(name.to_string());
    if new_name.trim().is_empty() {
        return Err(refused(Invalid, "rename-empty"));
    }
    // Two of one name could not be told apart where the deck refers to them.
    let free = |taken: bool| match taken && new_name != old {
        true => Err(Refusal::new(
            Invalid,
            said("rename-taken", vec![("name", new_name.to_string())]),
        )),
        false => Ok(()),
    };
    // (node, attribute, object key or list) to rewrite.
    let mut sites: Vec<(&Node, &str)> = Vec::new();
    if (v.attribute == "id" && is("Layout")) || (v.attribute == "layout" && is("Slide")) {
        let named = |n: &Node| n.component == "Layout" && prop_str(n, "id") == Some(new_name);
        free(!nodes(tree, &named).is_empty())?;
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
        let named = |n: &Node| n.component == "Slide" && n.key.as_deref() == Some(new_name);
        free(!nodes(tree, &named).is_empty())?;
        for n in nodes(tree, &|n| {
            n.component == "Slide" && n.key.as_deref() == Some(&old)
        }) {
            sites.push((n, "key"));
        }
        for n in nodes(tree, &|n| n.component == "CustomShow") {
            sites.push((n, "slides"));
        }
    } else if matches!(v.attribute.as_str(), "key" | "target" | "anchor") {
        let here = node_of(docs, &snapshot, &index, path, v.element)
            .ok_or_else(|| refused(Changed, "rename-not-in-build"))?;
        let slide = slide_of(tree, here).unwrap_or(tree);
        free(!nodes(slide, &|n| n.key.as_deref() == Some(new_name)).is_empty())?;
        for n in nodes(slide, &|n| n.key.as_deref() == Some(&old)) {
            sites.push((n, "key"));
        }
        for attr in ["target", "anchor"] {
            for n in nodes(slide, &|n| prop_str(n, attr) == Some(&old)) {
                sites.push((n, attr));
            }
        }
    } else {
        return Err(Refusal::new(
            Invalid,
            said(
                "rename-not-a-name",
                vec![("attribute", v.attribute.clone())],
            ),
        ));
    }
    let mut changes: Vec<(String, TextChange)> = Vec::new();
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
            return Err(Refusal::new(
                Failed,
                said(
                    "rename-not-literal",
                    vec![
                        ("attribute", attr.to_string()),
                        ("file", source.file.clone()),
                        ("line", source.line.to_string()),
                    ],
                ),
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
            let Some(now) = current(docs, &snapshot, &s) else {
                return Err(refused(Changed, "rename-edited"));
            };
            if seen.contains(&(source.file.clone(), now.clone())) {
                continue;
            }
            seen.push((source.file.clone(), now.clone()));
            let text = docs
                .text(&source.file)
                .map(|t| t.into_owned())
                .unwrap_or_default();
            let (range, text) = written(&text, now, new_name);
            changes.push((source.file.clone(), TextChange { range, text }));
        }
    }
    Ok(changes)
}

/// What writes `name` in place of the literal at `at` of `source`, and the bytes it replaces: the
/// words between the quotes where they hold the name as it is, else the whole literal, the name
/// as a string with its escapes.
fn written(source: &str, at: Range<usize>, name: &str) -> (Range<usize>, String) {
    let quote = source[at.clone()].chars().next();
    let quote = quote.filter(|q| matches!(q, '"' | '\'' | '`'));
    let string = js_string(name);
    match quote {
        Some(quote) if is_plain_string(&string) && !name.contains(quote) => {
            (at.start + 1..at.end - 1, name.to_string())
        }
        _ => literal_written(source, &at, &string),
    }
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
