//! `raise`, the expansion run backwards: a tree of registered components offered as a
//! library call with the residue it needs in its `shape` (`docs/design/agent-authoring.md`,
//! component tiers and entry points). A call is offered only when its expansion gives the node back.
//! A contract's call names its design: every design of the contract, values designs included,
//! is a candidate, and of those that give the node back the one whose call states the least
//! is offered, the default design first among equals (`docs/design/component-model.md`,
//! import).

use std::collections::BTreeMap;

use super::merge::residue;
use crate::Registry;
use crate::contract::DESIGN_PROP;
use crate::convenience;
use crate::meta::{PropSource, Record, library_records};
use typecore_registry::node::{Child, ElementPath, Node, Prop};

impl Registry {
    /// The library call that expands to `node`, with the residue that makes it equal,
    /// when one does: the library components whose expansion is `node`'s component and
    /// whose fixed values `node` states are tried, the more specific first, and one is
    /// offered only when its expansion equals `node` once both have their convenience props
    /// resolved.
    pub fn raise(&self, node: &Node) -> Option<Node> {
        let records: Vec<&Record> = library_records()
            .iter()
            .filter(|r| r.expands_to == Some(node.component.as_str()) && !r.fixes.is_empty())
            // An alias tag names a component a deck writes under its own tag.
            .filter(|r| self.is_library(r.name) && self.alias(r.name).is_none())
            .collect();
        // A component no library call expands to is offered none, its tree left unread.
        if records.is_empty() && node.component != "Chart" && node.component != "GraphicFrame" {
            return None;
        }
        let target = self.normalized(node);
        if node.component == "Chart" {
            let (record, lifted) = chart_call(&target)?;
            return self.raise_with(record, node, &target, lifted);
        }
        if node.component == "GraphicFrame"
            && let Some(call) = self.raise_table(node, &target)
        {
            return Some(call);
        }
        let mut candidates: Vec<&Record> = records
            .into_iter()
            .filter(|r| self.states_fixes(r, &target))
            .collect();
        candidates.sort_by_key(|r| std::cmp::Reverse(r.fixes.len()));
        candidates
            .into_iter()
            .find_map(|r| self.raise_as(r, node, &target))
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

    /// Whether `target`, normalized, states every value `record` fixes.
    fn states_fixes(&self, record: &Record, target: &Node) -> bool {
        let mut fixed = BTreeMap::new();
        for (path, json) in record.fixes {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
                return false;
            };
            insert(&mut fixed, path, json_prop(&value));
        }
        let Some(ct) = self.ct_of(&target.component) else {
            return false;
        };
        let Ok(fixed) = convenience::expand(ct, &fixed) else {
            return false;
        };
        contains(&target.props, &fixed)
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
        #[cfg(test)]
        NODES_NORMALISED.with(|n| n.set(n.get() + 1));
        let props = super::strip_nulls(node.props.clone());
        let props = match self.ct_of(&node.component) {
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
        };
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
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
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

/// The library chart a chart node is a candidate for, with the props its data gives: the
/// one chart group of its plot area names the component (`barChart` a `BarChart`), the
/// first series' categories its `categories`, each series' name and values its `series`,
/// and the bar direction and grouping, the title and the legend side its props of those
/// names. The residue holds the rest; [`Registry::raise`] offers the call only when it
/// expands back to the node.
fn chart_call(target: &Node) -> Option<(&'static Record, BTreeMap<String, Prop>)> {
    let Some(Prop::Object(plot)) = at(&target.props, &["chart", "plotArea"]) else {
        return None;
    };
    let groups: Vec<(&String, &Prop)> = plot.iter().filter(|(k, _)| k.ends_with("Chart")).collect();
    let [(kind, group)] = groups[..] else {
        return None;
    };
    let name = match kind.as_str() {
        "barChart" => "BarChart",
        "lineChart" => "LineChart",
        "pieChart" | "doughnutChart" => "PieChart",
        "areaChart" => "AreaChart",
        _ => return None,
    };
    let record = library_records().iter().find(|r| r.name == name)?;
    // An import reads a chart group, which may repeat, as a list.
    let group = match group {
        Prop::List(items) if items.len() == 1 => &items[0],
        one => one,
    };
    let Prop::Object(group) = group else {
        return None;
    };
    let list = match group.get("ser")? {
        Prop::List(items) => items.iter().collect::<Vec<_>>(),
        one => vec![one],
    };
    let mut series = Vec::new();
    let mut categories = None;
    for ser in list {
        let Prop::Object(ser) = ser else { return None };
        if categories.is_none() {
            categories = Some(cache(ser.get("cat")?)?);
        }
        let name = cache(ser.get("tx")?)?.into_iter().next()?;
        let values = cache(ser.get("val")?)?
            .into_iter()
            .map(|v| match v {
                Prop::String(s) => match s.parse::<f64>() {
                    Ok(n) if typecore_registry::units::number(n) == s => Prop::Number(n),
                    _ => Prop::String(s),
                },
                other => other,
            })
            .collect();
        let mut one = BTreeMap::from([
            ("name".to_string(), name),
            ("values".to_string(), Prop::List(values)),
        ]);
        if let Some(color) = ser.get("spPr").and_then(series_color) {
            one.insert("color".into(), color);
        }
        series.push(Prop::Object(one));
    }
    let mut lifted = BTreeMap::from([
        ("categories".to_string(), Prop::List(categories?)),
        ("series".to_string(), Prop::List(series)),
    ]);
    let value = |path: &[&str]| -> Option<Prop> {
        match at(group, path)? {
            Prop::Object(o) => o.get("val").cloned(),
            other => Some(other.clone()),
        }
    };
    if name == "BarChart" {
        if let Some(d) = value(&["barDir"]) {
            lifted.insert("direction".into(), d);
        }
        if let Some(g) = value(&["grouping"]) {
            lifted.insert("grouping".into(), g);
        }
    }
    // Data labels as the library writes them for `dataLabels`: on for a pie unless it
    // has none, off for the others unless they are written so.
    let labels_on = group.get("dLbls") == Some(&library_labels());
    let pie = name == "PieChart";
    if labels_on != pie || (pie && group.contains_key("dLbls") && !labels_on) {
        lifted.insert("dataLabels".into(), Prop::Bool(labels_on));
    }
    if kind == "doughnutChart" {
        lifted.insert("doughnut".into(), Prop::Bool(true));
        if let Some(h) = value(&["holeSize"]) {
            lifted.insert("holeSize".into(), h);
        }
    }
    let chart = match target.props.get("chart") {
        Some(Prop::Object(c)) => c,
        _ => return None,
    };
    let title = at(chart, &["title", "tx", "rich", "p"]).and_then(|p| {
        let p = match p {
            Prop::List(items) if items.len() == 1 => &items[0],
            Prop::List(_) => return None,
            one => one,
        };
        let Prop::Object(p) = p else { return None };
        let runs = match p.get("r")? {
            Prop::List(items) => items.clone(),
            one => vec![one.clone()],
        };
        let text: Option<String> = runs
            .iter()
            .map(|r| match r {
                Prop::Object(o) => match o.get("t") {
                    Some(Prop::String(t)) => Some(t.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        text
    });
    if let Some(t) = title {
        lifted.insert("title".into(), Prop::String(t));
    }
    match at(chart, &["legend", "legendPos"]) {
        Some(Prop::Object(o)) => {
            if let Some(v) = o.get("val") {
                lifted.insert("legend".into(), v.clone());
            }
        }
        _ if !chart.contains_key("legend") => {
            lifted.insert("legend".into(), Prop::Bool(false));
        }
        _ => {}
    }
    Some((record, lifted))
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

/// A series' shape properties as the color the library writes them from (`spPr: { fill }`):
/// a solid fill of a scheme slot or of an RGB color and nothing else.
fn series_color(sp_pr: &Prop) -> Option<Prop> {
    let Prop::Object(sp) = sp_pr else { return None };
    let [(kind, fill)] = sp.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    let Prop::Object(fill) = fill else {
        return None;
    };
    if kind != "solidFill" {
        return None;
    }
    let [(model, value)] = fill.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    let Prop::Object(value) = value else {
        return None;
    };
    let [(attr, Prop::String(v))] = value.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    match (model.as_str(), attr.as_str()) {
        ("schemeClr", "val") => Some(Prop::Object(BTreeMap::from([(
            "scheme".to_string(),
            Prop::String(v.clone()),
        )]))),
        ("srgbClr", "val") => Some(Prop::String(format!("#{v}"))),
        _ => None,
    }
}

/// The data labels the library writes for `dataLabels`, in canonical form.
fn library_labels() -> Prop {
    let off = || Prop::Object(BTreeMap::from([("val".to_string(), Prop::Bool(false))]));
    Prop::Object(BTreeMap::from([
        ("showBubbleSize".to_string(), off()),
        ("showCatName".to_string(), off()),
        ("showLegendKey".to_string(), off()),
        ("showPercent".to_string(), off()),
        ("showSerName".to_string(), off()),
        (
            "showVal".to_string(),
            Prop::Object(BTreeMap::from([("val".to_string(), Prop::Bool(true))])),
        ),
    ]))
}

/// The points of a series reference's cache (`strRef.strCache`, `numRef.numCache`) or
/// literal (`strLit`, `numLit`), or its plain value (`v`), in index order, as strings.
fn cache(reference: &Prop) -> Option<Vec<Prop>> {
    let Prop::Object(r) = reference else {
        return None;
    };
    if let Some(v) = r.get("v") {
        return Some(vec![v.clone()]);
    }
    let points = [
        &["strRef", "strCache"][..],
        &["numRef", "numCache"],
        &["strLit"],
        &["numLit"],
    ]
    .iter()
    .find_map(|path| at(r, path))?;
    let Prop::Object(points) = points else {
        return None;
    };
    let list = match points.get("pt") {
        Some(Prop::List(items)) => items.iter().collect::<Vec<_>>(),
        Some(one) => vec![one],
        None => Vec::new(),
    };
    let mut indexed: Vec<(i64, Prop)> = Vec::new();
    for pt in list {
        let Prop::Object(pt) = pt else { return None };
        let idx = match pt.get("idx")? {
            Prop::Number(n) => *n as i64,
            Prop::String(s) => s.parse().ok()?,
            _ => return None,
        };
        let v = match pt.get("v")? {
            Prop::String(s) => Prop::String(s.clone()),
            Prop::Number(n) => Prop::String(typecore_registry::units::number(*n)),
            _ => return None,
        };
        indexed.push((idx, v));
    }
    indexed.sort_by_key(|(i, _)| *i);
    // A gap in the cache is a point the library cannot leave out.
    if indexed
        .iter()
        .enumerate()
        .any(|(i, (idx, _))| *idx != i as i64)
    {
        return None;
    }
    Some(indexed.into_iter().map(|(_, v)| v).collect())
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

fn at<'p>(props: &'p BTreeMap<String, Prop>, path: &[&str]) -> Option<&'p Prop> {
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
pub(crate) fn json_prop(value: &serde_json::Value) -> Prop {
    match value {
        serde_json::Value::Null => Prop::Null,
        serde_json::Value::Bool(b) => Prop::Bool(*b),
        serde_json::Value::Number(n) => Prop::Number(n.as_f64().unwrap_or_default()),
        serde_json::Value::String(s) => Prop::String(s.clone()),
        serde_json::Value::Array(a) => Prop::List(a.iter().map(json_prop).collect()),
        serde_json::Value::Object(o) => {
            Prop::Object(o.iter().map(|(k, v)| (k.clone(), json_prop(v))).collect())
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many nodes [`Registry::normalized`] and [`Registry::resolved`] visited on this
    /// thread, for the tests that hold the work of a rewrite's proof to the size of the tree.
    pub(crate) static NODES_NORMALISED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
