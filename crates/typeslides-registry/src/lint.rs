//! The lint rules of the authored profile that read the evaluated tree before its library
//! calls expand (`docs/design/agent-authoring.md`, lint profiles).
//!
//! A library call expands into nodes that stand where the call was written and hold
//! numbers in the file's units, and the registry fills defaults (`p:notesSz`) and writes
//! expansions in the same units; no author wrote those. `unit-required` therefore reads a
//! library call as the author wrote it: its declared props that carry a unit, and its
//! residue and `shape` props written as the schema props of the component it expands to.
//! For every other element the writer reports a bare number in a field that takes a unit
//! only when the element states that number in its props ([`Registry::authored_numbers`]).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::Registry;
use crate::meta::{PropSource, Record, Unit, library_records};
use typecore_registry::Runs;
use typecore_registry::authored::NumberIndex;
use typecore_registry::boxes::takes_length;
use typecore_registry::diagnostic::{Code, Diagnostic};
use typecore_registry::layout::{is_container_prop, is_item_prop};
use typecore_registry::node::{
    Child, ElementPath, FastBuild, Node, PathMap, PathSet, Prop, Shared, Source,
};
use typecore_registry::profile::{Profile, Profiles};
use typecore_registry::steps::yield_now;
use typecore_registry::units::{bare_reads_as, number};
use typecore_registry::write::Writer;

use crate::anew::is_section;
use crate::library::versions::ContractUse;

mod anew;
pub(crate) use anew::{Rewalked, put_runs};

/// What the walks over the written tree found under a node ([`Registry::written`]), each
/// in the order the walk met it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Written {
    /// `unit-missing` for the bare numbers library calls give.
    pub(crate) units: Vec<Diagnostic>,
    /// `lint-convenience-first`.
    pub(crate) convenience: Vec<Diagnostic>,
    /// The numbers each element of an authored module states, by its source.
    pub(crate) numbers: Vec<(Source, Vec<f64>)>,
    /// Each library call with a source: where its expansion stands, and the component called.
    pub(crate) calls: Runs<(Source, String)>,
    /// Each call of a library contract's tag ([`Registry::update_notices_of`]).
    pub(crate) uses: Runs<ContractUse>,
}

impl Written {
    /// Adds what `other` found but its numbers, which the memoized walk keeps in its index.
    fn append_findings(&mut self, other: &Written) {
        self.units.extend(other.units.iter().cloned());
        self.convenience.extend(other.convenience.iter().cloned());
        other.calls.iter().for_each(|c| self.calls.push(c.clone()));
        other.uses.iter().for_each(|u| self.uses.push(u.clone()));
    }

    /// Adds the findings `kept` gathered, its calls and uses shared.
    fn append_kept(&mut self, kept: &KeptChild) {
        self.units.extend(kept.units.iter().cloned());
        self.convenience.extend(kept.convenience.iter().cloned());
        kept.calls.iter().for_each(|r| self.calls.extend_shared(r));
        kept.uses.iter().for_each(|r| self.uses.extend_shared(r));
    }
}

/// What the written-tree walks of the last build found under each grandchild of its root,
/// with the grandchild as written, for the next build to take where the grandchild is
/// written the same, positions included; a child of the root written the same is taken with
/// every grandchild under it in one step, its children shared with the tree before. The walks
/// read nothing else than the node and the modules' lint profiles, so a change of profiles
/// drops every entry.
///
/// What is kept stands in the order of the root's children, so a child standing where the
/// child kept stood is found by its place: by the node itself (the evaluation kept it) or, for
/// a child written anew, by its path. Only a root whose children no longer stand where they
/// stood (a slide added, removed or moved) has its children sought by path.
///
/// Bound: one entry per child, and one per grandchild, of the last build's root.
#[derive(Debug, Clone, Default)]
pub(crate) struct WrittenMemo {
    profiles: Option<Profiles>,
    /// By the element children of the last build's root, in order: the child as written and
    /// what each of its grandchildren gave, for a child a path names alone.
    slots: Vec<Option<KeptChild>>,
    /// What the build in progress found of each element child of its root, in order.
    pub(crate) children: Vec<ChildFound>,
    /// The other grandchildren of the build in progress written as the last build wrote them.
    pub(crate) unchanged: PathSet,
    /// The paths two or more grandchildren of the build in progress stand at.
    pub(crate) shared: PathSet,
    /// The children of the root the build in progress did not find written as the last build
    /// wrote them: edited, new, or not named by a path alone.
    pub(crate) changed: PathSet,
    /// The children of the root the build in progress found written as the last build wrote
    /// them though they are not the node kept (a tree evaluated anew): what is kept under them
    /// takes the nodes this tree holds.
    pub(crate) repointed: PathSet,
    /// What the walks found of the root itself, and under the children no path names alone.
    root: Written,
    loose: Vec<Written>,
    /// The numbers stated under the root, kept as the children change.
    index: Arc<NumberIndex>,
    /// Grandchildren walked so far, those with no entry taken included.
    pub(crate) walked: u64,
    /// Children of the root compared node by node with the child kept, so far: those that
    /// are not the very node kept (an edited child, or every child of a tree evaluated anew).
    pub(crate) compared: u64,
    /// Grandchildren visited one by one so far, walked or taken; a child taken whole visits
    /// none.
    pub(crate) visited: u64,
    /// Children of the root sought by path among those kept, so far: every child of a root
    /// whose children do not stand where the children kept stood.
    pub(crate) sought: u64,
    /// Builds walked so far.
    pub(crate) builds: u64,
    /// Whether the last build read the profiles the build before read and left the numbers
    /// index as it found it: what a kept part asked of either still answers the same.
    pub(crate) settled: bool,
}

/// What the build in progress found of one element child of its root.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ChildFound {
    /// Where the child kept for it stood among the last build's children.
    pub(crate) from: Option<usize>,
    /// Whether a path names it alone among the root's children.
    pub(crate) single: bool,
    /// Whether it is written as the child kept, every grandchild under it included.
    pub(crate) same: bool,
    /// Whether it is written as the child kept though it is not that node.
    pub(crate) repointed: bool,
}

/// A child of the root as the last build wrote it, with what the walks found under each of
/// its grandchildren.
#[derive(Debug, Clone)]
struct KeptChild {
    child: Shared,
    /// What the walks found of the child itself.
    own: Written,
    found: Vec<Written>,
    /// The paths two or more of its grandchildren stand at.
    shared: Vec<ElementPath>,
    /// The findings under the child, itself included, in tree order.
    units: Vec<Diagnostic>,
    convenience: Vec<Diagnostic>,
    /// The library calls and the contract uses under it, itself included, in tree order
    /// ([`runs`]).
    calls: Vec<Arc<[(Source, String)]>>,
    uses: Vec<Arc<[ContractUse]>>,
}

/// The items `of` reads of what the walks found of `child` (`own`) and of its children
/// (`found`), in tree order, as runs the lists of a build share: one run of a slide, and of a
/// section its own and one for each of its slides, so that a slide written otherwise changes
/// its run alone. `taken` gives the run a slide had, by its place, where it is written as it
/// was.
fn runs<T: Clone>(
    child: &Node,
    own: &Written,
    found: &[Written],
    of: fn(&Written) -> &Runs<T>,
    taken: impl Fn(usize) -> Option<Arc<[T]>>,
) -> Vec<Arc<[T]>> {
    let run = |written: &Written| of(written).iter().cloned().collect::<Arc<[T]>>();
    if !is_section(child) {
        let all = std::iter::once(own).chain(found);
        return vec![all.flat_map(|w| of(w).iter().cloned()).collect()];
    }
    let slides = found.iter().enumerate();
    std::iter::once(run(own))
        .chain(slides.map(|(at, w)| taken(at).unwrap_or_else(|| run(w))))
        .collect()
}

/// The numbers stated by the elements of a child and of its grandchildren, in tree order.
fn numbers<'w>(
    own: &'w Written,
    found: &'w [Written],
) -> impl Iterator<Item = &'w (Source, Vec<f64>)> {
    std::iter::once(own).chain(found).flat_map(|w| &w.numbers)
}

impl WrittenMemo {
    /// Whether the build in progress wrote the grandchild at `path` as the last build wrote
    /// it, positions included.
    pub(crate) fn same(&self, path: &ElementPath) -> bool {
        self.unchanged.contains(path)
            || path
                .0
                .split_last()
                .is_some_and(|(_, child)| self.builds > 0 && !self.changed.contains(child))
    }

    /// Whether what is kept of the grandchild at `path` takes the node the build in progress
    /// holds: the grandchild was compared node by node with the one written before and found
    /// the same, or its parent child was ([`WrittenMemo::repointed`]).
    pub(crate) fn repointed_under(&self, path: &ElementPath) -> bool {
        self.unchanged.contains(path)
            || path
                .0
                .split_last()
                .is_some_and(|(_, child)| self.repointed.contains(child))
    }

    /// What the build in progress found of the element child of its root at `at`, counted
    /// among the element children alone.
    pub(crate) fn child(&self, at: usize) -> ChildFound {
        self.children.get(at).copied().unwrap_or_default()
    }

    /// Whether the build in progress wrote the element child of its root at `at` as the last
    /// build wrote it, every grandchild under it included.
    pub(crate) fn same_child(&self, at: usize) -> bool {
        self.child(at).same
    }
}

/// Where each element child of `root` stood among `slots`, the children kept by the build
/// before, when every child stands where the child kept stood, named by the same path, and a
/// path names each alone: `None` when any does not, and the children are sought by path.
fn standing(root: &Node, slots: &[Option<KeptChild>]) -> Option<()> {
    let mut at = 0;
    for child in shared_children(root) {
        let kept = slots.get(at)?.as_ref()?;
        if !(Shared::ptr_eq(&kept.child, child) || kept.child.path == child.path)
            || child.path.is_empty()
        {
            return None;
        }
        at += 1;
    }
    (at == slots.len()).then_some(())
}

impl Registry {
    /// For each convenience prop of the product, the complex type it is a prop of and the schema
    /// prop paths it writes ([`written_paths`]), made on first use.
    fn convenience_paths(&self) -> &[(&'static str, &'static str, Vec<String>)] {
        self.convenience_paths.get_or_init(|| {
            let writing = self.product().writing;
            writing
                .conveniences
                .iter()
                .map(|(ct, convenience, _, writes)| {
                    (*ct, *convenience, written_paths(writes, writing.morph))
                })
                .collect()
        })
    }
}

/// The element children of `node`, shared with the tree.
fn shared_children(node: &Node) -> impl Iterator<Item = &Shared> {
    node.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(n),
        Child::Text(_) => None,
    })
}

/// Whether `a` and `b` state the same numbers at the same sources, in any order. An element
/// that states none is asked for none, wherever it stands.
fn same_numbers(a: &[(Source, Vec<f64>)], b: &[(Source, Vec<f64>)]) -> bool {
    let stated = |all: &[(Source, Vec<f64>)]| {
        let mut out: Vec<(Source, Vec<u64>)> = all
            .iter()
            .filter(|(_, numbers)| !numbers.is_empty())
            .map(|(source, numbers)| {
                let mut bits: Vec<u64> = numbers.iter().map(|n| n.to_bits()).collect();
                bits.sort_unstable();
                (source.clone(), bits)
            })
            .collect();
        out.sort_unstable();
        out
    };
    stated(a) == stated(b)
}

fn children(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

/// The value type a library prop's unit stands for, as the binding tables name it.
fn unit_type(unit: Unit) -> Option<&'static str> {
    match unit {
        Unit::Length => Some("units::Emu"),
        Unit::FontSize => Some("units::FontSize"),
        Unit::Percent => Some("units::Percent"),
        Unit::Angle => Some("units::Angle"),
        Unit::Seconds | Unit::Count => None,
    }
}

/// Every number other than 0 in a prop value.
fn numbers_in(value: &Prop, out: &mut Vec<f64>) {
    match value {
        Prop::Number(n) if *n != 0.0 => out.push(*n),
        Prop::List(items) => items.iter().for_each(|v| numbers_in(v, out)),
        Prop::Object(o) => o.values().for_each(|v| numbers_in(v, out)),
        _ => {}
    }
}

/// `unit-missing` for `value`, written for `prop` at `call`, a bare number other than 0
/// (or a list or an object holding one, as a frame does) where a value of type `ty` takes a
/// unit.
fn bare_numbers(call: &Node, prop: &str, ty: &str, value: &Prop, out: &mut Vec<Diagnostic>) {
    match value {
        Prop::Number(n) if *n != 0.0 => {
            let Some(reads_as) = bare_reads_as(ty, *n) else {
                return;
            };
            let bare = number(*n);
            out.push(
                Diagnostic::new(
                    Code::UnitMissing,
                    format!(
                        "{prop}: the bare number {bare} is read in the file's unit, as \
                         {reads_as}; write the value with its unit"
                    ),
                )
                .prop(prop)
                .actual(bare)
                .expected([reads_as])
                .at(call),
            );
        }
        Prop::List(items) => {
            for item in items {
                bare_numbers(call, prop, ty, item, out);
            }
        }
        Prop::Object(fields) => {
            for (name, item) in fields {
                // A frame's rotation is its one field that is no length.
                let ty = if name == "rotation" {
                    "units::Angle"
                } else {
                    ty
                };
                bare_numbers(call, &format!("{prop}.{name}"), ty, item, out);
            }
        }
        _ => {}
    }
}

/// The fill choices of a shape's, a background's or a group's properties.
pub(crate) const FILLS: &[&str] = &[
    "noFill",
    "solidFill",
    "gradFill",
    "blipFill",
    "pattFill",
    "grpFill",
];

/// The schema prop paths a convenience prop writes, read from what the product's convenience
/// table says it writes: the dotted paths it names (`spPr.xfrm`, `spPr.prstGeom, or
/// spPr.custGeom`), the fill choices for "the fill" and the bullet choices for "the bullet".
/// The morph convenience writes a name an author also writes for itself and has none.
pub(crate) fn written_paths(writes: &str, morph: &str) -> Vec<String> {
    if writes == morph {
        return Vec::new();
    }
    let choices = |of: &str, list: &[&str]| -> Vec<String> {
        list.iter()
            .map(|c| {
                if of.is_empty() {
                    (*c).to_string()
                } else {
                    format!("{of}.{c}")
                }
            })
            .collect()
    };
    if let Some(rest) = writes.strip_prefix("the fill mode of ") {
        let of = rest.split(':').next().unwrap_or_default();
        return choices(of, &["stretch", "tile"]);
    }
    if let Some(rest) = writes.strip_prefix("the fill") {
        let of = rest.strip_prefix(" of ").unwrap_or_default();
        return choices(of, FILLS);
    }
    if let Some(of) = writes.strip_prefix("the bullet of ") {
        return choices(of, &["buNone", "buAutoNum", "buChar", "buBlip"]);
    }
    let path = |s: &str| -> Option<String> {
        let token = s.trim().split([',', ';', ' ', ':']).next()?;
        let ok = !token.is_empty()
            && token
                .split('.')
                .all(|seg| !seg.is_empty() && seg.chars().all(|c| c.is_ascii_alphanumeric()));
        ok.then(|| token.to_string())
    };
    let mut out: Vec<String> = path(writes).into_iter().collect();
    if let Some((_, other)) = writes.split_once(", or ") {
        out.extend(path(other));
    }
    out
}

/// Whether `props` hold a value at the dotted `path`.
fn has_path(props: &BTreeMap<String, Prop>, path: &str) -> bool {
    let mut segments = path.split('.');
    let Some(first) = segments.next() else {
        return false;
    };
    let mut at = props.get(first);
    for segment in segments {
        at = match at {
            Some(Prop::Object(o)) => o.get(segment),
            _ => None,
        };
    }
    matches!(at, Some(v) if *v != Prop::Null && *v != Prop::Bool(false))
}

impl Registry {
    /// What the walks over the written tree find of `root`: the findings of
    /// `unit-missing` and `lint-convenience-first`, the numbers each element of an
    /// authored module states and the library calls. A grandchild of the root equal to
    /// the one `memo` holds at its path, positions included, gives what it gave then; the
    /// others are walked and kept in `memo` for the next build.
    ///
    /// Run in steps (`typecore_registry::steps`): it yields after each grandchild of the root it
    /// walks. A walk let go between its steps leaves nothing the next one takes.
    pub(crate) async fn written(
        &self,
        root: &Node,
        profiles: &Profiles,
        memo: Option<&mut WrittenMemo>,
    ) -> (Written, Arc<NumberIndex>) {
        let mut out = Written::default();
        let Some(memo) = memo else {
            self.walk_written(root, profiles, &mut out);
            let mut index = NumberIndex::default();
            index.add(&out.numbers);
            return (out, Arc::new(index));
        };
        // The memo holds no profiles while the walk is under way: after one let go, the next
        // starts with nothing kept.
        let checked = match memo.profiles.take() {
            Some(held) if held == *profiles => {
                memo.settled = true;
                held
            }
            _ => {
                memo.slots.clear();
                memo.loose.clear();
                memo.root = Written::default();
                memo.index = Arc::default();
                memo.settled = false;
                profiles.clone()
            }
        };
        let now = memo.builds + 1;
        memo.unchanged.clear();
        memo.shared.clear();
        memo.changed.clear();
        memo.repointed.clear();
        memo.children.clear();
        let index = Arc::make_mut(&mut memo.index);
        // The numbers this build took out of the index and put in, to tell whether it holds
        // what it held.
        let mut removed: Vec<(Source, Vec<f64>)> = Vec::new();
        let mut added: Vec<(Source, Vec<f64>)> = Vec::new();
        index.remove(&memo.root.numbers);
        removed.extend(memo.root.numbers.iter().cloned());
        for loose in std::mem::take(&mut memo.loose) {
            index.remove(&loose.numbers);
            removed.extend(loose.numbers.iter().cloned());
        }
        let mut slots = std::mem::take(&mut memo.slots);
        // Children standing where the children kept stood are found by their place, and no
        // two of them share a path, as none of the children kept did. Any other root has its
        // children sought by path.
        let standing = standing(root, &slots).is_some();
        let mut doubled: HashSet<&ElementPath, FastBuild> = HashSet::default();
        let mut by_path: PathMap<usize> = PathMap::default();
        if !standing {
            let mut seen = HashSet::with_hasher(FastBuild::default());
            doubled = children(root)
                .filter(|c| !seen.insert(&c.path))
                .map(|c| &c.path)
                .collect();
            by_path = slots
                .iter()
                .enumerate()
                .filter_map(|(at, s)| s.as_ref().map(|k| (k.child.path.clone(), at)))
                .collect();
        }
        // How many grandchildren stand at each path under the children that share a path.
        let mut crossing: HashMap<&ElementPath, usize, FastBuild> = HashMap::default();
        for child in children(root).filter(|c| doubled.contains(&c.path)) {
            let mut once = HashSet::with_hasher(FastBuild::default());
            for g in children(child).filter(|g| once.insert(&g.path)) {
                *crossing.entry(&g.path).or_default() += 1;
            }
        }
        let mut root_own = Written::default();
        self.own_written(root, profiles, &mut root_own);
        index.add(&root_own.numbers);
        added.extend(root_own.numbers.iter().cloned());
        out.append_findings(&root_own);
        memo.root = root_own;
        let mut next: Vec<Option<KeptChild>> = Vec::with_capacity(slots.len());
        for (at, shared_child) in shared_children(root).enumerate() {
            let child: &Node = shared_child;
            let keyed = !child.path.is_empty() && !doubled.contains(&child.path);
            let from = match (keyed, standing) {
                (false, _) => None,
                (true, true) => Some(at),
                (true, false) => {
                    memo.sought += 1;
                    by_path.get(&child.path).copied()
                }
            };
            let mut found = ChildFound {
                from,
                single: keyed,
                ..ChildFound::default()
            };
            let mut before = from.and_then(|i| slots.get_mut(i)).and_then(Option::take);
            // A child written as before holds the grandchildren it held: what they gave is
            // taken whole, in place, and the numbers they state stand in the index as they are.
            if let Some(mut kept) = before.take() {
                let very = Shared::ptr_eq(&kept.child, shared_child);
                if very || {
                    memo.compared += 1;
                    kept.child == *shared_child
                } {
                    // The child written the same is kept as the node this tree holds, so the
                    // next build's pointer test answers for it and the node it replaced is let
                    // go.
                    if !very {
                        kept.child = shared_child.clone();
                        memo.repointed.insert(child.path.clone());
                        found.repointed = true;
                    }
                    out.append_kept(&kept);
                    memo.shared.extend(kept.shared.iter().cloned());
                    found.same = true;
                    memo.children.push(found);
                    next.push(Some(kept));
                    continue;
                }
                before = Some(kept);
            }
            memo.changed.insert(child.path.clone());
            memo.children.push(found);
            // Siblings stating one key stand at one path, and so do the grandchildren of
            // children standing at one path.
            let mut paths = HashSet::with_hasher(FastBuild::default());
            let shared: Vec<ElementPath> = children(child)
                .filter(|g| !paths.insert(&g.path) || crossing.get(&g.path).is_some_and(|n| *n > 1))
                .map(|g| g.path.clone())
                .collect();
            let mut own = Written::default();
            self.own_written(child, profiles, &mut own);
            let earlier: HashMap<&ElementPath, (usize, &Node, &Written)> = before
                .as_ref()
                .map(|k| {
                    children(&k.child)
                        .zip(&k.found)
                        .enumerate()
                        .map(|(at, (g, f))| (&g.path, (at, g, f)))
                        .collect()
                })
                .unwrap_or_default();
            let mut found_all = Vec::new();
            // Where each grandchild written as before stood.
            let mut stood = Vec::new();
            for grandchild in children(child) {
                memo.visited += 1;
                let reusable = !grandchild.path.is_empty() && !shared.contains(&grandchild.path);
                let (from, found) = match earlier.get(&grandchild.path) {
                    Some((at, written, found)) if reusable && *written == grandchild => {
                        memo.unchanged.insert(grandchild.path.clone());
                        (Some(*at), (*found).clone())
                    }
                    _ => {
                        memo.walked += 1;
                        let mut found = Written::default();
                        self.walk_written(grandchild, profiles, &mut found);
                        yield_now().await;
                        (None, found)
                    }
                };
                stood.push(from);
                found_all.push(found);
            }
            // A child that states the numbers it stated leaves the index as it is.
            let stated = before.as_ref().is_some_and(|before| {
                numbers(&before.own, &before.found).eq(numbers(&own, &found_all))
            });
            if !stated {
                if let Some(before) = &before {
                    for written in std::iter::once(&before.own).chain(&before.found) {
                        index.remove(&written.numbers);
                    }
                    removed.extend(numbers(&before.own, &before.found).cloned());
                }
                for written in std::iter::once(&own).chain(&found_all) {
                    index.add(&written.numbers);
                }
                added.extend(numbers(&own, &found_all).cloned());
            }
            memo.shared.extend(shared.iter().cloned());
            // The first run of a section is its own; its slides' follow by place.
            let before = before.as_ref();
            let taken = |at: usize| stood.get(at).copied().flatten().map(|from| from + 1);
            let calls = runs(
                child,
                &own,
                &found_all,
                |w| &w.calls,
                |at| before?.calls.get(taken(at)?).cloned(),
            );
            let uses = runs(
                child,
                &own,
                &found_all,
                |w| &w.uses,
                |at| before?.uses.get(taken(at)?).cloned(),
            );
            let units = std::iter::once(&own)
                .chain(&found_all)
                .flat_map(|w| w.units.iter().cloned())
                .collect();
            let convenience = std::iter::once(&own)
                .chain(&found_all)
                .flat_map(|w| w.convenience.iter().cloned())
                .collect();
            let kept = KeptChild {
                child: shared_child.clone(),
                units,
                convenience,
                own,
                found: found_all,
                calls,
                uses,
                shared,
            };
            out.append_kept(&kept);
            if keyed {
                next.push(Some(kept));
            } else {
                let mut loose = kept.own;
                kept.found
                    .iter()
                    .for_each(|f| loose.numbers.extend(f.numbers.iter().cloned()));
                memo.loose.push(loose);
                next.push(None);
            }
        }
        // The children kept that this build did not meet take their numbers out of the index.
        for gone in slots.into_iter().flatten() {
            for written in std::iter::once(&gone.own).chain(&gone.found) {
                index.remove(&written.numbers);
            }
            removed.extend(numbers(&gone.own, &gone.found).cloned());
        }
        memo.slots = next;
        memo.profiles = Some(checked);
        memo.settled = memo.settled && same_numbers(&removed, &added);
        memo.builds = now;
        (out, Arc::clone(&memo.index))
    }

    fn walk_written(&self, node: &Node, profiles: &Profiles, out: &mut Written) {
        self.own_written(node, profiles, out);
        for child in children(node) {
            self.walk_written(child, profiles, out);
        }
    }

    /// What the walks find of `node` itself.
    fn own_written(&self, node: &Node, profiles: &Profiles, out: &mut Written) {
        let authored = profiles.at(node.source.as_ref()) == Some(Profile::Authored);
        let library = self.is_library(&node.component);
        if library
            && authored
            && let Some(record) = library_records().iter().find(|r| r.name == node.component)
        {
            self.call_units(node, record, &mut out.units);
        }
        if authored && let Some(ct) = self.written_type(&node.component) {
            for (_, convenience, paths) in
                self.convenience_paths().iter().filter(|(c, ..)| *c == ct)
            {
                if node.props.contains_key(*convenience) {
                    continue;
                }
                for path in paths {
                    if has_path(&node.props, path) {
                        out.convenience.push(
                            Diagnostic::new(
                                Code::LintConvenienceFirst,
                                format!(
                                    "{path}: the convenience prop {convenience} writes this field"
                                ),
                            )
                            .prop(path.as_str())
                            .expected([*convenience])
                            .at(node),
                        );
                    }
                }
            }
        }
        if let Some(source) = &node.source {
            if profiles.of(&source.file) == Profile::Authored {
                // A library call stands where its expansion asks for numbers, and states none.
                let mut numbers = Vec::new();
                if !library {
                    for value in node.props.values() {
                        numbers_in(value, &mut numbers);
                    }
                }
                out.numbers.push((source.clone(), numbers));
            }
            if library {
                out.calls.push((source.clone(), node.component.clone()));
            }
        }
        out.uses.extend(self.library_use(node));
    }

    /// The complex type a component writes: a primitive's, or the type a structure
    /// component's props are over (`Slide` writes `p:CT_Slide`).
    fn written_type(&self, component: &str) -> Option<&'static str> {
        if self.is_library(component) {
            return None;
        }
        self.ct_of(component).or_else(|| {
            self.meta(component).and_then(|m| match m.props {
                PropSource::DeclaredOver { over, .. } => Some(over),
                _ => None,
            })
        })
    }

    /// One library call's bare numbers: its declared props with a unit, and the residue and
    /// `shape` it gives the component it expands to.
    fn call_units(&self, call: &Node, record: &Record, out: &mut Vec<Diagnostic>) {
        let declared = match record.props {
            PropSource::Declared(props)
            | PropSource::DeclaredOver {
                declared: props, ..
            } => props,
            PropSource::Schema(_) => &[],
        };
        let mut schema_props: BTreeMap<String, Prop> = BTreeMap::new();
        for (name, value) in &call.props {
            match declared.iter().find(|p| p.name == name) {
                Some(meta) if meta.name == "shape" => {
                    if let Prop::Object(o) = value {
                        schema_props.extend(o.clone());
                    }
                }
                Some(meta) => {
                    if let Some(ty) = meta.unit.and_then(unit_type) {
                        bare_numbers(call, name, ty, value, out);
                    }
                }
                None if is_item_prop(name) || is_container_prop(name) => {
                    if takes_length(name) {
                        bare_numbers(call, name, "units::Emu", value, out);
                    }
                }
                None => {
                    schema_props.insert(name.clone(), value.clone());
                }
            }
        }
        let Some(root) = record.expands_to else {
            return;
        };
        if schema_props.is_empty() {
            return;
        }
        let Some((ct, qname)) = self.type_named(root) else {
            return;
        };
        let written = Node {
            component: root.to_string(),
            key: call.key.clone(),
            props: schema_props,
            children: Vec::new().into(),
            source: call.source.clone(),
            call_stack: call.call_stack.clone(),
            map_items: call.map_items.clone(),
            path: call.path.clone(),
        };
        let mut writer = Writer::new(self, self);
        writer.profiles = Some(Profiles::default());
        if let Some(source) = &written.source {
            let mut numbers = Vec::new();
            written
                .props
                .values()
                .for_each(|v| numbers_in(v, &mut numbers));
            writer.authored_numbers.insert(source.clone(), numbers);
        }
        let _ = writer.part(ct, qname, &written, "residue");
        out.extend(
            writer
                .findings
                .into_iter()
                .filter(|d| d.code == Code::UnitMissing),
        );
    }

    /// The complex type a component writes and the element it is written as.
    fn type_named(&self, component: &str) -> Option<(&'static str, &'static str)> {
        let ty = self
            .types()
            .find(|t| self.component_name(t.ct) == component)?;
        let qname = self.elements_of(ty.ct).into_iter().next()?;
        Some((ty.ct, qname))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_convenience_but_morph_names_the_fields_it_writes() {
        for (ct, prop, _, writes) in crate::convenience::CONVENIENCE {
            let paths = written_paths(writes, crate::convenience::MORPH);
            if *writes == crate::convenience::MORPH {
                assert!(paths.is_empty(), "{ct} {prop}: {paths:?}");
            } else {
                assert!(!paths.is_empty(), "{ct} {prop}: {writes:?}");
            }
        }
        assert_eq!(
            written_paths("spPr.xfrm", crate::convenience::MORPH),
            ["spPr.xfrm"]
        );
        assert_eq!(
            written_paths(
                "spPr.prstGeom, or spPr.custGeom for a custom geometry",
                crate::convenience::MORPH
            ),
            ["spPr.prstGeom", "spPr.custGeom"]
        );
        assert_eq!(
            written_paths("the fill of grpSpPr", crate::convenience::MORPH)[1],
            "grpSpPr.solidFill"
        );
        assert_eq!(
            written_paths("rPr.latin, ea, cs and sym", crate::convenience::MORPH),
            ["rPr.latin"]
        );
        assert_eq!(
            written_paths(
                "spPr.effectLst; \"none\" empties it",
                crate::convenience::MORPH
            ),
            ["spPr.effectLst"]
        );
    }
}
