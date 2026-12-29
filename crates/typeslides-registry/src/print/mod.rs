//! A deck as the component tree a TSX deck evaluates to: the inverse of
//! [`build_deck`](crate::build_deck).
//!
//! The presentation holds its masters (each with its theme and layouts), the notes and
//! handout masters, its settings parts, its comment authors and its slides, in sections
//! when it has them. A slide-like part's shapes are its children and the rest of its
//! common slide data, the shape tree's own properties included, is its `cSld` prop. A
//! graphic frame that shows a chart becomes a `Chart` with the chart part's props and its
//! chart style, chart colors, user shapes and theme override parts as children, one that shows
//! an extended chart an `ExtendedChart` holding its style, colors and theme override parts, and
//! one that shows a diagram a `Diagram` holding the diagram's parts; all keep the frame as
//! `graphicFrame`. A shape tree's alternate content holds its branches' shapes as children.
//! A relationship attribute takes the target its part's relationship names, and a tag list
//! reference takes the list's names and values.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use typecore_model::parts::{Chart, ThemeOverride, Workbook};
use typecore_model::relationship::{ProductTarget, RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::{Bound, Element, FieldKind};
use typeslides_model::deck::{Deck, DocumentFile, PackageKind};
use typeslides_model::schema::{p, p188};

use sha2::{Digest, Sha256};

use crate::Registry;
use crate::deck::AuthorIndex;
use typecore_registry::keys::{self, KeyRules};
use typecore_registry::node::{Child, Node, Prop};
use typecore_registry::rels;
use typecore_registry::write::{ALTERNATE_CONTENT, Target, child_target, prop_name, prop_names};

mod comments;
mod modules;
mod references;
mod registry;

mod extended_chart;

pub use modules::{ModuleName, TSX_MODULES, TsxModule};

/// The list of preserved files, their hashes and where each was read.
pub(crate) const MANIFEST: &str = "preserved/manifest.json";

const CHART_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const DIAGRAM_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

/// The component tree of a deck, and what no component could carry.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckNodes {
    /// The `Presentation` node.
    pub root: Node,
    /// What could not be written as components, one line each.
    pub problems: Vec<String>,
    /// The files the tree's `Preserved` nodes name, by deck path.
    pub files: BTreeMap<String, Vec<u8>>,
}

struct Printer<'r> {
    registry: &'r Registry,
    deck: &'r Deck,
    /// What the import decides about the shape keys it gives.
    rules: &'r KeyRules,
    problems: Vec<String>,
    files: BTreeMap<String, Vec<u8>>,
    /// The part being printed, for the preserved files' provenance.
    part: String,
    /// Each preserved file: path, SHA-256, part and the type of the element it sits in.
    manifest: Vec<(String, String, String, String)>,
    /// The deck's comment authors by ID and by name, made when a comment first asks.
    authors: OnceCell<AuthorIndex>,
}

impl<'r> Printer<'r> {
    /// A printer of `deck` that has printed nothing.
    fn new(registry: &'r Registry, deck: &'r Deck, rules: &'r KeyRules) -> Self {
        Printer {
            registry,
            deck,
            rules,
            problems: Vec::new(),
            files: BTreeMap::new(),
            part: "presentation".into(),
            manifest: Vec::new(),
            authors: OnceCell::new(),
        }
    }
}

/// The hash `preserved/manifest.json` records for a preserved file: its SHA-256 in
/// lower-case hex.
pub fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The value a tag list reference takes: `{ name: value }` when its names stand in the order
/// an object writes them (ascending), else `[[name, value], ...]` in the list's own order,
/// which PowerPoint keeps as its tags' indexes.
fn tags_value(list: &p::TagList) -> Prop {
    let pairs: Vec<(String, Prop)> = list
        .tag
        .iter()
        .map(|t| {
            (
                t.name.clone().unwrap_or_default(),
                Prop::String(t.val.clone().unwrap_or_default()),
            )
        })
        .collect();
    // The writer puts an object's names in upper case and then in order, as PowerPoint
    // 16.114 saves them (`testing/powerpoint-probes/tag-case`), so the order an object
    // keeps is that of the upper-case names.
    if pairs
        .windows(2)
        .all(|w| w[0].0.to_uppercase() < w[1].0.to_uppercase())
    {
        Prop::Object(pairs.into_iter().collect())
    } else {
        Prop::List(
            pairs
                .into_iter()
                .map(|(name, value)| Prop::List(vec![Prop::String(name), value]))
                .collect(),
        )
    }
}

impl Printer<'_> {
    /// What a deck writes for each relationship of a part.
    fn targets(&self, rels: &[Relationship]) -> BTreeMap<String, Prop> {
        let unit = self.registry.product().units.map(|u| u.prefix);
        rels.iter()
            .map(|r| {
                let value = match &r.target {
                    RelTarget::Asset(path) if r.kind == RelKind::InkXml => {
                        Prop::String(format!("{}{path}", rels::INK_XML_PREFIX))
                    }
                    // A kind the product states before the file's path.
                    RelTarget::Asset(path)
                        if let Some(prefix) = self.registry.product().stated_rel_prefix(r.kind) =>
                    {
                        Prop::String(format!("{prefix}{path}"))
                    }
                    RelTarget::Asset(path) => Prop::String(path.clone()),
                    // A link to a file of the deck reads back as the file's path.
                    RelTarget::External(address) if r.kind == RelKind::Hyperlink => {
                        match rels::file_link_path(address, unit) {
                            Some(path) => Prop::String(path),
                            None => Prop::String(rels::external_value(address, unit)),
                        }
                    }
                    RelTarget::External(address) => {
                        Prop::String(rels::external_value(address, unit))
                    }
                    RelTarget::Internal(address) => Prop::String(address.clone()),
                    RelTarget::Product(ProductTarget::Unit(key)) => {
                        Prop::String(format!("slide:{key}"))
                    }
                    RelTarget::Chart(i) => Prop::String(format!("chart:{i}")),
                    RelTarget::ExtendedChart(i) => Prop::String(format!("chartex:{i}")),
                    RelTarget::Workbook => Prop::String("workbook:".into()),
                    RelTarget::Diagram(i) => Prop::String(format!("diagram:{i}")),
                    RelTarget::Product(ProductTarget::Part(i)) => match self.deck.tags.get(*i) {
                        Some(list) => tags_value(list),
                        None => Prop::String(format!("tags:{i}")),
                    },
                };
                // A media file states its relationship kind; the reader keeps it where the
                // attribute takes another kind.
                let value = match (rels::media_prefix(r.kind), value) {
                    (Some(prefix), Prop::String(target)) => {
                        Prop::String(format!("{prefix}{target}"))
                    }
                    (_, value) => value,
                };
                (r.id.clone(), value)
            })
            .collect()
    }

    /// The node an element of the model is written from.
    fn node<T: Element + Bound>(&mut self, value: &T, qname: &str, rels: &[Relationship]) -> Node {
        let ct = T::binding().ct;
        let xml = typecore_ooxml::write_fragment(value, qname);
        let targets = self.targets(rels);
        match self
            .registry
            .node_from_xml_preserving(ct, &xml, &targets, self.files.len() + 1)
        {
            Ok(read) => {
                self.problems.extend(read.problems);
                for file in read.preserved {
                    self.manifest.push((
                        file.path.clone(),
                        hex_sha256(file.xml.as_bytes()),
                        self.part.clone(),
                        file.parent,
                    ));
                    self.files.insert(file.path, file.xml.into_bytes());
                }
                read.node
            }
            Err(e) => {
                self.problems.push(format!("{qname}: {e}"));
                Node::new(self.registry.component_name(ct))
            }
        }
    }

    /// Relationships a part keeps that its XML names nowhere: no component writes them.
    fn unnamed(&mut self, part: &str, xml: &str, rels: &[Relationship]) {
        for r in rels {
            if !xml.contains(&format!("=\"{}\"", r.id)) {
                self.problems.push(format!(
                    "{part}: a {:?} relationship its XML does not name",
                    r.kind
                ));
            }
        }
    }

    /// The members of a shape tree or group node, as child nodes in order: what the
    /// reader wrote as child nodes, or the shape variant props of the group type.
    fn members(&mut self, group: &mut Node, ct: &str, rels: &[Relationship]) -> Vec<Child> {
        let Some(ty) = self.registry.type_of(ct) else {
            return Vec::new();
        };
        let names = prop_names(&ty);
        let choice_field = ty
            .fields
            .iter()
            .position(|f| f.kind == FieldKind::Choice && f.many);
        let Some(i) = choice_field else {
            return std::mem::take(&mut group.children);
        };
        // The component a variant prop's members are written as, unless a child node of it
        // fills another variant: a variant sharing its type with the child form stays a
        // prop.
        let registry = self.registry;
        let component_of = |name: &str| -> Option<String> {
            names.iter().find_map(|(n, t)| match t {
                Target::Variant(fi, j) if *fi == i && n == name => ty.fields[i]
                    .choice
                    .and_then(|c| c().variants[*j].element(crate::EXTENSIONS))
                    .map(|e| registry.component_name(e().ct))
                    .filter(|component| {
                        child_target(registry, &ty, component)
                            .map_or(true, |t| t == Target::Variant(i, *j))
                    }),
                _ => None,
            })
        };
        let mut members: Vec<Node> = Vec::new();
        let field = prop_name(ty.fields[i].field);
        if let Some(Prop::List(ordered)) = group.props.remove(&field) {
            let mut kept = Vec::new();
            for entry in ordered {
                let member = match &entry {
                    Prop::Object(o) => o.iter().next().and_then(|(variant, value)| {
                        component_of(variant).map(|component| (component, value.clone()))
                    }),
                    _ => None,
                };
                match member {
                    Some((component, value)) => {
                        let mut n = Node::new(component);
                        if let Prop::Object(props) = value {
                            n.props = props;
                        }
                        members.push(n);
                    }
                    None => kept.push(entry),
                }
            }
            if !kept.is_empty() {
                if !members.is_empty() {
                    self.problems.push(format!(
                        "{}: {} members written as props lose their place among its children",
                        self.part,
                        kept.len()
                    ));
                }
                group.props.insert(field.clone(), Prop::List(kept));
            }
        }
        let variants: Vec<String> = names
            .iter()
            .filter(|(_, t)| matches!(t, Target::Variant(fi, _) if *fi == i))
            .map(|(n, _)| n.clone())
            .collect();
        for variant in variants {
            let Some(component) = component_of(&variant) else {
                continue;
            };
            let Some(value) = group.props.remove(&variant) else {
                continue;
            };
            let items = match value {
                Prop::List(items) => items,
                single => vec![single],
            };
            for item in items {
                let mut n = Node::new(component.clone());
                if let Prop::Object(props) = item {
                    n.props = props;
                }
                members.push(n);
            }
        }
        let mut out: Vec<Child> = std::mem::take(&mut group.children);
        out.extend(members.into_iter().map(Child::from));
        out.into_iter()
            .map(|c| match c {
                Child::Node(n) => Child::from(self.shape(n.into_inner(), rels)),
                other => other,
            })
            .collect()
    }

    /// A shape as a deck writes it: a group with its members as children, a chart or a
    /// diagram frame as the component that makes its parts.
    fn shape(&mut self, mut node: Node, rels: &[Relationship]) -> Node {
        let group = self.registry.component_name("p:CT_GroupShape");
        let frame = self.registry.component_name("p:CT_GraphicalObjectFrame");
        if node.component == group {
            node.children = self.members(&mut node, "p:CT_GroupShape", rels).into();
            return node;
        }
        // Each branch of alternate content in a shape tree holds shapes, as a group does.
        if node.component == ALTERNATE_CONTENT {
            for branch in &mut node.children {
                if let Child::Node(b) = branch {
                    b.children = self.members(b, "p:CT_GroupShape", rels).into();
                }
            }
            return node;
        }
        if node.component != frame {
            return node;
        }
        let data = match node.props.get("graphic") {
            Some(Prop::Object(g)) => match g.get("graphicData") {
                Some(Prop::Object(d)) => d.clone(),
                _ => return node,
            },
            _ => return node,
        };
        let uri = match data.get("uri") {
            Some(Prop::String(u)) => u.clone(),
            _ => return node,
        };
        let index_of = |value: Option<&Prop>, prefix: &str| -> Option<usize> {
            match value {
                Some(Prop::String(s)) => s.strip_prefix(prefix)?.parse().ok(),
                _ => None,
            }
        };
        // The graphic data's content repeats, so each variant prop is a list.
        let objects: Vec<&BTreeMap<String, Prop>> = data
            .values()
            .flat_map(|v| match v {
                Prop::Object(o) => vec![o],
                Prop::List(items) => items
                    .iter()
                    .filter_map(|i| match i {
                        Prop::Object(o) => Some(o),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            })
            .collect();
        if uri == CHART_URI {
            let chart_ref = objects.iter().find_map(|o| o.get("rId"));
            let Some(i) = index_of(chart_ref, "chart:") else {
                return node;
            };
            let Some(chart) = self.deck.charts.get(i) else {
                self.problems
                    .push(format!("a frame shows chart {i}, which the deck lacks"));
                return node;
            };
            return self.chart(node, chart);
        }
        if uri == extended_chart::CHARTEX_URI {
            let chart_ref = objects.iter().find_map(|o| o.get("rId"));
            let Some(i) = index_of(chart_ref, "chartex:") else {
                return node;
            };
            let Some(chart) = self.deck.extended_charts.get(i) else {
                self.problems.push(format!(
                    "a frame shows extended chart {i}, which the deck lacks"
                ));
                return node;
            };
            return self.extended_chart(node, chart);
        }
        if uri == DIAGRAM_URI {
            let ids = objects
                .iter()
                .find(|o| o.contains_key("rDm"))
                .map(|o| (*o).clone());
            let Some(i) = ids
                .as_ref()
                .and_then(|o| index_of(o.get("rDm"), "diagram:"))
            else {
                return node;
            };
            let Some(diagram) = self.deck.diagrams.get(i) else {
                self.problems
                    .push(format!("a frame shows diagram {i}, which the deck lacks"));
                return node;
            };
            let mut out = Node::new("Diagram");
            out.key = node.key.clone();
            let mut frame_props = node.props.clone();
            frame_props.remove("graphic");
            out.props
                .insert("graphicFrame".into(), Prop::Object(frame_props));
            let mut parts = vec![self.node(&diagram.data, "dgm:dataModel", &diagram.data_rels)];
            if let Some(layout) = &diagram.layout {
                parts.push(self.node(layout, "dgm:layoutDef", &[]));
            }
            if let Some(style) = &diagram.style {
                parts.push(self.node(style, "dgm:styleDef", &[]));
            }
            if let Some(colors) = &diagram.colors {
                parts.push(self.node(colors, "dgm:colorsDef", &[]));
            }
            if let Some(drawing) = &diagram.drawing {
                parts.push(self.node(drawing, "dsp:drawing", &diagram.drawing_rels));
            }
            out.children = parts.into_iter().map(Child::from).collect();
            return out;
        }
        node
    }

    /// A chart frame as the `Chart` that makes the chart part, with its chart style,
    /// chart colors and user shapes parts as children.
    fn chart(&mut self, frame: Node, chart: &Chart) -> Node {
        // Every part beside the chart is printed or the build would lose it unreported.
        let Chart {
            chart: space,
            rels,
            workbook,
            style,
            colors,
            user_shapes,
            theme_override,
        } = chart;
        let mut space = space.clone();
        // A workbook the package writer makes from the chart's cells is made again.
        if matches!(workbook, Some(Workbook::Cells(_))) {
            space.external_data = None;
        }
        let rels: Vec<Relationship> = rels
            .iter()
            .filter(|r| r.target != RelTarget::Workbook)
            .cloned()
            .collect();
        let xml = typecore_ooxml::write_fragment(&space, "c:chartSpace");
        self.unnamed("a chart", &xml, &rels);
        let printed = self.node(&space, "c:chartSpace", &rels);
        let mut out = Node::new("Chart");
        out.key = frame.key.clone();
        out.props = printed.props;
        out.children = printed.children;
        if let Some(style) = style {
            let style = self.node(style, "cs:chartStyle", &[]);
            out.children.push(Child::from(style));
        }
        if let Some(colors) = colors {
            let colors = self.node(colors, "cs:colorStyle", &[]);
            out.children.push(Child::from(colors));
        }
        if let Some(drawing) = user_shapes {
            let xml = typecore_ooxml::write_fragment(&drawing.drawing, "c:userShapes");
            self.unnamed("a chart's user shapes", &xml, &drawing.rels);
            let drawing = self.node(&drawing.drawing, "c:userShapes", &drawing.rels);
            out.children.push(Child::from(drawing));
        }
        if let Some(o) = theme_override {
            let o = self.theme_override(o);
            out.children.push(Child::from(o));
        }
        let mut frame_props = frame.props;
        frame_props.remove("graphic");
        out.props
            .insert("graphicFrame".into(), Prop::Object(frame_props));
        if space.external_data.is_none() {
            out.props.insert("workbook".into(), Prop::Bool(false));
        }
        out
    }

    /// A slide-like part: its props with `cSld` (the shape tree's own properties under
    /// `spTree`), and its shapes and the children that fill its own fields. The part is
    /// printed whole first, so alternate content keeps its place.
    fn slide_like<T: Element + Bound>(
        &mut self,
        component: &str,
        value: &T,
        qname: &str,
        rels: &[Relationship],
    ) -> Node {
        let xml = typecore_ooxml::write_fragment(value, qname);
        self.unnamed(qname, &xml, rels);
        let printed = self.node(value, qname, rels);
        let csld_component = self.registry.component_name("p:CT_CommonSlideData");
        let tree_component = self.registry.component_name("p:CT_GroupShape");
        let mut out = Node::new(component);
        out.props = printed.props;
        // `cSld` as a node, whether it was printed as a prop or as a child.
        let mut csld = match out.props.remove("cSld") {
            Some(Prop::Object(props)) => {
                let mut n = Node::new(csld_component.clone());
                n.props = props;
                Some(n)
            }
            _ => None,
        };
        for child in printed.children {
            match child {
                Child::Node(n) if n.component == csld_component && csld.is_none() => {
                    csld = Some(n.into_inner())
                }
                other => out.children.push(other),
            }
        }
        let Some(mut csld) = csld else {
            return out;
        };
        let mut tree = match csld.props.remove("spTree") {
            Some(Prop::Object(props)) => {
                let mut n = Node::new(tree_component.clone());
                n.props = props;
                Some(n)
            }
            _ => None,
        };
        let mut rest = Vec::new();
        for child in std::mem::take(&mut csld.children) {
            match child {
                Child::Node(n) if n.component == tree_component && tree.is_none() => {
                    tree = Some(n.into_inner())
                }
                other => rest.push(other),
            }
        }
        if !rest.is_empty() {
            self.problems
                .push(format!("{qname}: common slide data written as child nodes"));
        }
        let mut shapes = Vec::new();
        let mut shape_keys = BTreeMap::new();
        if let Some(mut tree) = tree {
            shapes = self.members(&mut tree, "p:CT_GroupShape", rels);
            // Every shape takes a key before anything else is done with the part, and the
            // references that name a shape by its number name it by its key.
            shape_keys = keys::assign(
                self.rules,
                &self.registry.component_name("p:CT_Shape"),
                &tree_component,
                &mut shapes,
            );
            csld.props.insert("spTree".into(), Prop::Object(tree.props));
        }
        out.props.insert("cSld".into(), Prop::Object(csld.props));
        if let (Some(part), Some(tree)) = (
            self.registry.type_of(T::binding().ct),
            self.registry.type_of("p:CT_GroupShape"),
        ) {
            references::rewrite(
                self.registry,
                &shape_keys,
                &part,
                &mut out.props,
                &tree,
                &mut shapes,
            );
        }
        out.children.extend(shapes);
        out
    }

    fn theme(&mut self, theme: &a::OfficeStyleSheet, rels: &[Relationship]) -> Node {
        let xml = typecore_ooxml::write_fragment(theme, "a:theme");
        self.unnamed("a theme", &xml, rels);
        let mut node = self.node(theme, "a:theme", rels);
        node.component = "Theme".into();
        node
    }

    fn theme_override(&mut self, theme_override: &ThemeOverride) -> Node {
        let ThemeOverride { styles, rels } = theme_override;
        let xml = typecore_ooxml::write_fragment(styles, "a:themeOverride");
        self.unnamed("a theme override", &xml, rels);
        let mut node = self.node(styles, "a:themeOverride", rels);
        node.component = "ThemeOverride".into();
        node
    }
}

#[cfg(test)]
mod tags_tests {
    use super::*;

    fn list(names: &[&str]) -> p::TagList {
        p::TagList {
            tag: names
                .iter()
                .enumerate()
                .map(|(i, n)| p::StringTag {
                    name: Some(n.to_string()),
                    val: Some(i.to_string()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    fn names(value: &Prop) -> Vec<String> {
        match value {
            Prop::Object(o) => o.keys().cloned().collect(),
            Prop::List(items) => items
                .iter()
                .filter_map(|i| match i {
                    Prop::List(pair) => match pair.first() {
                        Some(Prop::String(n)) => Some(n.clone()),
                        _ => None,
                    },
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// A list is an object only when the writer, which puts the names in upper case and
    /// sorts an object by them, gives back its order.
    #[test]
    fn a_tag_list_is_an_object_only_in_the_order_its_upper_case_names_take() {
        let ascending = tags_value(&list(&["alpha", "beta", "delta"]));
        assert!(matches!(ascending, Prop::Object(_)));
        // `Zeta` sorts before `alpha` as written, after `ALPHA` in upper case.
        let mixed = tags_value(&list(&["Zeta", "alpha"]));
        assert!(matches!(mixed, Prop::List(_)), "{mixed:?}");
        assert_eq!(names(&mixed), ["Zeta", "alpha"]);
        assert!(matches!(
            tags_value(&list(&["BETA", "ALPHA"])),
            Prop::List(_)
        ));
    }
}
