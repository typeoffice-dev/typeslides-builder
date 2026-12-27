//! `raise`, the expansion run backwards: a tree of registered components offered as a
//! library call with the residue it needs in its `shape` (`docs/design/agent-authoring.md`,
//! component tiers and entry points). A call is offered only when its expansion gives the node back.
//! A contract's call names its design: every design of the contract, values designs included,
//! is a candidate, and of those that give the node back the one whose call states the least
//! is offered, the default design first among equals (`docs/design/component-model.md`,
//! import).

#[cfg(test)]
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

use super::merge::residue;
use super::raise_chart::chart_call;
use super::raise_table::table;
use crate::Registry;
use crate::contract::DESIGN_PROP;
use crate::convenience;
use crate::meta::{PropSource, Record, library_records};
use serde_json::Value;
use typecore_registry::node::{Child, ElementPath, FastBuild, Node, Prop};

/// A library component a node may be raised to, with the values its expansion fixes in the
/// form a node is compared in.
pub(crate) struct Candidate {
    record: &'static Record,
    fixed: BTreeMap<String, Prop>,
}

/// The candidates of each component a library call expands to, the one that fixes the most
/// first.
pub(crate) type Candidates = HashMap<&'static str, Vec<Candidate>, FastBuild>;

impl Registry {
    /// The library call that expands to `node`, with the residue that makes it equal,
    /// when one does: the library components whose expansion is `node`'s component and
    /// whose fixed values `node` states are tried, the more specific first, and one is
    /// offered only when its expansion equals `node` once both have their convenience props
    /// resolved.
    pub fn raise(&self, node: &Node) -> Option<Node> {
        let candidates = self.candidates(&node.component);
        let (chart, frame) = (node.component == "Chart", node.component == "GraphicFrame");
        // A component no library call expands to is offered none, its props left unread.
        if candidates.is_empty() && !chart && !frame {
            return None;
        }
        // The node's own props tell whether a call may stand for it: its children are read
        // only where one may.
        let props = self.props_as(node, true);
        if chart {
            let (record, lifted) = chart_call(&props)?;
            let target = self.with_props(node, props, true);
            return self.raise_with(record, node, &target, lifted);
        }
        let is_table = frame && table(&props).is_some();
        let stated: Vec<&Candidate> = candidates
            .iter()
            .filter(|c| contains(&props, &c.fixed))
            .collect();
        if !is_table && stated.is_empty() {
            return None;
        }
        let target = self.with_props(node, props, true);
        if is_table && let Some(call) = self.raise_table(node, &target) {
            return Some(call);
        }
        stated
            .into_iter()
            .find_map(|c| self.raise_as(c.record, node, &target))
    }

    /// The library components whose expansion is a `component` that fixes a value, the one
    /// that fixes the most first; read from the library's records on first use.
    fn candidates(&self, component: &str) -> &[Candidate] {
        let all = self.candidates.get_or_init(|| {
            let mut all = Candidates::default();
            for record in library_records() {
                // An alias tag names a component a deck writes under its own tag.
                if self.is_library(record.name)
                    && self.alias(record.name).is_none()
                    && let Some(component) = record.expands_to
                    && let Some(fixed) = self.fixed_by(record, component)
                {
                    let of = all.entry(component).or_default();
                    of.push(Candidate { record, fixed });
                }
            }
            for of in all.values_mut() {
                of.sort_by_key(|c| Reverse(c.record.fixes.len()));
            }
            all
        });
        all.get(component).map_or(&[], Vec::as_slice)
    }

    /// The values `record` fixes in its expansion, a `component`, their conveniences
    /// resolved; `None` where it fixes none.
    fn fixed_by(&self, record: &Record, component: &str) -> Option<BTreeMap<String, Prop>> {
        if record.fixes.is_empty() {
            return None;
        }
        let mut fixed = BTreeMap::new();
        for (path, json) in record.fixes {
            let value = serde_json::from_str::<Value>(json).ok()?;
            insert(&mut fixed, path, json_prop(&value));
        }
        convenience::expand(self.ct_of(component)?, &fixed).ok()
    }

    /// `node` as `record` with its residue, when that expands back to `target`.
    fn raise_as(&self, record: &Record, node: &Node, target: &Node) -> Option<Node> {
        self.raise_with(record, node, target, lifted_props(record, target))
    }

    /// `node` as `record` called with `lifted` and the residue that makes it equal, when
    /// that expands back to `target`: for a contract's tag, in each of its designs that does,
    /// the one whose call states the least, the default design first among equals. A values
    /// design's call leaves out what its values lay under the call.
    pub(super) fn raise_with(
        &self,
        record: &Record,
        node: &Node,
        target: &Node,
        lifted: BTreeMap<String, Prop>,
    ) -> Option<Node> {
        let Some(contract) = self.contract(record.name) else {
            return self.raise_in(record, node, target, lifted);
        };
        least(self.designs(contract.id).into_iter().filter_map(|design| {
            let mut probe = Node::new(record.name);
            probe
                .props
                .insert(DESIGN_PROP.to_string(), Prop::String(design.id.to_string()));
            let chosen = self.chosen(&probe, self.newest_pins())?.ok()?;
            let mut props = without_values(lifted.clone(), &chosen.values);
            props.insert(DESIGN_PROP.to_string(), Prop::String(design.id.to_string()));
            self.raise_in(record, node, target, props)
        }))
    }

    /// [`raise_with`](Self::raise_with) through the design `lifted` names, or the one a call
    /// without `design` draws through.
    fn raise_in(
        &self,
        record: &Record,
        node: &Node,
        target: &Node,
        lifted: BTreeMap<String, Prop>,
    ) -> Option<Node> {
        // The call's children: the node's own, or the content of its one paragraph for a
        // component that puts its children in a paragraph of its own.
        let mut forms = vec![node.children.clone()];
        if let [Child::Node(p)] = node.children.as_slice()
            && p.component == "P"
            && p.props.is_empty()
        {
            forms.push(p.children.clone());
        }
        forms.into_iter().find_map(|children| {
            let bare = Node {
                component: record.name.to_string(),
                key: node.key.clone(),
                props: lifted.clone(),
                children,
                source: node.source.clone(),
                call_stack: node.call_stack.clone(),
                map_items: node.map_items.clone(),
                path: node.path.clone(),
            };
            let raw = self.expand(&bare).ok()?;
            let expanded = self.normalized(&raw);
            if expanded.children != target.children {
                return None;
            }
            let mut call = bare;
            let rest = self.rest_of(&raw, &expanded, target);
            if !rest.is_empty() {
                // The residue goes in `shape`, which a component without one cannot take.
                if !declares(record, "shape") {
                    return None;
                }
                call.props.insert("shape".to_string(), Prop::Object(rest));
            }
            let back = self.normalized(&self.expand(&call).ok()?);
            (back == *target).then_some(call)
        })
    }

    /// The residue that merged over `raw`, a node an expansion writes, gives `target`; `expanded`
    /// and `target` are normalized ([`Registry::normalized`]). It is taken between the canonical
    /// forms and laid on the expansion as it is merged into: where that writes a list of one
    /// item, the residue holds the merged list whole, since a merge replaces a list.
    pub(crate) fn rest_of(
        &self,
        raw: &Node,
        expanded: &Node,
        target: &Node,
    ) -> BTreeMap<String, Prop> {
        match materialise(
            &Prop::Object(self.resolved(raw).props),
            Prop::Object(residue(&expanded.props, &target.props)),
        ) {
            Prop::Object(rest) => rest,
            // An object laid on an object is an object.
            _ => BTreeMap::new(),
        }
    }

    /// `node` and its children with their convenience props resolved, `null`s taken out
    /// and their schema props in one of the forms that write the same XML
    /// ([`Registry::canonical_props`]); where a node was written is not part of what it is.
    pub fn normalized(&self, node: &Node) -> Node {
        self.normalized_as(node, true)
    }

    /// [`Registry::normalized`] without the canonical form: the props as they are merged
    /// into, conveniences resolved and `null`s taken out.
    pub(super) fn resolved(&self, node: &Node) -> Node {
        self.normalized_as(node, false)
    }

    fn normalized_as(&self, node: &Node, canonical: bool) -> Node {
        self.with_props(node, self.props_as(node, canonical), canonical)
    }

    /// The props of `node` as [`normalized`](Self::normalized) states them, or as
    /// [`resolved`](Self::resolved) does where they are not `canonical`.
    fn props_as(&self, node: &Node, canonical: bool) -> BTreeMap<String, Prop> {
        #[cfg(test)]
        NODES_NORMALISED.with(|n| n.set(n.get() + 1));
        let props = super::strip_nulls(node.props.clone());
        match self.ct_of(&node.component) {
            Some(ct) => {
                let mut props = convenience::expand(ct, &props).unwrap_or(props);
                if canonical {
                    self.canonical_props(ct, &mut props);
                }
                props
            }
            // A component whose props are a schema type's beside its own (a chart's chart
            // space) takes that type's form.
            None => match self.meta(&node.component).map(|m| m.props) {
                Some(PropSource::DeclaredOver { over, .. }) if canonical => {
                    let mut props = props;
                    self.canonical_props(over, &mut props);
                    props
                }
                _ => props,
            },
        }
    }

    /// `node` with `props`, its own in the form asked for, and its children in that form.
    fn with_props(&self, node: &Node, props: BTreeMap<String, Prop>, canonical: bool) -> Node {
        Node {
            component: node.component.clone(),
            key: node.key.clone(),
            props,
            children: node
                .children
                .iter()
                .map(|c| match c {
                    Child::Node(n) => Child::from(self.normalized_as(n, canonical)),
                    text => text.clone(),
                })
                .collect(),
            source: None,
            call_stack: Vec::new(),
            path: ElementPath::default(),
            map_items: Vec::new(),
        }
    }
}

/// `props` without what `values` (a values design's, `(prop, JSON value)`) lays under a call.
pub(super) fn without_values(
    mut props: BTreeMap<String, Prop>,
    values: &[(&str, &str)],
) -> BTreeMap<String, Prop> {
    for (name, json) in values {
        let Ok(value) = serde_json::from_str::<Value>(json) else {
            continue;
        };
        if props.get(*name) == Some(&json_prop(&value)) {
            props.remove(*name);
        }
    }
    props
}

/// Of `calls`, the one that states the least, the first among equals.
pub(super) fn least(calls: impl Iterator<Item = Node>) -> Option<Node> {
    calls.min_by_key(stated)
}

/// How much a raised call states: the text of its props but its design, which every call of a
/// contract writes.
fn stated(call: &Node) -> usize {
    call.props
        .iter()
        .filter(|(name, _)| name.as_str() != DESIGN_PROP)
        .map(|(name, value)| name.len() + format!("{value:?}").len())
        .sum()
}

/// `rest`, a residue of canonical values, as it merges into `raw`: an object merges key by
/// key, and where `raw` holds a list of one item the residue holds the list with the
/// residue merged into its item.
pub(super) fn materialise(raw: &Prop, rest: Prop) -> Prop {
    match (raw, rest) {
        (Prop::Object(b), Prop::Object(r)) => Prop::Object(
            r.into_iter()
                .map(|(k, v)| {
                    let v = match (b.get(&k), v) {
                        (_, Prop::Null) => Prop::Null,
                        (Some(inner), v) => materialise(inner, v),
                        (None, v) => v,
                    };
                    (k, v)
                })
                .collect(),
        ),
        (Prop::List(items), Prop::Object(r)) if items.len() == 1 => {
            Prop::List(vec![merged(&items[0], Prop::Object(r))])
        }
        (_, other) => other,
    }
}

/// `raw` with the canonical residue `rest` merged into it, lists of one item merged into
/// their item.
fn merged(raw: &Prop, rest: Prop) -> Prop {
    match (raw, rest) {
        (Prop::Object(b), Prop::Object(r)) => {
            let mut out = b.clone();
            for (k, v) in r {
                if v == Prop::Null {
                    out.remove(&k);
                    continue;
                }
                let v = match out.get(&k) {
                    Some(inner) => merged(inner, v),
                    None => super::strip_nulls(BTreeMap::from([(k.clone(), v)]))
                        .remove(&k)
                        .unwrap_or(Prop::Null),
                };
                out.insert(k, v);
            }
            Prop::Object(out)
        }
        (Prop::List(items), Prop::Object(r)) if items.len() == 1 => {
            Prop::List(vec![merged(&items[0], Prop::Object(r))])
        }
        (_, other) => other,
    }
}

/// Whether `record` declares the prop `name`.
fn declares(record: &Record, name: &str) -> bool {
    match record.props {
        PropSource::Declared(p) | PropSource::DeclaredOver { declared: p, .. } => {
            p.iter().any(|m| m.name == name)
        }
        PropSource::Schema(_) => false,
    }
}

/// The props a record declares that `target` states in its placeholder: its type and
/// index, which a placeholder component takes as props rather than fixing.
fn lifted_props(record: &Record, target: &Node) -> BTreeMap<String, Prop> {
    let declared: Vec<&str> = match record.props {
        PropSource::Declared(p) | PropSource::DeclaredOver { declared: p, .. } => {
            p.iter().map(|m| m.name).collect()
        }
        PropSource::Schema(_) => Vec::new(),
    };
    let mut out = BTreeMap::new();
    let ph = at(&target.props, &["nvSpPr", "nvPr", "ph"]);
    for name in ["type", "idx"] {
        if declared.contains(&name)
            && let Some(Prop::Object(ph)) = ph
            && let Some(v) = ph.get(name)
        {
            out.insert(name.to_string(), v.clone());
        }
    }
    out
}

pub(super) fn at<'p>(props: &'p BTreeMap<String, Prop>, path: &[&str]) -> Option<&'p Prop> {
    let (first, rest) = path.split_first()?;
    let here = props.get(*first)?;
    if rest.is_empty() {
        return Some(here);
    }
    match here {
        Prop::Object(o) => at(o, rest),
        _ => None,
    }
}

/// Puts `value` at the dotted `path` of `props`.
fn insert(props: &mut BTreeMap<String, Prop>, path: &str, value: Prop) {
    match path.split_once('.') {
        None => {
            props.insert(path.to_string(), value);
        }
        Some((head, rest)) => {
            let entry = props
                .entry(head.to_string())
                .or_insert_with(|| Prop::Object(BTreeMap::new()));
            if let Prop::Object(inner) = entry {
                insert(inner, rest, value);
            }
        }
    }
}

/// Whether `props` holds every leaf `wanted` holds.
fn contains(props: &BTreeMap<String, Prop>, wanted: &BTreeMap<String, Prop>) -> bool {
    wanted.iter().all(|(k, w)| match (props.get(k), w) {
        (Some(Prop::Object(p)), Prop::Object(w)) => contains(p, w),
        (Some(p), w) => p == w,
        (None, _) => false,
    })
}

/// A JSON value as a prop.
pub(crate) fn json_prop(value: &Value) -> Prop {
    match value {
        Value::Null => Prop::Null,
        Value::Bool(b) => Prop::Bool(*b),
        Value::Number(n) => Prop::Number(n.as_f64().unwrap_or_default()),
        Value::String(s) => Prop::String(s.clone()),
        Value::Array(a) => Prop::List(a.iter().map(json_prop).collect()),
        Value::Object(o) => {
            Prop::Object(o.iter().map(|(k, v)| (k.clone(), json_prop(v))).collect())
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many nodes [`Registry::normalized`] and [`Registry::resolved`] visited on this
    /// thread, for the tests that hold the work of a rewrite's proof to the size of the tree.
    pub(crate) static NODES_NORMALISED: Cell<usize> = const { Cell::new(0) };
}
