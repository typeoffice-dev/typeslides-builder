//! The diff report (`docs/design/agent-authoring.md`, layout report and diff report): what
//! changed between the last accepted build and the one after it, the elements whose record
//! changed, the keys added and removed, the diagnostics opened and closed, and the opened
//! diagnostics grouped by cause.
//!
//! An element is named by its slide and its JSX element path, which carries the keys of
//! the elements on the way, so inserting one element leaves the elements after it named
//! as they were; never by its line or its place in the shape tree, which an insertion
//! moves. A diagnostic is named as `apply_edit` names it.

use std::borrow::Borrow;
use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_registry::Source;
use typeslides_doc::{Code, Diagnostic};

use crate::layout::{ElementReport, LayoutReport};
use typecore_lang::identity;

/// What a diff report compares: one accepted build's elements and diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Each element by its name, with its slide and its record.
    elements: BTreeMap<String, (String, ElementReport)>,
    diagnostics: Vec<Diagnostic>,
}

/// An element whose record changed.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ElementChange {
    /// `<slide key>/<element path>`, or `<slide key>@<shape-tree location>` for an element
    /// no source states; `#<n>` after the first follows a name several elements share.
    pub name: String,
    pub slide: String,
    /// The record's fields that changed (`frame`, `text`, `render_reasons`, ...).
    pub fields: Vec<String>,
    /// The record after the change.
    pub element: ElementReport,
}

/// Diagnostics of one code whose innermost call is one position: one author component or
/// one style constant fixed once closes them all.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DiagnosticGroup {
    pub code: Code,
    /// The innermost call position the diagnostics share.
    pub call: Source,
    /// Where the diagnostics were written, inside the called component, each once.
    pub definitions: Vec<Source>,
    pub count: usize,
}

/// What changed from one accepted build to the next.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DiffReport {
    pub changed: Vec<ElementChange>,
    /// The names of the elements the second build has and the first did not.
    pub added: Vec<String>,
    /// The names of the elements the first build had and the second does not.
    pub removed: Vec<String>,
    /// The diagnostics the second build has and the first did not, but for those in a
    /// group.
    pub opened: Vec<Diagnostic>,
    /// The opened diagnostics of two or more that share a code and an innermost call.
    pub groups: Vec<DiagnosticGroup>,
    /// The diagnostics the first build had and the second does not.
    pub closed: Vec<Diagnostic>,
}

/// The record fields a change is told by. The source position and the shape-tree location
/// are left out: an insertion above an element moves both without changing it.
const FIELDS: [&str; 8] = [
    "kind",
    "component",
    "placed_by",
    "placeholder",
    "frame",
    "text",
    "off_slide",
    "render_reasons",
];

impl Snapshot {
    /// The snapshot of a build: its layout report and every diagnostic its check gave.
    pub fn new<D: Borrow<Diagnostic>>(report: &LayoutReport, diagnostics: &[D]) -> Snapshot {
        let mut elements = BTreeMap::new();
        for slide in &report.slides {
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            for e in &slide.elements {
                let base = match &e.path {
                    Some(path) => format!("{}/{path}", slide.key),
                    None => format!("{}@{:?}", slide.key, e.location),
                };
                let n = seen.entry(base.clone()).or_insert(0);
                *n += 1;
                let name = if *n == 1 { base } else { format!("{base}#{n}") };
                elements.insert(name, (slide.key.clone(), e.clone()));
            }
        }
        Snapshot {
            elements,
            diagnostics: diagnostics
                .iter()
                .map(|d| Diagnostic::clone(d.borrow()))
                .collect(),
        }
    }
}

/// The fields of two records of one element that differ.
fn changed_fields(before: &ElementReport, after: &ElementReport) -> Vec<String> {
    let (Ok(b), Ok(a)) = (serde_json::to_value(before), serde_json::to_value(after)) else {
        return Vec::new();
    };
    FIELDS
        .iter()
        .filter(|f| b.get(**f) != a.get(**f))
        .map(|f| (*f).to_string())
        .collect()
}

/// The diagnostics of `of` that `against` does not have, counted one for one.
fn missing_from(of: &[Diagnostic], against: &[Diagnostic]) -> Vec<Diagnostic> {
    let mut had: BTreeMap<_, usize> = BTreeMap::new();
    for d in against {
        *had.entry(identity(d)).or_insert(0) += 1;
    }
    of.iter()
        .filter(|d| match had.get_mut(&identity(d)) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .cloned()
        .collect()
}

/// Groups of two or more diagnostics of one code and one innermost call, and the
/// diagnostics in none.
fn grouped(opened: Vec<Diagnostic>) -> (Vec<Diagnostic>, Vec<DiagnosticGroup>) {
    let mut by_cause: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (i, d) in opened.iter().enumerate() {
        if let Some(call) = d.call_stack.first() {
            by_cause
                .entry((d.code.to_string(), call.to_string()))
                .or_default()
                .push(i);
        }
    }
    let mut in_group = vec![false; opened.len()];
    let mut groups = Vec::new();
    for members in by_cause.values().filter(|m| m.len() >= 2) {
        let first = &opened[members[0]];
        let mut definitions: Vec<Source> = Vec::new();
        for &i in members {
            in_group[i] = true;
            if let Some(source) = &opened[i].source
                && !definitions.contains(source)
            {
                definitions.push(source.clone());
            }
        }
        groups.push(DiagnosticGroup {
            code: first.code,
            call: first.call_stack[0].clone(),
            definitions,
            count: members.len(),
        });
    }
    let alone = opened
        .into_iter()
        .zip(in_group)
        .filter(|(_, grouped)| !grouped)
        .map(|(d, _)| d)
        .collect();
    (alone, groups)
}

/// What changed from `before`, the last accepted build, to `after`.
pub fn diff_report(before: &Snapshot, after: &Snapshot) -> DiffReport {
    let mut changed = Vec::new();
    let mut added = Vec::new();
    for (name, (slide, element)) in &after.elements {
        match before.elements.get(name) {
            Some((_, old)) => {
                let fields = changed_fields(old, element);
                if !fields.is_empty() {
                    changed.push(ElementChange {
                        name: name.clone(),
                        slide: slide.clone(),
                        fields,
                        element: element.clone(),
                    });
                }
            }
            None => added.push(name.clone()),
        }
    }
    let removed = before
        .elements
        .keys()
        .filter(|name| !after.elements.contains_key(*name))
        .cloned()
        .collect();
    let (opened, groups) = grouped(missing_from(&after.diagnostics, &before.diagnostics));
    DiffReport {
        changed,
        added,
        removed,
        opened,
        groups,
        closed: missing_from(&before.diagnostics, &after.diagnostics),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(line: u32) -> Source {
        Source {
            file: "deck.tsx".into(),
            line,
            column: 1,
            end_line: line,
            end_column: 1,
        }
    }

    fn inside(code: Code, call: u32, definition: u32, key: &str) -> Diagnostic {
        let mut d = Diagnostic::new(code, "found");
        d.source = Some(source(definition));
        d.call_stack = vec![source(call)];
        d.prop = Some(key.into());
        d
    }

    #[test]
    fn opened_diagnostics_of_one_code_and_one_innermost_call_are_one_group() {
        let opened = vec![
            inside(Code::ContrastLow, 10, 3, "a"),
            inside(Code::ContrastLow, 10, 4, "b"),
            inside(Code::ContrastLow, 11, 3, "c"),
            inside(Code::Density, 10, 3, "d"),
        ];
        let (alone, groups) = grouped(opened);
        assert_eq!(groups.len(), 1, "{groups:#?}");
        assert_eq!(groups[0].code, Code::ContrastLow);
        assert_eq!(groups[0].call, source(10));
        assert_eq!(groups[0].definitions, [source(3), source(4)]);
        assert_eq!(groups[0].count, 2);
        assert_eq!(
            alone.iter().map(|d| d.prop.as_deref()).collect::<Vec<_>>(),
            [Some("c"), Some("d")]
        );
    }

    #[test]
    fn a_diagnostic_seen_twice_before_and_once_after_is_closed_once() {
        let a = inside(Code::Density, 10, 3, "a");
        let closed = missing_from(&[a.clone(), a.clone()], std::slice::from_ref(&a));
        assert_eq!(closed.len(), 1);
    }
}
