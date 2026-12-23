//! A slide as two builds of a deck have it, its elements paired as the difference pairs them.

use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::Built;
use typecore_registry::{Child, Node};
use typeslides_doc::paired_elements;
use typeslides_registry::kinds::SLIDE;

use crate::build_diff::{BuildSources, slide_node};

/// A slide both builds have: as the deck has it now, and as the other build does.
pub(super) struct Slides<'s> {
    pub(super) now: BuildSources<'s>,
    pub(super) then: BuildSources<'s>,
    /// The `Slide` of the deck now.
    pub(super) here: &'s Node,
    /// The `Slide` of the other build.
    pub(super) there: &'s Node,
    /// The element path in the deck now of each element both have, by the one in the other
    /// build.
    paired: BTreeMap<String, String>,
    /// The element paths of the slide's elements in the deck now.
    pub(super) elements: BTreeSet<String>,
    /// Those in the other build.
    pub(super) others: BTreeSet<String>,
}

impl<'s> Slides<'s> {
    /// The slide keyed `slide`; none where one of the builds does not have it.
    pub(super) fn of(
        now: &BuildSources<'s>,
        then: &BuildSources<'s>,
        slide: &str,
    ) -> Option<Slides<'s>> {
        let (i, j) = (index(now.built, slide)?, index(then.built, slide)?);
        Some(Slides {
            here: slide_node(now, i)?,
            there: slide_node(then, j)?,
            paired: paired_elements(then.built, now.built, slide)
                .into_iter()
                .filter_map(|(then, now)| Some((then.element?, now.element?)))
                .collect(),
            elements: elements(now.built, i),
            others: elements(then.built, j),
            now: *now,
            then: *then,
        })
    }

    /// The path in the other build of the element at `path` of the deck now, where both have it.
    pub(super) fn was(&self, path: &str) -> Option<&str> {
        let mut pairs = self.paired.iter();
        pairs.find_map(|(was, is)| (is == path).then_some(was.as_str()))
    }

    /// The path in the deck now of the element at `path` of the other build, where both have it.
    pub(super) fn is(&self, path: &str) -> Option<&str> {
        self.paired.get(path).map(String::as_str)
    }

    /// The element at `path` of the deck now.
    pub(super) fn element(&self, path: &str) -> Option<&'s Node> {
        within(self.here, &|n| n.path.to_string() == path)
    }

    /// The element at `path` of the other build.
    pub(super) fn other(&self, path: &str) -> Option<&'s Node> {
        within(self.there, &|n| n.path.to_string() == path)
    }

    /// The node of the deck now that `node` of the other build is: the slide, the element it is
    /// paired with, or, for a node that draws no shape of its own, the one that stands the same
    /// way in what it stood in.
    pub(super) fn held(&self, node: &Node) -> Option<&'s Node> {
        if node.path == self.there.path {
            return Some(self.here);
        }
        let path = node.path.to_string();
        if let Some(path) = self.paired.get(&path) {
            return self.element(path);
        }
        if self.others.contains(&path) {
            return None;
        }
        let around = self.held(parent_of(self.there, node)?)?;
        let step = node.path.0.last();
        nodes(around)
            .find(|n| n.path.0.last() == step && !self.elements.contains(&n.path.to_string()))
    }

    /// Whether the deck now has an element that stood in `node` of the other build.
    pub(super) fn holds_some_of(&self, node: &Node) -> bool {
        let other = |n: &Node| n.path != node.path && self.paired.contains_key(&n.path.to_string());
        within(node, &other).is_some()
    }
}

/// The position of the slide keyed `slide` in a build.
pub(super) fn index(built: &Built, slide: &str) -> Option<usize> {
    built.parts.position(SLIDE, slide)
}

/// The element path of each element of the slide at `index`.
fn elements(built: &Built, index: usize) -> BTreeSet<String> {
    let sites = built.sites.unit_run(index).iter();
    sites
        .filter_map(|site| Some(site.site.element.as_ref()?.path.to_string()))
        .collect()
}

/// The element children of a node.
pub(super) fn nodes(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|child| match child {
        Child::Node(node) => Some(&**node),
        Child::Text(_) => None,
    })
}

/// The first node of `tree`, itself included, that `is` names.
fn within<'t>(tree: &'t Node, is: &dyn Fn(&Node) -> bool) -> Option<&'t Node> {
    if is(tree) {
        return Some(tree);
    }
    nodes(tree).find_map(|child| within(child, is))
}

/// The node `node` of `tree` stands in.
pub(super) fn parent_of<'t>(tree: &'t Node, node: &Node) -> Option<&'t Node> {
    within(tree, &|n| nodes(n).any(|child| child.path == node.path))
}
