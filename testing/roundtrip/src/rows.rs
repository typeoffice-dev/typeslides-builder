//! The per-row record of the schema instance round trip: for every schema row an
//! instance holds, whether the row was read into a typed field and whether it was
//! written back with no difference.
//!
//! A row is named by the model's binding tables, never by a local name: the instance
//! is walked from its root's binding, each attribute and child resolved to the field
//! that declares it in the owning type, so `a:bodyPr@vert` and `a:tcPr@vert` stay two
//! rows. A row is read when every occurrence of it is present at the same place in the
//! written XML and the owning type reports none of it as undeclared, rejected or
//! opaque. It is written when it is read and no difference between the expected copy
//! and the written XML lands on it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use typecore_ooxml_compare::{Difference, Element, Name, Node};
use typeslides_model::schema;
use typecore_ooxml::{
    ExtensionSet, FieldKind, TokenBinding, TypeBinding, UnionBinding, UnionMember, Unknown,
};

/// The codecs of the PresentationML elements at DrawingML's shared positions.
const EXTENSIONS: Option<&ExtensionSet> = Some(&schema::PRESENTATION_EXTENSIONS);

/// A schema row: owner (complex or simple type), XML name or token, kind.
pub type Row = (String, String, &'static str);

/// What the model's `Unknown` report says it did not read, per owning type.
#[derive(Default)]
pub struct Unread {
    attrs: BTreeSet<(String, Name)>,
    children: BTreeSet<(String, Name)>,
}

impl Unread {
    /// Notes one owning type's undeclared attributes, rejected values and opaque children.
    pub fn note(&mut self, ct: &str, unknown: &Unknown) {
        for a in &unknown.attrs {
            self.attrs.insert((ct.to_string(), name_of(&a.qname)));
        }
        for r in &unknown.rejected {
            // `@name="value": why`, as the derive writes it.
            if let Some(name) = r.strip_prefix('@').and_then(|r| r.split_once('=')).map(|(n, _)| n) {
                self.attrs.insert((ct.to_string(), name_of(name)));
            }
        }
        for (_, fragment) in &unknown.children {
            if let Some((ns, local)) = fragment.root_name() {
                self.children.insert((ct.to_string(), Name { ns, local }));
            }
        }
    }
}

/// The judgement of one row, combined over every occurrence in every instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Judged {
    pub read: bool,
    pub write: bool,
}

/// The rows every instance so far held, and names no binding resolved.
pub struct Record {
    tokens: HashMap<&'static str, Vec<TokenBinding>>,
    unions: HashMap<&'static str, Vec<UnionBinding>>,
    pub rows: BTreeMap<Row, Judged>,
    /// Names in an instance that no field of the owning type's binding declares.
    pub unresolved: BTreeSet<String>,
}

/// One row met at one place of a tree.
struct Occurrence {
    path: String,
    row: Row,
    unread: bool,
}

impl Default for Record {
    fn default() -> Self {
        let mut tokens: HashMap<&'static str, Vec<TokenBinding>> = HashMap::new();
        for t in schema::token_bindings() {
            tokens.entry(t.rust).or_default().push(t);
        }
        let mut unions: HashMap<&'static str, Vec<UnionBinding>> = HashMap::new();
        for u in schema::union_bindings() {
            unions.entry(u.rust).or_default().push(u);
        }
        Record { tokens, unions, rows: BTreeMap::new(), unresolved: BTreeSet::new() }
    }
}

impl Record {
    /// Judges every row `input` holds. `binding` is the root element's type, `written`
    /// what the model wrote, and `diffs` the differences between the expected copy and
    /// `written` (the expected copy has the shape of `input`, so paths agree).
    pub fn add(&mut self, binding: TypeBinding, input: &Element, written: &Element, diffs: &[Difference], unread: &Unread) {
        let root = format!("/{}", input.name.local);
        let mut held = Vec::new();
        self.walk(binding, input, &root, unread, &mut held, true);
        let mut out = Vec::new();
        self.walk(binding, written, &format!("/{}", written.name.local), &Unread::default(), &mut out, false);
        let present: BTreeSet<(String, Row)> = out.into_iter().map(|o| (o.path, o.row)).collect();
        for o in held {
            let read = !o.unread && present.contains(&(o.path.clone(), o.row.clone()));
            let write = read && !diffs.iter().any(|d| lands_on(&d.path, &o.path));
            let judged = self.rows.entry(o.row).or_insert(Judged { read: true, write: true });
            judged.read &= read;
            judged.write &= write;
        }
    }

    fn walk(&mut self, binding: TypeBinding, e: &Element, path: &str, unread: &Unread, out: &mut Vec<Occurrence>, note: bool) {
        let ct = binding.ct;
        for (name, value) in &e.attributes {
            let field = binding.fields.iter().find(|f| f.kind == FieldKind::Attribute && name_of(f.xml) == *name);
            let Some(f) = field else {
                if note {
                    self.unresolved.insert(format!("{ct}@{name}"));
                }
                continue;
            };
            let at = format!("{path}/@{name}");
            let bad = unread.attrs.contains(&(ct.to_string(), name.clone()));
            out.push(Occurrence { path: at.clone(), row: (ct.to_string(), f.xml.to_string(), "Attribute"), unread: bad });
            for (st, token) in self.token_rows(f.value, ct, value) {
                out.push(Occurrence { path: at.clone(), row: (st.to_string(), token, "Token"), unread: bad });
            }
        }
        self.children(binding, e, path, unread, out, note, false);
    }

    /// Walks `e`'s child elements as children of `binding`'s type. `opaque` holds every
    /// one unread: they sit in an `mc:AlternateContent` the model kept whole.
    #[allow(clippy::too_many_arguments)]
    fn children(&mut self, binding: TypeBinding, e: &Element, path: &str, unread: &Unread, out: &mut Vec<Occurrence>, note: bool, opaque: bool) {
        let ct = binding.ct;
        for (i, child) in e.children.iter().enumerate() {
            let Node::Element(c) = child else { continue };
            let at = format!("{path}/{}[{i}]", c.name.local);
            if c.name.ns == MC && c.name.local == "AlternateContent" {
                // The reader takes the selected branch's children into the parent's
                // fields, or keeps the whole element when that branch holds one the
                // parent does not declare; the walk follows it.
                if let Some((j, branch)) = selected_branch(c) {
                    let kept = opaque || unread.children.contains(&(ct.to_string(), c.name.clone()));
                    self.children(binding, branch, &format!("{at}/{}[{j}]", branch.name.local), unread, out, note, kept);
                }
                continue;
            }
            let Some(Declared { xml, element, value }) = resolve_child(binding, c) else {
                if note {
                    self.unresolved.insert(format!("{ct}/{}", c.name));
                }
                continue;
            };
            let bad = opaque || unread.children.contains(&(ct.to_string(), c.name.clone()));
            out.push(Occurrence { path: at.clone(), row: (ct.to_string(), xml.to_string(), "Child"), unread: bad });
            if bad {
                continue;
            }
            match element {
                Some(b) => self.walk(b(), c, &at, unread, out, note),
                None => {
                    // A simple element: its text is the value.
                    for (j, n) in c.children.iter().enumerate() {
                        if let Node::Text(t) = n {
                            for (st, token) in self.token_rows(value, ct, t) {
                                out.push(Occurrence { path: format!("{at}/#text[{j}]"), row: (st.to_string(), token, "Token"), unread: false });
                            }
                        }
                    }
                }
            }
        }
    }

    /// The token rows a value `text` of the Rust type `value` holds: the token of a token
    /// enum, or for a union every member that lists the text as a token (the generator
    /// writes a union's value as a token of each member that lists it), and for a list
    /// each item so.
    fn token_rows(&self, value: &str, owner: &str, text: &str) -> Vec<(&'static str, String)> {
        if let Some(t) = pick(&self.tokens, value, owner, |t| t.st) {
            return if t.tokens.contains(&text) { vec![(t.st, text.to_string())] } else { Vec::new() };
        }
        let Some(u) = pick(&self.unions, value, owner, |u| u.st) else { return Vec::new() };
        let items: Vec<&str> = if u.list { text.split_whitespace().collect() } else { vec![text] };
        let mut out = Vec::new();
        for item in items {
            for m in u.members {
                if let UnionMember::Token(t) = m
                    && t.tokens.contains(&item)
                {
                    out.push((t.st, item.to_string()));
                }
            }
        }
        out
    }

    /// The record as JSON: `[owner, xml, kind, read, write]` per row, sorted.
    pub fn to_json(&self) -> String {
        let lines: Vec<String> = self
            .rows
            .iter()
            .map(|((o, x, k), j)| format!("[{}, {}, \"{k}\", {}, {}]", json_string(o), json_string(x), j.read, j.write))
            .collect();
        format!("[\n{}\n]\n", lines.join(",\n"))
    }
}

/// The binding a value's Rust type names. A name two namespaces share is told apart by
/// the path's prefix, else by the owner's.
fn pick<'a, T>(table: &'a HashMap<&'static str, Vec<T>>, value: &str, owner: &str, st: impl Fn(&T) -> &'static str) -> Option<&'a T> {
    let last = value.rsplit("::").next().unwrap_or(value);
    let candidates = table.get(last)?;
    let prefix = value.rsplit_once("::").map(|(p, _)| p.rsplit("::").next().unwrap_or(p)).or_else(|| owner.split_once(':').map(|(p, _)| p));
    match candidates.as_slice() {
        [one] => Some(one),
        many => many.iter().find(|t| prefix.is_some_and(|p| st(t).split_once(':').is_some_and(|(q, _)| q == p))),
    }
}

/// The declaration that reads a child element.
struct Declared {
    /// The XML name the binding declares.
    xml: &'static str,
    /// The binding of the element's type, for a complex element.
    element: Option<fn() -> TypeBinding>,
    /// The value's Rust type, for a simple element.
    value: &'static str,
}

/// The markup compatibility namespace.
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The branch of an `mc:AlternateContent` the model's reader selects, with its index:
/// the first `mc:Choice` whose required prefixes are all modelled, else the
/// `mc:Fallback` (ECMA-376 Part 3). A prefix is resolved as the model understands it
/// (`schema::understood_uri`), as the instances declare every prefix with its usual URI.
fn selected_branch(alternate: &Element) -> Option<(usize, &Element)> {
    let branches = || {
        alternate.children.iter().enumerate().filter_map(|(j, n)| match n {
            Node::Element(b) if b.name.ns == MC => Some((j, b)),
            _ => None,
        })
    };
    let requires = Name { ns: String::new(), local: "Requires".into() };
    branches()
        .find(|(_, b)| {
            b.name.local == "Choice"
                && b.attributes.get(&requires).is_some_and(|r| r.split_whitespace().all(|p| schema::understood_uri(p).is_some()))
        })
        .or_else(|| branches().find(|(_, b)| b.name.local == "Fallback"))
}

/// The field of `binding`, or the variant of its choice, that reads the child `e`. Where
/// several variants share its name, the first whose type declares every child element of
/// `e`, as the reader picks one.
fn resolve_child(binding: TypeBinding, e: &Element) -> Option<Declared> {
    let name = &e.name;
    for f in binding.fields {
        match f.kind {
            FieldKind::Child if name_of(f.xml) == *name => return Some(Declared { xml: f.xml, element: f.element, value: f.value }),
            FieldKind::Choice => {
                let Some(c) = f.choice else { continue };
                let named: Vec<_> = c().variants.iter().filter(|v| name_of(v.xml) == *name).collect();
                let children: Vec<(String, String)> = e
                    .children
                    .iter()
                    .filter_map(|n| match n {
                        Node::Element(c) => Some((c.name.ns.clone(), c.name.local.clone())),
                        _ => None,
                    })
                    .collect();
                let chosen = named
                    .iter()
                    .find(|v| v.element(EXTENSIONS).is_some_and(|b| b().declares_children(&children)))
                    .or(named.first());
                if let Some(v) = chosen {
                    return Some(Declared { xml: v.xml, element: v.element(EXTENSIONS), value: v.value });
                }
            }
            _ => {}
        }
    }
    None
}

/// A binding's `prefix:local` or `local` as a namespace-qualified name.
fn name_of(qname: &str) -> Name {
    match qname.split_once(':') {
        Some((p, l)) => Name { ns: typecore_ooxml::uri_of(p).unwrap_or(p).to_string(), local: l.to_string() },
        None => Name { ns: String::new(), local: qname.to_string() },
    }
}

/// Whether a difference at `diff` (a path as `typecore_ooxml_compare::diff` prints it) touches the
/// occurrence at `at`. An attribute difference names one attribute; a child mismatch at
/// `{parent}/[i]` stops the comparison of that element, so every child from `i` on is
/// unproven; an element mismatch covers the element and everything under it.
fn lands_on(diff: &str, at: &str) -> bool {
    if diff.contains("/@") {
        return diff == at;
    }
    if let Some(parent) = diff.strip_suffix(']').and_then(|d| d.rsplit_once("/[")).map(|(p, _)| p) {
        let Some(i) = diff.rsplit_once("/[").and_then(|(_, n)| n.strip_suffix(']')).and_then(|n| n.parse::<usize>().ok()) else {
            return false;
        };
        let Some(rest) = at.strip_prefix(parent).and_then(|r| r.strip_prefix('/')) else {
            return false;
        };
        let segment = rest.split('/').next().unwrap_or(rest);
        return segment
            .rsplit_once('[')
            .and_then(|(_, n)| n.strip_suffix(']'))
            .and_then(|n| n.parse::<usize>().ok())
            .is_some_and(|j| j >= i);
    }
    at == diff || at.strip_prefix(diff).is_some_and(|r| r.starts_with('/'))
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::lands_on;

    #[test]
    fn a_difference_lands_on_the_rows_it_leaves_unproven() {
        assert!(lands_on("/sld/cSld[0]/@name", "/sld/cSld[0]/@name"));
        assert!(!lands_on("/sld/cSld[0]/@name", "/sld/cSld[0]/@other"));
        assert!(lands_on("/sld/cSld[0]/[2]", "/sld/cSld[0]/spTree[3]/@x"));
        assert!(lands_on("/sld/cSld[0]/[2]", "/sld/cSld[0]/bg[2]"));
        assert!(!lands_on("/sld/cSld[0]/[2]", "/sld/cSld[0]/bg[1]"));
        assert!(!lands_on("/sld/cSld[0]/[2]", "/sld/cSld[0]/@name"));
        assert!(lands_on("/sld/cSld[0]/bg[1]", "/sld/cSld[0]/bg[1]/bgPr[0]"));
        assert!(!lands_on("/sld/cSld[0]/bg[1]", "/sld/cSld[0]/bg[11]"));
    }
}
