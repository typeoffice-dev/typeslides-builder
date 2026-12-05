//! R12's components (`docs/design/import-restructuring.md`, R12): the element forms a deck
//! repeats, elements that differ only in their box, name and children, written once as
//! document components under `components/<name>/`, each a contract whose one role is the
//! children and a tree design `basic` (`function Basic({ children, ...item })`), and called
//! where they stood. What a design draws takes its call's key and stands where it was
//! called, so the deck builds the same; the deck-wide verdict builds the printed deck to
//! confirm it.

use std::collections::BTreeMap;

use typecore_registry::{Child, Node};
use typeslides_registry::Registry;
use typeslides_registry::restructure::{Rewrite, SPREAD};

use super::report::ImportReport;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// The props a call states: the element's box and name. Everything else is the form's.
const CALL_PROPS: &[&str] = &["frame", "name"];

/// The form a slide element shares with others: what it writes without its box, name and
/// children. Only a keyed basic shape with a frame and two form props or more has one.
pub(crate) fn form_of(node: &Node) -> Option<Node> {
    if node.component != "Shape"
        || node.key.is_none()
        || !node.props.contains_key("frame")
        || node.props.contains_key(SPREAD)
    {
        return None;
    }
    let mut form = Node::new("Shape");
    form.props = node
        .props
        .iter()
        .filter(|(k, _)| !CALL_PROPS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    (form.props.len() >= 2).then_some(form)
}

/// The forms `root`'s slides repeat at least `repeat` times, as components each element of
/// one calls: the tree with the calls in place, and the components by name.
pub(super) fn share(
    root: &Node,
    repeat: usize,
    report: &mut ImportReport,
) -> (Node, BTreeMap<String, Node>) {
    let mut order: Vec<Node> = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    slides(root, &mut |node| {
        if let Some(form) = form_of(node) {
            let n = counts.entry(format!("{:?}", form.props)).or_default();
            if *n == 0 {
                order.push(form);
            }
            *n += 1;
        }
    });
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut components = BTreeMap::new();
    for form in order {
        let text = format!("{:?}", form.props);
        if counts[&text] < repeat {
            continue;
        }
        let name = name(components.len(), &registry);
        names.insert(text, name.clone());
        components.insert(name, form);
    }
    let mut out = root.clone();
    let mut applied = 0;
    slides_mut(&mut out, &mut |node| {
        let Some(form) = form_of(node) else { return };
        let Some(name) = names.get(&format!("{:?}", form.props)) else {
            return;
        };
        node.component = name.clone();
        node.props.retain(|k, _| CALL_PROPS.contains(&k.as_str()));
        applied += 1;
    });
    report.count(Rewrite::SharedStyles).applied += applied;
    (out, components)
}

/// The `n`th component's name: `Card`, `Card2`, `Card3`, each a name no component of the
/// registry takes.
fn name(n: usize, registry: &Registry) -> String {
    let mut i = n + 1;
    loop {
        let name = if i == 1 {
            "Card".to_string()
        } else {
            format!("Card{i}")
        };
        if registry.meta(&name).is_none() {
            return name;
        }
        i += 1;
    }
}

/// Visits every shape-tree element of every slide, groups' children included.
fn slides(node: &Node, f: &mut dyn FnMut(&Node)) {
    for child in &node.children {
        let Child::Node(n) = child else { continue };
        if n.component == "Slide" {
            elements(n, f);
        } else {
            slides(n, f);
        }
    }
}

fn elements(node: &Node, f: &mut dyn FnMut(&Node)) {
    for child in &node.children {
        let Child::Node(n) = child else { continue };
        f(n);
        if n.component == "Group" {
            elements(n, f);
        }
    }
}

fn slides_mut(node: &mut Node, f: &mut dyn FnMut(&mut Node)) {
    for child in &mut node.children {
        let Child::Node(n) = child else { continue };
        if n.component == "Slide" {
            elements_mut(n, f);
        } else {
            slides_mut(n, f);
        }
    }
}

fn elements_mut(node: &mut Node, f: &mut dyn FnMut(&mut Node)) {
    for child in &mut node.children {
        let Child::Node(n) = child else { continue };
        f(n);
        if n.component == "Group" {
            elements_mut(n, f);
        }
    }
}

/// The components a tree's nodes call, out of `components`.
pub(super) fn used(root: &Node, components: &BTreeMap<String, Node>) -> BTreeMap<String, Node> {
    let mut out = BTreeMap::new();
    fn walk(node: &Node, components: &BTreeMap<String, Node>, out: &mut BTreeMap<String, Node>) {
        if let Some(c) = components.get(&node.component) {
            out.insert(node.component.clone(), c.clone());
        }
        for child in &node.children {
            if let Child::Node(n) = child {
                walk(n, components, out);
            }
        }
    }
    walk(root, components, &mut out);
    out
}

/// Whether R13 may place a call to the component `name` of `components`: the element it
/// returns, at any box, is one R13 places (no measured text).
pub(super) fn placeable(components: &BTreeMap<String, Node>, name: &str) -> bool {
    let Some(form) = components.get(name) else {
        return false;
    };
    let mut probe = form.clone();
    probe.key = Some("probe".into());
    probe.props.insert(
        "frame".into(),
        typecore_registry::object([
            ("x", "0pt".into()),
            ("y", "0pt".into()),
            ("width", "1pt".into()),
            ("height", "1pt".into()),
        ]),
    );
    typeslides_registry::restructure::box_target(&probe)
}
