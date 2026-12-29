//! The cleanup items of a deck's imported modules (`docs/design/deck-inputs.md`, 「가져오기 정리
//! 항목」): rewrite candidates the import left in a module that still holds the import marker,
//! each applied or skipped as a whole. They are found slide by slide and kept by the slide's
//! build hash, so a deck asked again reads only the slides built otherwise since.
//!
//! The candidates are the import's own (`docs/design/import-restructuring.md`): the forms R12
//! repeats too few times to share, or shares but for a value or two (`component`); runs R13
//! leaves absolute because their gaps or lines differ within the tolerance (`layout`); hex
//! colors equal to a theme slot (R11b, `theme-colour`); values a shape's text applies the
//! same without (R10, `inherit`); and the spell-check state and language of runs
//! (`normalise`). Beside them stand the shapes a design of the library draws (`library`).
//!
//! An item edits what the slide's module writes and the deck draws once: the source of an element
//! that a component or a `map` draws, or that another module holds, can draw others too, and an edit
//! made for the one would change them all.

mod library;

use crate::ast::SLIDES_LANG;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_registry::part::PartHash;
use typecore_registry::profile::is_marked;
use typecore_registry::{Child, Node, Prop, Source};
use typeslides_author::{print_element, print_value};
use typeslides_doc::{DeckModel, deck_config, element_form, omit_inherited, slide_theme_colors};
use typeslides_model::deck::Master;
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, Drawing, Drawn};
use typeslides_registry::restructure::{SHAPE_COMPONENTS, near_boxes};

use crate::build_diff::{BuildSources, slide_node};
use library::library_suggestions;
use typecore_lang::ast::{AstEdit, ParamValue, Target, node_at, resolve};
use typecore_lang::authoring_unit;

/// What a cleanup item rewrites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SuggestionKind {
    /// Elements of one form, written as calls of an author component whose props are the
    /// values they differ in.
    Component,
    /// A run of siblings placed by one `Box` at one gap.
    Layout,
    /// Hex colors written as the theme slots they equal (R11b).
    ThemeColour,
    /// Values a shape's text applies the same without, taken out (R10).
    Inherit,
    /// The spell-check state and language of runs taken out.
    Normalise,
    /// Shapes a design of a library component draws, written as a call of it.
    Library,
}

/// How a cleanup item keeps what the deck writes (`docs/design/import-restructuring.md`,
/// 「같음의 등급」).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub enum Equality {
    /// The package is byte for byte the same (P1).
    A,
    /// Every element applies the same values.
    C,
    /// A normalisation: what the deck writes changes on purpose.
    #[serde(rename = "normalisation")]
    Normalisation,
}

/// One cleanup item.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Suggestion {
    pub kind: SuggestionKind,
    /// The slide's key.
    pub slide: String,
    /// The keys of the elements it rewrites.
    pub elements: Vec<String>,
    /// How it keeps what the deck writes; none for an item that moves elements.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equality: Option<Equality>,
    /// The farthest an element moves, in the deck's authoring unit (`0.08cm`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved: Option<String>,
    /// The source edits that apply it.
    pub edits: Vec<AstEdit>,
    /// Whether the slide's module holds no residue of the literal form once it is applied,
    /// so the import marker can be taken out.
    pub clears_residue: bool,
    /// The library component a `library` item calls, and the design it draws through.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
}

/// What the cleanup items read besides the deck.
#[derive(Debug, Clone, PartialEq)]
pub struct SuggestOptions {
    /// The import settings' `layoutTolerance` in EMU: how far a run's gaps and lines may
    /// differ, where the deck policy states no `alignmentTolerance`.
    pub layout_tolerance: i64,
}

/// How many form values elements of one shape may differ in and still be one component item,
/// those values its props.
const FEW_VALUES: usize = 2;

/// The import settings' `layoutTolerance` default: 0.1cm.
pub const LAYOUT_TOLERANCE: i64 = 36_000;

impl Default for SuggestOptions {
    fn default() -> Self {
        SuggestOptions {
            layout_tolerance: LAYOUT_TOLERANCE,
        }
    }
}

/// The cleanup items of each slide, kept by the slide's key, with what they were found of.
///
/// Bound: one list per slide of the last deck asked, with a copy of the slide's module where it
/// holds the import marker, released with the slide; one copy of the masters.
#[derive(Default)]
pub struct SuggestionCache {
    /// What every slide's items read besides the slide: the masters (their themes) and the
    /// tolerance.
    deck: Option<(Vec<Master>, i64)>,
    slides: BTreeMap<String, SlideItems>,
    found: u64,
}

/// The items of one slide and what they were found of.
struct SlideItems {
    hash: PartHash,
    /// Where the slide stands in the tree, which its items' edits name their elements by.
    path: String,
    /// The slide's module: an item that keeps what the slide draws changes its source alone. None
    /// for one without the import marker and for a slide its source does not draw alone, which
    /// have no item.
    module: Option<Vec<u8>>,
    items: Vec<Suggestion>,
}

impl SlideItems {
    /// Whether they are the items of the slide with `hash` that stands at `path` and is written
    /// in `module`.
    fn are_of(&self, hash: PartHash, path: &str, module: Option<&[u8]>) -> bool {
        self.hash == hash && self.path == path && self.module.as_deref() == module
    }
}

impl SuggestionCache {
    /// The cleanup items of the deck `src`, every slide's in slide order, found again for a
    /// slide whose build hash, place in the tree or module differs from the one kept.
    pub fn suggestions(
        &mut self,
        src: &BuildSources<'_>,
        options: &SuggestOptions,
    ) -> Vec<Suggestion> {
        let tolerance = deck_config(src.files)
            .ok()
            .and_then(|c| c.policy.alignment_tolerance)
            .map_or(options.layout_tolerance, |t| t.emu().round() as i64);
        let deck_model = DeckModel::of(src.built);
        let deck = &deck_model.deck;
        if !self
            .deck
            .as_ref()
            .is_some_and(|(masters, t)| *masters == deck.masters && *t == tolerance)
        {
            self.slides.clear();
            self.deck = Some((deck.masters.clone(), tolerance));
        }
        let keys: BTreeSet<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
        self.slides.retain(|key, _| keys.contains(key.as_str()));
        let mut out = Vec::new();
        let mut entries = None;
        let nodes: Vec<Option<&Node>> = (0..deck.slides.len())
            .map(|index| slide_node(src, index))
            .collect();
        let alone = drawn_alone(&nodes);
        for (index, slide) in deck.slides.iter().enumerate() {
            let Some(hash) = src.built.parts.hash_at(index) else {
                continue;
            };
            let node = nodes[index];
            let path = node.map(|node| node.path.to_string()).unwrap_or_default();
            let module = node
                .filter(|_| alone[index])
                .and_then(|node| marked_module(src, node));
            if let Some(kept) = self.slides.get(&slide.key)
                && kept.are_of(hash, &path, module)
            {
                out.extend(kept.items.iter().cloned());
                continue;
            }
            let items = match (node, module) {
                (Some(node), Some(_)) => {
                    let entries = entries.get_or_insert_with(|| Entries::of(src));
                    slide_suggestions(src, deck_model, (index, node), tolerance, entries)
                }
                _ => Vec::new(),
            };
            self.found += 1;
            out.extend(items.iter().cloned());
            let kept = SlideItems {
                hash,
                path,
                module: module.map(<[u8]>::to_vec),
                items,
            };
            self.slides.insert(slide.key.clone(), kept);
        }
        out
    }

    /// How many slides' items were found rather than taken from the cache.
    pub fn found(&self) -> u64 {
        self.found
    }
}

/// The cleanup items of the deck `src` ([`SuggestionCache::suggestions`] from nothing).
pub fn restructure_suggestions(
    src: &BuildSources<'_>,
    options: &SuggestOptions,
) -> Vec<Suggestion> {
    SuggestionCache::default().suggestions(src, options)
}

/// The module `slide` is written in, where it starts with the import marker.
fn marked_module<'s>(src: &BuildSources<'s>, slide: &Node) -> Option<&'s [u8]> {
    let module = src.files.get(&*slide.source.as_ref()?.file)?;
    // The marker is the first line: the rest is not read for it.
    let line = module.split(|b| *b == b'\n').next()?;
    let line = std::str::from_utf8(line).ok()?;
    is_marked(line).then_some(module)
}

/// What tells the entries of a slide apart: the registry, and the deck's own components.
struct Entries<'r> {
    registry: &'r Registry,
    deck: Arc<DeckComponents>,
}

impl Entries<'_> {
    fn of(src: &BuildSources<'_>) -> Self {
        let registry = Registry::shared();
        Entries {
            registry,
            deck: DeckComponents::of_files(registry, src.files),
        }
    }

    /// Whether the children of `node` stand in its place: a `Box` places them, and a tree design
    /// of the deck drew them for its call. A `Box` drawn as a group is an element of its own.
    fn gives_way(&self, node: &Node) -> bool {
        if node.component == "Box" {
            return !node.props.contains_key("group");
        }
        let Some((tag, design)) = self.deck.call_of(self.registry, node) else {
            return false;
        };
        matches!(
            self.deck.drawing(self.registry, tag, &design),
            Some(Ok(Drawing {
                drawn: Drawn::Tree { .. },
                ..
            }))
        )
    }

    /// Whether `node` is an element of a shape tree, or stands for some.
    fn is_entry(&self, node: &Node) -> bool {
        let component = node.component.as_str();
        SHAPE_COMPONENTS.contains(&component) || component == "Box" || self.gives_way(node)
    }

    /// Adds to `out` the keys of the elements of `before` that `after` writes otherwise. One that
    /// holds others is among them where it changes itself.
    fn changed_elements(&self, before: &Node, after: &Node, out: &mut Vec<String>) {
        let mut itself =
            before.props != after.props || before.children.len() != after.children.len();
        for (x, y) in before.children.iter().zip(&after.children) {
            match (x, y) {
                (Child::Node(x), Child::Node(y)) if same_node(x, y) => {}
                (Child::Node(x), Child::Node(y)) if self.is_entry(x) => {
                    self.changed_elements(x, y, out);
                }
                (x, y) => itself |= x != y,
            }
        }
        if itself {
            out.extend(before.key.clone());
        }
    }
}

/// Whether the module of `slide` writes `node` where it writes the slide, and no component and no
/// `map` draws it there: an edit of its source changes nothing else, `slide` being one its source
/// draws alone ([`drawn_alone`]).
fn is_written_on(slide: &Node, node: &Node) -> bool {
    let module = |node: &Node| node.source.as_ref().map(|source| source.file.clone());
    node.call_stack == slide.call_stack
        && node.map_items.is_empty()
        && module(node) == module(slide)
}

/// Which of the deck's slides `nodes` their source draws alone. A component called for several
/// slides draws each of them, and so does the callback of a `map`.
fn drawn_alone<'t>(nodes: &[Option<&'t Node>]) -> Vec<bool> {
    let source = |node: &Option<&'t Node>| node.and_then(|node| node.source.as_ref());
    let mut drawn: HashMap<&Source, usize> = HashMap::new();
    for source in nodes.iter().filter_map(source) {
        *drawn.entry(source).or_default() += 1;
    }
    nodes
        .iter()
        .map(|node| source(node).is_some_and(|source| drawn[source] == 1))
        .collect()
}

/// [`is_written_on`] of `node` and of all it holds.
fn is_written_out_on(slide: &Node, node: &Node) -> bool {
    let held = |child: &Child| match child {
        Child::Node(node) => is_written_out_on(slide, node),
        Child::Text(_) => true,
    };
    is_written_on(slide, node) && node.children.iter().all(held)
}

/// `node` with `change` made to it and to every node under it, those that are written on `slide`;
/// none where nothing changes.
fn with_changes(slide: &Node, node: &Node, change: &dyn Fn(&Node) -> Option<Node>) -> Option<Node> {
    let mut out = is_written_on(slide, node).then(|| change(node)).flatten();
    for (at, child) in node.children.iter().enumerate() {
        if let Child::Node(held) = child
            && let Some(after) = with_changes(slide, held, change)
        {
            out.get_or_insert_with(|| node.clone()).children[at] = after.into();
        }
    }
    out
}

/// The shape-tree elements of `slide` that are written out on it: its entries and the members of
/// its groups, in order.
fn elements(slide: &Node) -> Vec<&Node> {
    fn walk<'n>(slide: &Node, node: &'n Node, out: &mut Vec<&'n Node>) {
        for c in &node.children {
            if let Child::Node(n) = c
                && SHAPE_COMPONENTS.contains(&n.component.as_str())
            {
                if is_written_out_on(slide, n) {
                    out.push(n);
                }
                if n.component == "Group" {
                    walk(slide, n, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(slide, slide, &mut out);
    out
}

/// The cleanup items of the slide at `index`, which `slide` writes in a module that holds the
/// marker.
fn slide_suggestions(
    src: &BuildSources<'_>,
    deck_model: &DeckModel,
    (index, slide): (usize, &Node),
    tolerance: i64,
    entries: &Entries<'_>,
) -> Vec<Suggestion> {
    let registry = entries.registry;
    let key = deck_model.deck.slides[index].key.clone();
    let mut out = Vec::new();
    // The item that makes `change` to every node of the slide's elements. An entry is edited with
    // all it holds at once, so that a tag written anew has the changes under it.
    let each = |kind: SuggestionKind,
                equality: Equality,
                change: &dyn Fn(&Node) -> Option<Node>|
     -> Option<Suggestion> {
        let held = slide.children.iter().filter_map(|child| match child {
            Child::Node(entry) if entries.is_entry(entry) => Some(&**entry),
            _ => None,
        });
        let changed: Vec<(&Node, Node)> = held
            .filter_map(|entry| Some((entry, with_changes(slide, entry, change)?)))
            .collect();
        if changed.is_empty() {
            return None;
        }
        let mut edits = Vec::new();
        let mut elements = Vec::new();
        for (before, after) in &changed {
            edits.extend(node_edits(src, before, after));
            entries.changed_elements(before, after, &mut elements);
        }
        Some(Suggestion {
            kind,
            slide: key.clone(),
            elements,
            equality: Some(equality),
            moved: None,
            clears_residue: clears_residue(registry, slide, &changed),
            edits,
            component: None,
            design: None,
        })
    };
    // R12's forms: two elements or more of one form on the slide.
    out.extend(component_suggestions(
        src,
        slide,
        &elements(slide),
        &key,
        registry,
    ));
    // The shapes a design of the library draws.
    out.extend(library_suggestions(
        src,
        deck_model,
        (index, &key),
        slide,
        tolerance,
        entries,
    ));
    // R13's runs within the tolerance.
    let library = |c: &str| registry.meta(c).and_then(|m| m.expands_to);
    let unit = authoring_unit(src.tree);
    let movable = |node: &Node| is_written_out_on(slide, node);
    for near in near_boxes(slide, tolerance, &library, &movable) {
        let mut edits = Vec::new();
        for (n, &m) in near.members.iter().enumerate() {
            let Some(Child::Node(member)) = slide.children.get(m) else {
                continue;
            };
            let target = Target::Path {
                element: member.path.to_string(),
            };
            edits.push(if n == 0 {
                AstEdit::Replace {
                    target,
                    tsx: print_element(&near.node),
                }
            } else {
                AstEdit::Remove { target }
            });
        }
        let members: Vec<&Node> = near
            .members
            .iter()
            .filter_map(|&m| match slide.children.get(m) {
                Some(Child::Node(n)) => Some(&**n),
                _ => None,
            })
            .collect();
        out.push(Suggestion {
            kind: SuggestionKind::Layout,
            slide: key.clone(),
            elements: near.keys.clone(),
            equality: None,
            moved: Some(format!("{}{}", unit.of(near.moved), unit.as_str())),
            clears_residue: !registry.keeps_residue(&replaced(slide, &members, &near.node)),
            edits,
            component: None,
            design: None,
        });
    }
    // R11b.
    let slots = slide_theme_colors(&deck_model.deck, index);
    if !slots.is_empty() {
        out.extend(each(
            SuggestionKind::ThemeColour,
            Equality::Normalisation,
            &|node| Some(registry.theme_slots(node, &slots)?.0),
        ));
    }
    // R10.
    let omitted = omit_inherited(src.tree, src.built, index);
    if let Some(omitted) = node_at(&omitted, &slide.path.to_string()) {
        out.extend(each(SuggestionKind::Inherit, Equality::C, &|node| {
            let after = node_at(omitted, &node.path.to_string())?;
            (after.props != node.props).then(|| Node {
                props: after.props.clone(),
                ..node.clone()
            })
        }));
    }
    // The proofing normalisation.
    out.extend(each(
        SuggestionKind::Normalise,
        Equality::Normalisation,
        &|node| Some(registry.drop_proofing(node)?.0),
    ));
    out
}

/// Whether two nodes write the same: component, key, props and children, wherever their
/// sources are.
fn same_node(a: &Node, b: &Node) -> bool {
    a.component == b.component
        && a.key == b.key
        && a.props == b.props
        && a.children.len() == b.children.len()
        && a.children
            .iter()
            .zip(&b.children)
            .all(|(x, y)| match (x, y) {
                (Child::Node(x), Child::Node(y)) => same_node(x, y),
                (Child::Text(x), Child::Text(y)) => x == y,
                _ => false,
            })
}

/// `slide` with each of `changed` (a node under it, by its path, and what it becomes) put in
/// place.
fn applied(slide: &Node, changed: &[(&Node, Node)]) -> Node {
    fn put(node: &mut Node, changed: &[(&Node, Node)]) {
        for c in node.children.iter_mut() {
            if let Child::Node(n) = c {
                match changed.iter().find(|(b, _)| b.path == n.path) {
                    Some((_, after)) => *n = after.clone().into(),
                    None => put(n, changed),
                }
            }
        }
    }
    let mut out = slide.clone();
    put(&mut out, changed);
    out
}

/// `slide` with `members` (children of it) replaced by `with`, put where the first stood.
fn replaced(slide: &Node, members: &[&Node], with: &Node) -> Node {
    let mut out = slide.clone();
    let mut children = Vec::new();
    let mut placed = false;
    for c in slide.children.iter() {
        match c {
            Child::Node(n) if members.iter().any(|m| m.path == n.path) => {
                if !placed {
                    children.push(Child::from(with.clone()));
                    placed = true;
                }
            }
            other => children.push(other.clone()),
        }
    }
    out.children = children.into();
    out
}

/// Whether `slide`'s module keeps no residue once `changed` is applied.
fn clears_residue(registry: &Registry, slide: &Node, changed: &[(&Node, Node)]) -> bool {
    !registry.keeps_residue(&applied(slide, changed))
}

/// The edits that make the element `before` (a node of `src`'s tree) write `after`: each
/// prop that differs set or taken out where it is written on the element's tag, the same for
/// the nodes under it, and the whole element written again where a prop is not written on
/// the tag (a spread wrote it) or the children differ in kind.
fn node_edits(src: &BuildSources<'_>, before: &Node, after: &Node) -> Vec<AstEdit> {
    let target = Target::Path {
        element: before.path.to_string(),
    };
    let whole = || {
        vec![AstEdit::Replace {
            target: target.clone(),
            tsx: print_element(after),
        }]
    };
    let shaped = before.component == after.component
        && before.key == after.key
        && before.children.len() == after.children.len()
        && before
            .children
            .iter()
            .zip(&after.children)
            .all(|(x, y)| match (x, y) {
                (Child::Node(x), Child::Node(y)) => x.component == y.component,
                (Child::Text(x), Child::Text(y)) => x == y,
                _ => false,
            });
    if !shaped {
        return whole();
    }
    let names: BTreeSet<&String> = before.props.keys().chain(after.props.keys()).collect();
    let differ: Vec<&String> = names
        .into_iter()
        .filter(|k| before.props.get(*k) != after.props.get(*k))
        .collect();
    let mut edits = Vec::new();
    if !differ.is_empty() {
        let Ok((_, ranges)) = resolve(&SLIDES_LANG, src.files, Some(src.tree), &target) else {
            return whole();
        };
        for prop in differ {
            match (ranges.attribute(prop), after.props.get(prop)) {
                (Some(_), Some(value)) => edits.push(AstEdit::SetProp {
                    target: target.clone(),
                    prop: prop.clone(),
                    value: print_value(value),
                }),
                (Some(_), None) => edits.push(AstEdit::RemoveProp {
                    target: target.clone(),
                    prop: prop.clone(),
                }),
                (None, _) => return whole(),
            }
        }
    }
    for (x, y) in before.children.iter().zip(&after.children) {
        if let (Child::Node(x), Child::Node(y)) = (x, y)
            && !same_node(x, y)
        {
            edits.extend(node_edits(src, x, y));
        }
    }
    edits
}

/// A text leaf of an element: the node it is a child of and its index there.
struct TextLeaf<'n> {
    node: &'n Node,
    index: usize,
    text: &'n str,
}

/// The texts under `node`, in order.
fn texts(node: &Node) -> Vec<TextLeaf<'_>> {
    fn walk<'n>(node: &'n Node, out: &mut Vec<TextLeaf<'n>>) {
        for (i, c) in node.children.iter().enumerate() {
            match c {
                Child::Text(t) => out.push(TextLeaf {
                    node,
                    index: i,
                    text: t,
                }),
                Child::Node(n) => walk(n, out),
            }
        }
    }
    let mut out = Vec::new();
    walk(node, &mut out);
    out
}

/// R12's forms on one slide: two keyed basic shapes or more that write one form but for their
/// box, name, texts and at most [`FEW_VALUES`] other values, each written as a call of a
/// component made of the first, whose props are the key, the box, the name, the texts and
/// those values. P1 proves it at equality A: each call expands to the member it replaces, the
/// member being the first with those values given.
fn component_suggestions(
    src: &BuildSources<'_>,
    slide: &Node,
    elements: &[&Node],
    slide_key: &str,
    registry: &Registry,
) -> Vec<Suggestion> {
    // Elements of one shape: the same form props, and one shape of children with its texts at
    // the same places.
    let mut shapes: Vec<(String, Vec<(&Node, Node)>)> = Vec::new();
    for e in elements {
        let Some(form) = element_form(e) else {
            continue;
        };
        let names: Vec<&String> = form.props.keys().collect();
        let shape = format!("{names:?}|{}", children_shape(e));
        match shapes.iter_mut().find(|(t, _)| *t == shape) {
            Some((_, members)) => members.push((e, form)),
            None => shapes.push((shape, vec![(e, form)])),
        }
    }
    // A shape whose members differ in a few form values is one group, those values its
    // component's props; one that differs in more is a group for each form.
    let mut groups: Vec<(Vec<&Node>, Vec<String>)> = Vec::new();
    for (_, members) in shapes.into_iter().filter(|(_, m)| m.len() >= 2) {
        let first = &members[0].1;
        let differing: Vec<String> = first
            .props
            .iter()
            .filter(|(k, v)| members.iter().any(|(_, f)| f.props.get(*k) != Some(*v)))
            .map(|(k, _)| k.clone())
            .collect();
        if differing.len() <= FEW_VALUES {
            groups.push((members.iter().map(|(e, _)| *e).collect(), differing));
            continue;
        }
        let mut forms: Vec<(&BTreeMap<String, Prop>, Vec<&Node>)> = Vec::new();
        for (e, form) in &members {
            match forms.iter_mut().find(|(p, _)| **p == form.props) {
                Some((_, m)) => m.push(*e),
                None => forms.push((&form.props, vec![*e])),
            }
        }
        groups.extend(
            forms
                .into_iter()
                .filter(|(_, m)| m.len() >= 2)
                .map(|(_, m)| (m, Vec::new())),
        );
    }
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for (members, differing) in groups {
        let name = component_name(src, registry, &mut taken);
        let first = members[0];
        let target = |n: &Node| Target::Path {
            element: n.path.to_string(),
        };
        let mut params = vec![ParamValue {
            target: target(first),
            path: vec!["key".into()],
            name: "id".into(),
            label: None,
        }];
        let given: Vec<&str> = ["frame", "name"]
            .into_iter()
            .chain(differing.iter().map(String::as_str))
            .collect();
        for &prop in &given {
            if first.props.contains_key(prop) {
                params.push(ParamValue {
                    target: target(first),
                    path: vec![prop.into()],
                    name: prop.into(),
                    label: None,
                });
            }
        }
        for (i, t) in texts(first).iter().enumerate() {
            params.push(ParamValue {
                target: target(t.node),
                path: vec!["children".into(), t.index.to_string()],
                name: format!("text{}", i + 1),
                label: None,
            });
        }
        let mut edits = vec![AstEdit::MakeComponent {
            targets: vec![target(first)],
            name: name.clone(),
            params: params.clone(),
        }];
        for other in &members[1..] {
            let mut call = Node::new(&name);
            if let Some(k) = &other.key {
                call.props.insert("id".into(), Prop::String(k.clone()));
            }
            for &prop in &given {
                if let Some(v) = other.props.get(prop) {
                    call.props.insert(prop.into(), v.clone());
                }
            }
            for (i, t) in texts(other).iter().enumerate() {
                call.props
                    .insert(format!("text{}", i + 1), Prop::String(t.text.to_string()));
            }
            edits.push(AstEdit::Replace {
                target: target(other),
                tsx: print_element(&call),
            });
        }
        out.push(Suggestion {
            kind: SuggestionKind::Component,
            slide: slide_key.to_string(),
            elements: members.iter().filter_map(|m| m.key.clone()).collect(),
            // P1: each member is the first with its key, box, name, texts and differing values
            // given as the call's props, which the grouping compared; the call expands to the
            // member.
            equality: Some(Equality::A),
            moved: None,
            // The calls build what the elements built, residue and all.
            clears_residue: !registry.keeps_residue(slide),
            edits,
            component: None,
            design: None,
        });
    }
    out
}

/// The children of an element as their components in order, its texts left out: two elements
/// of one form take their texts at the same places.
fn children_shape(node: &Node) -> String {
    let mut out = String::new();
    for c in &node.children {
        match c {
            Child::Text(_) => out.push('#'),
            Child::Node(n) => {
                out.push('<');
                out.push_str(&n.component);
                out.push_str(&format!("{:?}", n.props));
                out.push_str(&children_shape(n));
                out.push('>');
            }
        }
    }
    out
}

/// The first component name `Card`, `Card2`, ... that neither the registry, the deck's modules
/// nor another item of this query take.
fn component_name(
    src: &BuildSources<'_>,
    registry: &Registry,
    taken: &mut BTreeSet<String>,
) -> String {
    let bound = |name: &str| {
        src.files.iter().any(|(path, bytes)| {
            path.ends_with(".tsx")
                && std::str::from_utf8(bytes).is_ok_and(|t| {
                    t.contains(&format!("function {name}("))
                        || t.contains(&format!("const {name} "))
                })
        })
    };
    let mut i = 1;
    loop {
        let name = if i == 1 {
            "Card".to_string()
        } else {
            format!("Card{i}")
        };
        if registry.meta(&name).is_none() && !bound(&name) && taken.insert(name.clone()) {
            return name;
        }
        i += 1;
    }
}
