//! Rename (`docs/design/agent-authoring.md`, language server, features): a slide layout id,
//! a slide key or a shape key renamed where it is defined and wherever the deck refers to it.

use std::collections::BTreeMap;
use std::ops::Range;
use std::ptr;

use typecore_author::edit::{is_plain_string, js_string, literal_text as literal_written};
use typecore_author::{ElementRanges, Literal, StructureIndex, Tag, element_at, position};
use typecore_registry::{Node, Source};
use typeslides_doc::{PLAN, plan_rows_renamed};
use typeslides_registry::key_names::{KeyName, shapes_named, slides_named};

use super::{part_of, shapes_beside, standing_on};
use crate::Slides;
use crate::slides::said;
use typecore_lsp::{
    Documents, Refusal, RefusalKind, Snapshot, TextChange, built_start, current, literal_text,
    node_of, nodes, prop_str, value_at,
};

/// A prop that holds what is renamed.
struct Site<'t> {
    node: &'t Node,
    prop: &'t str,
    /// The entries of its value the text stands in, the outermost first.
    entries: Vec<&'t str>,
    text: String,
    /// How often it holds the text there.
    times: usize,
}

impl<'t> Site<'t> {
    /// `prop` of `node`, whose value is the name.
    fn of(node: &'t Node, prop: &'t str, name: &str) -> Self {
        Site {
            node,
            prop,
            entries: Vec::new(),
            text: name.to_string(),
            times: 1,
        }
    }

    /// The places among `named`, the names of slides or of shapes `node` holds, that name `key`.
    fn naming(
        node: &'t Node,
        named: BTreeMap<KeyName<'t>, usize>,
        key: &str,
    ) -> impl Iterator<Item = Self> {
        named
            .into_iter()
            .filter(move |(name, _)| name.key == key)
            .map(move |(name, times)| Site {
                node,
                prop: name.prop,
                entries: name.entries,
                text: name.text,
                times,
            })
    }

    /// The elements that may write the prop, the one that does first where several do: the node's
    /// own and, for a key, the calls it was made through, whose key a node written with none takes.
    fn places(&self) -> impl Iterator<Item = &'t Source> {
        let calls = match self.prop {
            "key" => &self.node.call_stack[..],
            _ => &[],
        };
        self.node.source.iter().chain(calls)
    }

    /// Where the prop is written: the element's source, the text its positions count in and the
    /// element; none where no module of the deck writes it.
    fn written<'s>(
        &self,
        snapshot: &'s Snapshot<Slides>,
    ) -> Option<(&'t Source, &'s str, ElementRanges)> {
        self.places().find_map(|source| {
            let text = snapshot.text(&source.file)?;
            let element = element_at(&source.file, text, source).ok()??;
            element.attribute(self.prop)?;
            Some((source, text, element))
        })
    }
}

/// The node the element of `index` at `element` made: its own, or what the function component it
/// calls gave.
fn made_by<'s>(
    docs: &Documents<Slides>,
    snapshot: &'s Snapshot<Slides>,
    index: &StructureIndex,
    path: &str,
    element: usize,
) -> Option<&'s Node> {
    if let Some(node) = node_of(docs, snapshot, index, path, element) {
        return Some(node);
    }
    let start = index.elements[element].ranges.range.start;
    let (line, column) = built_start(docs, snapshot, path, start)?;
    let calls = |s: &Source| s.file == path && (s.line, s.column) == (line, column);
    let made = nodes(snapshot.tree.as_ref()?, &|n| n.call_stack.iter().any(calls));
    made.into_iter().next()
}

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
    let mut sites: Vec<Site<'_>> = Vec::new();
    let here = made_by(docs, &snapshot, &index, path, v.element);
    let of_slide = match v.attribute.as_str() {
        "key" => is("Slide") || here.is_some_and(|n| n.component == "Slide"),
        "slides" => true,
        _ => false,
    };
    if (v.attribute == "id" && is("Layout")) || (v.attribute == "layout" && is("Slide")) {
        let named = |n: &Node| n.component == "Layout" && prop_str(n, "id") == Some(new_name);
        free(!nodes(tree, &named).is_empty())?;
        for n in nodes(tree, &|n| {
            n.component == "Layout" && prop_str(n, "id") == Some(&old)
        }) {
            sites.push(Site::of(n, "id", &old));
        }
        for n in nodes(tree, &|n| {
            n.component == "Slide" && prop_str(n, "layout") == Some(&old)
        }) {
            sites.push(Site::of(n, "layout", &old));
        }
    } else if of_slide {
        let named = |n: &Node| n.component == "Slide" && n.key.as_deref() == Some(new_name);
        free(!nodes(tree, &named).is_empty())?;
        for n in nodes(tree, &|n| {
            n.component == "Slide" && n.key.as_deref() == Some(&old)
        }) {
            sites.push(Site::of(n, "key", &old));
        }
        for n in nodes(tree, &|_| true) {
            sites.extend(Site::naming(n, slides_named(n), &old));
        }
    } else if matches!(v.attribute.as_str(), "key" | "target" | "anchor") {
        let here = here.ok_or_else(|| refused(Changed, "rename-not-in-build"))?;
        let part = part_of(tree, here);
        // Nothing names a part but a slide by its key.
        let of_part = v.attribute == "key" && ptr::eq(here, part);
        let (keyed, naming) = match of_part {
            true => (vec![part], Vec::new()),
            false => (shapes_beside(tree, here), standing_on(part)),
        };
        let has = |n: &&Node, name: &str| n.key.as_deref() == Some(name);
        free(keyed.iter().any(|n| has(n, new_name)))?;
        let keyed = keyed.into_iter().filter(|n| has(n, &old));
        sites.extend(keyed.map(|n| Site::of(n, "key", &old)));
        for n in naming {
            sites.extend(Site::naming(n, shapes_named(n), &old));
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
    for site in sites {
        let written_in = site.written(&snapshot);
        let ranges = written_in.as_ref().map(|(.., element)| {
            let value = element.attribute(site.prop).and_then(|a| a.value.as_ref());
            let reads = |l: &Literal| literal_text(l).as_deref() == Some(site.text.as_str());
            value.map_or_else(Vec::new, |v| v.literals(&site.entries, &reads))
        });
        let place = written_in.map(|(source, text, _)| (source, text));
        let (Some((source, built)), Some(ranges)) =
            (place, ranges.filter(|r| r.len() >= site.times))
        else {
            let at = place.map(|(source, _)| source).or(site.places().next());
            return Err(at.map_or_else(
                || refused(Changed, "rename-not-in-build"),
                |at| not_literal(site.prop, &at.file, at.line),
            ));
        };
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
            let name = match site.text.strip_suffix(&old) {
                Some(before) => format!("{before}{new_name}"),
                None => new_name.to_string(),
            };
            let (range, text) = written(&text, now, &name);
            changes.push((source.file.clone(), TextChange { range, text }));
        }
    }
    if of_slide && let Some(plan) = docs.text(PLAN) {
        let renamed = BTreeMap::from([(old, new_name.to_string())]);
        let rows = plan_rows_renamed(&plan, &renamed).map_err(|_| not_literal("key", PLAN, 1))?;
        changes.extend(rows.into_iter().map(|patch| {
            let (range, text) = (patch.range, patch.text);
            (patch.file, TextChange { range, text })
        }));
    }
    Ok(changes)
}

/// That `prop` of the element at `line` of `file` holds what is renamed and does not write it as a
/// literal.
fn not_literal(prop: &str, file: &str, line: u32) -> Refusal {
    Refusal::new(
        RefusalKind::Failed,
        said(
            "rename-not-literal",
            vec![
                ("attribute", prop.to_string()),
                ("file", file.to_string()),
                ("line", line.to_string()),
            ],
        ),
    )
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
