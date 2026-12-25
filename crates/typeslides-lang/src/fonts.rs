//! The fonts a deck names, and one of them replaced throughout it (「글꼴 바꾸기」).
//!
//! A font is named by a run, a paragraph's bullet, a style of a master, a table or a chart, and
//! the theme's two fonts. In the source it is the text of a `font`, of one of its scripts
//! (`latin`, `ea`, `cs`, `sym`), of a `buFont` or of a `typeface`, wherever such a value is
//! nested in a prop. One that starts with `+` names a font of the theme, not one of its own, and
//! what stands under `data` is the author's records.
//!
//! A font replaced is one edit for each place of the source that names it: a style several
//! elements share is written once. A place that computes the name keeps it, and is counted.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use typecore_doc::Files;
use typecore_lang::ast::AstEdit;
use typecore_lang::ast::ops::reader;
use typecore_registry::{Child, Node, Prop, Source};
use typeslides_author::literal_of;

use crate::build_diff::{place_of, set_literal};

/// The keys whose text names a font.
const NAMING: [&str; 7] = ["font", "typeface", "latin", "ea", "cs", "sym", "buFont"];

/// The prop that holds records rather than looks.
const RECORDS: &str = "data";

/// A font replaced throughout a deck.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontReplaced {
    /// One edit for each place of the source that names the font.
    pub edits: Vec<AstEdit>,
    /// The paths of the elements a computed name keeps in the font.
    pub kept: Vec<String>,
}

/// The fonts the deck evaluated as `tree` names, each with how many of its values do.
#[must_use]
pub fn fonts_named(tree: &Node) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    each_name(tree, &mut |_, _, name| {
        *found.entry(name.to_owned()).or_default() += 1;
    });
    found
}

/// The edits that write `to` wherever the deck of `files`, evaluated as `tree`, names the font
/// `from`. Names are compared as systems compare them, whatever their letters' case.
#[must_use]
pub fn replace_font(files: &Files, tree: &Node, from: &str, to: &str) -> FontReplaced {
    let mut replaced = FontReplaced::default();
    let from = from.to_lowercase();
    let value = Value::from(to).to_string();
    let mut places = BTreeSet::new();
    each_name(tree, &mut |node, path, name| {
        if name.to_lowercase() != from {
            return;
        }
        let Some(place) = literal_place(files, node, path) else {
            let element = node.path.to_string();
            if replaced.kept.last() != Some(&element) {
                replaced.kept.push(element);
            }
            return;
        };
        if places.insert((place.file.clone(), place.line, place.column)) {
            replaced.edits.push(set_literal(place, value.clone()));
        }
    });
    replaced
}

/// Where the literal stands that the value at `path` of `node` was written as, in the element or
/// in what the element takes it from; none of a value the source computes.
fn literal_place(files: &Files, node: &Node, path: &[String]) -> Option<Source> {
    let site = literal_of(node, &path.join("."), reader(files)).ok()??;
    place_of(files, site.file, &site.range)
}

/// Tells `of` each value under `node` that names a font: the element, the value's path from the
/// name of its prop, and the font.
fn each_name(node: &Node, of: &mut dyn FnMut(&Node, &[String], &str)) {
    for (name, prop) in &node.props {
        if name != RECORDS {
            in_value(node, &mut vec![name.clone()], prop, of);
        }
    }
    for child in &node.children {
        if let Child::Node(child) = child {
            each_name(child, of);
        }
    }
}

fn in_value(
    node: &Node,
    path: &mut Vec<String>,
    value: &Prop,
    of: &mut dyn FnMut(&Node, &[String], &str),
) {
    match value {
        Prop::String(name) => {
            let names = path
                .last()
                .is_some_and(|key| NAMING.contains(&key.as_str()));
            if names && !name.is_empty() && !name.starts_with('+') {
                of(node, path, name);
            }
        }
        Prop::Object(fields) => {
            for (key, value) in fields {
                path.push(key.clone());
                in_value(node, path, value, of);
                path.pop();
            }
        }
        Prop::List(items) => {
            for (at, value) in items.iter().enumerate() {
                path.push(at.to_string());
                in_value(node, path, value, of);
                path.pop();
            }
        }
        Prop::Null | Prop::Bool(_) | Prop::Number(_) => {}
    }
}
