//! The opaque fragments a deck's typed parts keep, counted by namespace.
//!
//! A fragment is content a typed part holds as read because no type declares it. One that is
//! a child row of the coverage table is an element the schemas declare there and the model
//! does not read, which is an unsupported row. Every other fragment (a namespace with no
//! schema, or an extension element at a position no schema declares) is only counted.

use std::collections::{BTreeMap, BTreeSet};

use typecore_ooxml::NAMESPACES;
use typeslides_pptx::{Content, Package};

/// One opaque fragment: where it is kept and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    pub part: String,
    /// The complex type that keeps it.
    pub owner: &'static str,
    /// The prefix the model's namespace table gives the fragment's namespace, else the URI.
    pub namespace: String,
    pub local: String,
}

impl Fragment {
    pub fn describe(&self) -> String {
        format!("{}: {}:{} in {}", self.part, self.namespace, self.local, self.owner)
    }
}

fn namespace_of(uri: &str) -> String {
    NAMESPACES.iter().find(|(_, u)| *u == uri).map_or_else(|| uri.to_string(), |(p, _)| (*p).to_string())
}

/// Every opaque fragment the typed parts of `package` keep.
pub fn of_package(package: &Package) -> Vec<Fragment> {
    let mut out = Vec::new();
    for part in &package.parts {
        let Content::Typed { root, .. } = &part.content else { continue };
        for (owner, opaque) in root.opaque_fragments() {
            let (uri, local) = opaque.root_name().unwrap_or_default();
            out.push(Fragment { part: part.name.clone(), owner, namespace: namespace_of(&uri), local });
        }
    }
    out
}

/// The number of fragments in each namespace.
pub fn count_by_namespace(fragments: &[Fragment]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for f in fragments {
        *counts.entry(f.namespace.clone()).or_default() += 1;
    }
    counts
}

/// The child rows of a coverage rows file (`testing/coverage/rows.json`, a list of
/// `[owner, xml, kind]`): each `(owner, xml)` pair names an element the schemas declare in
/// a complex type.
pub fn child_rows(rows_json: &str) -> BTreeSet<(String, String)> {
    // The file is a flat list of `[owner, xml, kind]` triples of strings.
    let bytes = rows_json.as_bytes();
    let mut strings = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'"' {
            i += 1;
            continue;
        }
        let start = i + 1;
        i = start;
        while i < bytes.len() && bytes[i] != b'"' {
            i += if bytes[i] == b'\\' { 2 } else { 1 };
        }
        strings.push(rows_json.get(start..i).unwrap_or_default());
        i += 1;
    }
    strings
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|row| row[2] == "Child")
        .map(|row| (row[0].to_string(), row[1].to_string()))
        .collect()
}

/// The fragments that are a row of the table: a child the schemas declare in the complex type
/// that keeps it, and that the model nevertheless kept opaque. A fragment at a position no
/// schema declares it at (an extension element PowerPoint writes beside the schema's own
/// children) is no row, so it is counted and fails nothing.
pub fn in_rows<'a>(fragments: &'a [Fragment], rows: &BTreeSet<(String, String)>) -> Vec<&'a Fragment> {
    fragments.iter().filter(|f| rows.contains(&(f.owner.to_string(), format!("{}:{}", f.namespace, f.local)))).collect()
}
