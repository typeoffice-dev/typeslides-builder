//! Where the elements of a kept part stand now.
//!
//! A part's build reads its node's positions (the source range, the call stack, the element
//! path) into what places its findings and elements (the diagnostics, the shape sites and
//! the layout plan's keys) and compares them for equality alone (two keyed nodes are told
//! apart by element path and source). A node that equals the last build's apart from those
//! positions (a line added above the call that built it, a slide inserted before it) builds
//! to the same part when its moves keep equal positions equal and distinct ones distinct,
//! and its build's records are the last build's with every position moved to where the
//! same element stands now. Two nodes are walked side by side to find the moves; a position
//! the walk did not meet, one that moved to two places, and two that moved to one place
//! have no move, and a record holding one is not taken.
//!
//! A kept expansion is moved the same way: its node as written is walked beside the node
//! written now, with their map items equal as well (an expansion copies them onto the nodes
//! it makes), and the expanded tree and its findings are put where the call stands now.

use std::collections::BTreeMap;

use super::*;
use typecore_layout::{LayoutNode, NodeKind};
use typecore_registry::diagnostic::ElementRef;
use typecore_registry::layout::{Element as LaidOut, PlanKey};
use typecore_registry::node::ElementPath;

/// Where each position of an old subtree stands in the new one; `None` for one that moved
/// to two places.
#[derive(Debug, Default)]
pub(crate) struct Moves {
    sources: Map<Source>,
    paths: Map<ElementPath>,
    /// Whether the walk compares map items too.
    items: bool,
}

/// Where each old position stands now, `None` for one with no single place; with the old
/// position each new one was reached from, so two old positions that come to one new
/// position (which a build comparing positions would no longer tell apart) have none.
#[derive(Debug)]
struct Map<T> {
    to: BTreeMap<T, Option<T>>,
    from: BTreeMap<T, T>,
}

impl<T> Default for Map<T> {
    fn default() -> Self {
        Map {
            to: BTreeMap::new(),
            from: BTreeMap::new(),
        }
    }
}

impl<T: Ord + Clone> Map<T> {
    /// Records that `old` stands at `new`.
    fn add(&mut self, old: &T, new: &T) {
        if let Some(first) = self.from.get(new)
            && first != old
        {
            let first = first.clone();
            self.to.insert(first, None);
            self.to.insert(old.clone(), None);
            return;
        }
        self.from.insert(new.clone(), old.clone());
        match self.to.get_mut(old) {
            None => {
                self.to.insert(old.clone(), Some(new.clone()));
            }
            Some(Some(at)) if at == new => {}
            Some(at) => *at = None,
        }
    }

    fn get(&self, old: &T) -> Option<T> {
        self.to.get(old)?.clone()
    }
}

impl Moves {
    /// The moves from `old` to `new`, or `None` when they differ in more than positions:
    /// their components, keys, props, texts and children are equal, every source is in the
    /// same file and every call stack is as deep.
    pub(crate) fn between(old: &Node, new: &Node) -> Option<Moves> {
        let mut moves = Moves::default();
        moves.walk(old, new).then_some(moves)
    }

    /// [`between`](Self::between) with every node's map items equal as well, for a tree
    /// whose records hold them (an expansion copies them onto the nodes it makes).
    pub(crate) fn between_items(old: &Node, new: &Node) -> Option<Moves> {
        let mut moves = Moves {
            items: true,
            ..Moves::default()
        };
        moves.walk(old, new).then_some(moves)
    }

    fn walk(&mut self, old: &Node, new: &Node) -> bool {
        if old.component != new.component
            || old.key != new.key
            || old.children.len() != new.children.len()
            || old.call_stack.len() != new.call_stack.len()
            || (self.items && old.map_items != new.map_items)
            || old.props != new.props
        {
            return false;
        }
        match (&old.source, &new.source) {
            (None, None) => {}
            (Some(a), Some(b)) if a.file == b.file => self.sources.add(a, b),
            _ => return false,
        }
        for (a, b) in old.call_stack.iter().zip(&new.call_stack) {
            if a.file != b.file {
                return false;
            }
            self.sources.add(a, b);
        }
        self.paths.add(&old.path, &new.path);
        old.children
            .iter()
            .zip(&new.children)
            .all(|pair| match pair {
                (Child::Text(a), Child::Text(b)) => a == b,
                (Child::Node(a), Child::Node(b)) => self.walk(a, b),
                _ => false,
            })
    }

    /// Puts every node of `node`'s tree where its element stands now; `false`, with the tree
    /// left part moved, when a position it holds has no move.
    pub(crate) fn node(&self, node: &mut Node) -> bool {
        match self.optional_source(&node.source) {
            Some(source) => node.source = source,
            None => return false,
        }
        match self.sources(&node.call_stack) {
            Some(stack) => node.call_stack = stack,
            None => return false,
        }
        match self.path(&node.path) {
            Some(path) => node.path = path,
            None => return false,
        }
        node.children.iter_mut().all(|c| match c {
            Child::Node(n) => self.node(n),
            Child::Text(_) => true,
        })
    }

    /// Where the element written at `source` stands now.
    pub(super) fn moved(&self, source: &Source) -> Option<Source> {
        self.sources.get(source)
    }

    fn sources(&self, stack: &[Source]) -> Option<Vec<Source>> {
        stack.iter().map(|s| self.moved(s)).collect()
    }

    fn path(&self, path: &ElementPath) -> Option<ElementPath> {
        if path.is_empty() {
            return Some(ElementPath::default());
        }
        self.paths.get(path)
    }

    fn element(&self, element: &ElementRef) -> Option<ElementRef> {
        Some(ElementRef {
            path: self.path(&element.path)?,
            ..element.clone()
        })
    }

    fn optional_source(&self, source: &Option<Source>) -> Option<Option<Source>> {
        match source {
            Some(s) => Some(Some(self.moved(s)?)),
            None => Some(None),
        }
    }

    /// `site` where its element stands now.
    pub(super) fn site(&self, site: &Site) -> Option<Site> {
        Some(Site {
            source: self.optional_source(&site.source)?,
            call_stack: self.sources(&site.call_stack)?,
            element: match &site.element {
                Some(e) => Some(self.element(e)?),
                None => None,
            },
        })
    }

    /// `d` placed where its element stands now; `None` for one with a fix, whose edits name
    /// columns of the text as it was.
    pub(crate) fn diagnostic(&self, d: &Diagnostic) -> Option<Diagnostic> {
        if !d.fixes.is_empty() {
            return None;
        }
        Some(Diagnostic {
            source: self.optional_source(&d.source)?,
            call_stack: self.sources(&d.call_stack)?,
            element: match &d.element {
                Some(e) => Some(self.element(e)?),
                None => None,
            },
            ..d.clone()
        })
    }

    /// `s` where its element stands now.
    pub(super) fn shape_site(&self, s: &ShapeSite) -> Option<ShapeSite> {
        Some(ShapeSite {
            site: self.site(&s.site)?,
            ..s.clone()
        })
    }

    fn plan_key(&self, key: &PlanKey) -> Option<PlanKey> {
        Some(PlanKey {
            source: self.optional_source(&key.source)?,
            ..key.clone()
        })
    }

    fn layout_node(
        &self,
        node: &LayoutNode<PlanKey, LaidOut, PlanStyle>,
    ) -> Option<LayoutNode<PlanKey, LaidOut, PlanStyle>> {
        Some(LayoutNode {
            key: self.plan_key(&node.key)?,
            style: node.style.clone(),
            kind: match &node.kind {
                NodeKind::Container(children) => NodeKind::Container(
                    children
                        .iter()
                        .map(|c| self.layout_node(c))
                        .collect::<Option<_>>()?,
                ),
                NodeKind::Leaf(leaf) => NodeKind::Leaf(leaf.clone()),
            },
            anchor: match &node.anchor {
                Some(a) => Some(self.plan_key(a)?),
                None => None,
            },
        })
    }

    /// `plan` keyed by where its elements stand now.
    pub(super) fn plan(&self, plan: &PartPlan) -> Option<PartPlan> {
        Some(PartPlan {
            part: plan.part.clone(),
            root: self.layout_node(&plan.root)?,
            boxes: plan
                .boxes
                .iter()
                .map(|(k, v)| Some((self.plan_key(k)?, self.site(v)?)))
                .collect::<Option<_>>()?,
            groups: plan
                .groups
                .iter()
                .map(|(k, v)| Some((self.plan_key(k)?, v.clone())))
                .collect::<Option<_>>()?,
            areas: plan
                .areas
                .iter()
                .map(|(k, v)| Some((self.plan_key(k)?, v.clone())))
                .collect::<Option<_>>()?,
            fits: plan.fits.clone(),
            routes: plan.routes.clone(),
            sketches: plan.sketches.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: u32) -> Source {
        Source {
            file: "s.tsx".into(),
            line,
            column: 1,
            end_line: line,
            end_column: 9,
        }
    }

    /// A slide holding two shapes written at `a` and `b`.
    fn slide(a: Source, b: Source) -> Node {
        let mut slide = Node::new("Slide");
        for source in [a, b] {
            let mut shape = Node::new("Shape");
            shape.source = Some(source);
            slide.children.push(Child::from(shape));
        }
        slide
    }

    #[test]
    fn positions_moved_apart_keep_their_moves() {
        let moves = Moves::between(&slide(at(3), at(4)), &slide(at(5), at(6))).unwrap();
        assert_eq!(moves.moved(&at(3)), Some(at(5)));
        assert_eq!(moves.moved(&at(4)), Some(at(6)));
    }

    #[test]
    fn two_positions_moved_to_one_place_have_no_move() {
        let moves = Moves::between(&slide(at(3), at(4)), &slide(at(5), at(5))).unwrap();
        assert_eq!(moves.moved(&at(3)), None);
        assert_eq!(moves.moved(&at(4)), None);
    }

    #[test]
    fn one_position_moved_to_two_places_has_no_move() {
        let moves = Moves::between(&slide(at(3), at(3)), &slide(at(5), at(6))).unwrap();
        assert_eq!(moves.moved(&at(3)), None);
    }
}
