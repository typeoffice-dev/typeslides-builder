//! What a build that follows an edit looks at: the children of the tree's root written otherwise
//! than the last build met them ([`ChildAnew`]), each with which of its own children are the
//! ones it held. What a memo keeps by child and grandchild is then read and changed at those
//! places alone ([`ChildAnew::records`], [`ChildAnew::put`]), so an edit costs what the slides
//! it wrote cost and not what the deck holds.

use std::borrow::Borrow;

use typecore_registry::node::{Child, FastBuild, Node, PathMap, PathSet, Shared};

/// A slide, a section or a master among the root's children, written otherwise than the last build
/// met it at the same place.
#[derive(Debug, Clone)]
pub struct ChildAnew {
    /// Its place among the root's children.
    pub at: usize,
    pub was: Shared,
    pub now: Shared,
    /// The children it holds otherwise, each by its place now with the place of the one that
    /// stood at its path, when one did. In order.
    pub changed: Vec<(usize, Option<usize>)>,
    /// Where each of its children stood among those it held; `None` where each stands where it
    /// stood and none was added or removed.
    from: Option<Vec<Option<usize>>>,
}

/// Whether `node` is a section, whose children are slides.
pub(crate) fn is_section(node: &Node) -> bool {
    node.component == "Section"
}

/// Whether `node` is a master, which holds its slide layouts.
fn is_master(node: &Node) -> bool {
    node.component == "Master"
}

/// `node`'s children, every one an element: `None` where text stands among them.
fn elements(node: &Node) -> Option<Vec<&Shared>> {
    node.children
        .iter()
        .map(|c| match c {
            Child::Node(n) => Some(n),
            Child::Text(_) => None,
        })
        .collect()
}

/// Whether `a` and `b` are one element apart from their children.
fn same_shell(a: &Node, b: &Node) -> bool {
    a.component == b.component
        && a.key == b.key
        && a.path == b.path
        && a.source == b.source
        && a.props == b.props
        && a.call_stack == b.call_stack
        && a.map_items == b.map_items
}

impl ChildAnew {
    /// `now`, the root's child at `at`, beside `was`, the one the last build met there; `None`
    /// where the two are not one slide or one master, or one section whose own element stands as
    /// it stood and which holds the same slides, by path, at the same places. Two elements at one
    /// path are no slide's, master's or section's here: a path names what is kept of one element.
    #[must_use]
    pub fn of(at: usize, was: &Shared, now: &Shared) -> Option<Self> {
        let section = is_section(now);
        if !(section || is_master(now) || now.component == "Slide")
            || was.component != now.component
            || was.key != now.key
            || was.path != now.path
            || now.path.is_empty()
        {
            return None;
        }
        let (held, hold) = (elements(was)?, elements(now)?);
        let mut changed = Vec::new();
        let placed = held.len() == hold.len()
            && held
                .iter()
                .zip(&hold)
                .all(|(a, b)| Shared::ptr_eq(a, b) || a.path == b.path);
        let from = if placed {
            for (i, (a, b)) in held.iter().zip(&hold).enumerate() {
                if a != b {
                    changed.push((i, Some(i)));
                }
            }
            None
        } else if section {
            return None;
        } else {
            let mut stood: PathMap<usize> = PathMap::default();
            for (i, a) in held.iter().enumerate() {
                if a.path.is_empty() || stood.insert(a.path.clone(), i).is_some() {
                    return None;
                }
            }
            let mut met = PathSet::with_hasher(FastBuild::default());
            let mut from = Vec::with_capacity(hold.len());
            for (i, b) in hold.iter().enumerate() {
                if b.path.is_empty() || !met.insert(b.path.clone()) {
                    return None;
                }
                let before = stood.get(&b.path).copied();
                let same = before.filter(|&was| held[was] == *b);
                if same.is_none() {
                    changed.push((i, before));
                }
                from.push(same);
            }
            Some(from)
        };
        if section && !same_shell(was, now) {
            return None;
        }
        Some(ChildAnew {
            at,
            was: was.clone(),
            now: now.clone(),
            changed,
            from,
        })
    }

    /// Whether it is a section, whose children are slides, and not a slide itself.
    #[must_use]
    pub fn section(&self) -> bool {
        is_section(&self.now)
    }

    /// Whether it is a master.
    #[must_use]
    pub fn master(&self) -> bool {
        is_master(&self.now)
    }

    /// Whether it is written as it was, though it is not the very node.
    #[must_use]
    pub fn same(&self) -> bool {
        self.changed.is_empty() && self.from.is_none() && same_shell(&self.was, &self.now)
    }

    /// The child of it that stands at `at` now.
    #[must_use]
    pub fn child(&self, at: usize) -> Option<&Shared> {
        match self.now.children.get(at)? {
            Child::Node(n) => Some(n),
            Child::Text(_) => None,
        }
    }

    /// Where the child that stands at `at` now stood, for one written as it was.
    fn stood(&self, at: usize) -> Option<usize> {
        match &self.from {
            None => Some(at),
            Some(from) => from.get(at).copied().flatten(),
        }
    }

    /// The paths of its children written as they were.
    pub(crate) fn unchanged(&self) -> PathSet {
        let mut paths = PathSet::with_hasher(FastBuild::default());
        let mut changed = self.changed.iter().peekable();
        for (at, child) in self.now.children.iter().enumerate() {
            if changed.next_if(|(i, _)| *i == at).is_none()
                && let Child::Node(n) = child
            {
                paths.insert(n.path.clone());
            }
        }
        paths
    }

    /// The records of its children in order, as [`ChildAnew::put`] leaves them: `fresh`, those
    /// of the changed ones by place, and of the others what `held`, the records of the children
    /// it held, has of them.
    pub fn records<'a, T>(
        &'a self,
        held: &'a [T],
        fresh: &'a [(usize, T)],
    ) -> impl Iterator<Item = &'a T> {
        let mut fresh = fresh.iter().peekable();
        (0..self.now.children.len()).filter_map(move |at| match fresh.next_if(|(i, _)| *i == at) {
            Some((_, record)) => Some(record),
            None => held.get(self.stood(at)?),
        })
    }

    /// Puts `fresh`, the records of the changed children by place, into `held`, the records of
    /// the children it held: the others stay, or stand where their children stand now.
    pub fn put<T>(&self, held: &mut Vec<T>, fresh: Vec<(usize, T)>) {
        if self.from.is_none() {
            for (at, record) in fresh {
                if let Some(place) = held.get_mut(at) {
                    *place = record;
                }
            }
            return;
        }
        let mut before: Vec<Option<T>> = std::mem::take(held).into_iter().map(Some).collect();
        let mut fresh = fresh.into_iter().peekable();
        held.extend((0..self.now.children.len()).filter_map(|at| {
            match fresh.next_if(|(i, _)| *i == at) {
                Some((_, record)) => Some(record),
                None => before.get_mut(self.stood(at)?)?.take(),
            }
        }));
    }
}

/// A run of a list of findings as the last build had it and as this one has it.
#[derive(Debug, Clone, Default)]
pub struct Swap<T> {
    pub was: Vec<T>,
    pub is: Vec<T>,
}

impl<T: PartialEq> Swap<T> {
    /// Whether the two are the same.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.was == self.is
    }

    /// Where the run as it was stands in `list`: `None` where it stands at no place or at
    /// more than one, as an empty run does.
    fn place<L: Borrow<T>>(&self, list: &[L]) -> Option<usize> {
        if self.was.is_empty() {
            return None;
        }
        let stands = |run: &[L]| run.iter().zip(&self.was).all(|(a, b)| a.borrow() == b);
        let mut places = list.windows(self.was.len()).enumerate();
        let (at, _) = places.find(|(_, run)| stands(run))?;
        let again = places.any(|(_, run)| stands(run));
        (!again).then_some(at)
    }

    /// Puts the run as it is where it stood in `list`, whose entries hold the findings or share
    /// them. `false`, with nothing changed, where the two differ and the place cannot be told.
    pub fn put<L: Borrow<T> + From<T>>(self, list: &mut Vec<L>) -> bool {
        if self.settled() {
            return true;
        }
        let Some(at) = self.place(list) else {
            return false;
        };
        list.splice(at..at + self.was.len(), self.is.into_iter().map(L::from));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(component: &str, key: &str, children: Vec<Shared>) -> Shared {
        let mut node = Node::new(component);
        node.key = Some(key.into());
        node.children = children.into_iter().map(Child::Node).collect();
        Shared::from(node)
    }

    /// The root's one child `child`, with the paths of an evaluated tree.
    fn stood(child: Shared) -> Shared {
        let mut root = Node::new("Presentation");
        root.children = vec![Child::Node(child)].into();
        root.assign_paths();
        match root.children.first() {
            Some(Child::Node(n)) => n.clone(),
            _ => unreachable!("the root holds one element"),
        }
    }

    fn slide(shapes: &[&str]) -> Shared {
        let shapes = shapes.iter().map(|key| element("Shape", key, vec![]));
        stood(element("Slide", "s", shapes.collect()))
    }

    /// A run is put where the run it replaces stands, and nowhere where that cannot be told.
    #[test]
    fn a_run_is_put_where_the_run_it_replaces_stands() {
        let swap = |was: &[u8], is: &[u8]| Swap {
            was: was.to_vec(),
            is: is.to_vec(),
        };
        let mut list = vec![1, 2, 3, 2, 4];
        assert!(swap(&[2, 3], &[7, 8, 9]).put(&mut list));
        assert_eq!(list, [1, 7, 8, 9, 2, 4]);
        assert!(swap(&[8, 9], &[]).put(&mut list));
        assert!(swap(&[5], &[5]).put(&mut list) && swap(&[], &[]).put(&mut list));
        assert_eq!(list, [1, 7, 2, 4]);
        list.push(2);
        for lost in [swap(&[2], &[3]), swap(&[5], &[3]), swap(&[], &[3])] {
            assert!(!lost.put(&mut list));
        }
        assert_eq!(list, [1, 7, 2, 4, 2]);
    }

    /// Records follow the children they are of: the ones written as they were keep theirs,
    /// wherever they stand now, and the others take theirs fresh.
    #[test]
    fn records_follow_the_children_an_edit_leaves_as_they_were() {
        let (was, now) = (slide(&["a", "b", "c"]), slide(&["c", "x", "a"]));
        let anew = ChildAnew::of(3, &was, &now).expect("one slide");
        assert_eq!(anew.changed, [(1, None)]);
        assert!(!anew.section() && !anew.same());
        let held = vec!["a", "b", "c"];
        let fresh = vec![(1, "x")];
        assert_eq!(
            anew.records(&held, &fresh).copied().collect::<Vec<_>>(),
            ["c", "x", "a"]
        );
        let mut held = held;
        anew.put(&mut held, fresh);
        assert_eq!(held, ["c", "x", "a"]);
        assert_eq!(anew.unchanged().len(), 2);
    }

    /// A section is followed only while it holds the same slides at the same places.
    #[test]
    fn a_section_is_followed_while_it_holds_the_same_slides() {
        let section = |slides: &[(&str, &str)]| {
            stood(element(
                "Section",
                "first",
                slides
                    .iter()
                    .map(|(key, shape)| {
                        element("Slide", key, vec![element("Shape", shape, vec![])])
                    })
                    .collect(),
            ))
        };
        let was = section(&[("one", "a"), ("two", "b")]);
        let typed = section(&[("one", "a"), ("two", "c")]);
        let anew = ChildAnew::of(0, &was, &typed).expect("the same slides");
        assert!(anew.section());
        assert_eq!(anew.changed, [(1, Some(1))]);
        assert!(ChildAnew::of(0, &was, &was).is_some_and(|a| a.same()));
        let added = section(&[("one", "a"), ("two", "b"), ("three", "c")]);
        assert!(ChildAnew::of(0, &was, &added).is_none());
        let renamed = section(&[("one", "a"), ("other", "b")]);
        assert!(ChildAnew::of(0, &was, &renamed).is_none());
        assert!(ChildAnew::of(0, &was, &slide(&["a"])).is_none());
    }
}
