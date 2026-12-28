//! Shapes a design of the library draws, as cleanup items (`docs/design/deck-inputs.md`,
//! 「가져오기 정리 항목」): a stretch of a slide's shapes is read as the call of a relationship
//! diagram ([`read_diagrams`]), and offered when that call draws the same shapes, no element of
//! them moving farther than the tolerance.
//!
//! The proof builds two slides beside the deck, the shapes on one and the call on the other, and
//! compares them as tier C does. It measures no text: a diagram whose shapes take their size from
//! their text has no reader. A member's key and name are not kept, so shapes that something else on
//! the slide names (a connector, an animation) are left as they are.
//!
//! Work: every shape of a slide is read once, and the builds are two to five a diagram read.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use typecore_doc::{Built, Difference, DocumentFaces, Tier};
use typecore_lang::ast::{AstEdit, Target};
use typecore_lang::authoring_unit;
use typecore_model::assets::DocumentFiles;
use typecore_registry::{Child, Node, Prop};
use typeslides_author::print_element;
use typeslides_doc::{DeckModel, build_beside, element_frame, same_deck};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DESIGN_PROP, DesignForm};
use typeslides_registry::diagrams::{DiagramRead, DiagramUnit, LOOK, UnitFrame, read_diagrams};
use typeslides_registry::pins::Pins;

use super::{Entries, Equality, Suggestion, SuggestionKind, is_written_on, replaced};
use crate::build_diff::BuildSources;
use crate::calls::{library_pins, pinned_beside};
use crate::frames::dressed_as;
use crate::previews::{Stage, scratch_tree, stage};

/// How far, in EMU, the layout's whole numbers can stand from the ones they were worked out of:
/// a shape that moves no farther has not moved.
const ROUNDING: i64 = 4;

/// The shapes of a slide that follow each other, and among them where its entries begin.
#[derive(Default)]
struct Stretch<'t> {
    shapes: Vec<&'t Node>,
    units: Vec<DiagramUnit>,
    /// Each entry of the slide the shapes stand in (a shape itself, the `Box` that places it or
    /// the call that draws it), with the index of its first shape.
    entries: Vec<(&'t Node, usize)>,
}

/// The cleanup items of `slide`, the slide at `index` keyed `key`, that write shapes as a call of
/// the library.
pub(super) fn library_suggestions(
    src: &BuildSources<'_>,
    deck: &DeckModel,
    (index, key): (usize, &str),
    slide: &Node,
    tolerance: i64,
    entries: &Entries<'_>,
) -> Vec<Suggestion> {
    let mut out = Vec::new();
    let mut proof = None;
    for stretch in stretches(src, deck, index, slide, entries) {
        let mut at = 0;
        while at < stretch.entries.len() {
            let from = stretch.entries[at].1;
            let reads = read_diagrams(&stretch.units[from..], tolerance as f64);
            let mut found = reads.iter().filter_map(|read| {
                let to = from + read.units;
                // The call takes whole entries of the slide.
                let ends = |(_, first): &(&Node, usize)| *first >= to;
                let end = stretch.entries.iter().position(ends);
                let end = end.unwrap_or(stretch.entries.len());
                let next = stretch
                    .entries
                    .get(end)
                    .map_or(stretch.shapes.len(), |e| e.1);
                if next != to {
                    return None;
                }
                let of = Members {
                    entries: stretch.entries[at..end]
                        .iter()
                        .map(|(entry, _)| *entry)
                        .collect(),
                    shapes: &stretch.shapes[from..to],
                };
                let proof = proof.get_or_insert_with(|| Proof::new(src, slide, entries));
                let item = proof.as_ref()?.item(&of, read, tolerance)?;
                Some((end, item))
            });
            match found.next() {
                Some((end, item)) => {
                    out.push(Suggestion {
                        slide: key.to_owned(),
                        ..item
                    });
                    at = end;
                }
                None => at += 1,
            }
        }
    }
    out
}

/// The stretches of `slide`: its shapes and connectors in the order they are drawn, each entry
/// giving those that stand in its place ([`shapes_of`]), broken by every other entry.
fn stretches<'t>(
    src: &BuildSources<'_>,
    deck: &DeckModel,
    index: usize,
    slide: &'t Node,
    entries: &Entries<'_>,
) -> Vec<Stretch<'t>> {
    let sites = src.built.sites.unit_run(index).iter();
    let frames: BTreeMap<String, UnitFrame> = sites
        .filter_map(|shape| {
            let frame = element_frame(deck, index, &shape.location)?;
            let frame = UnitFrame {
                x: frame.x as f64,
                y: frame.y as f64,
                w: frame.w as f64,
                h: frame.h as f64,
            };
            Some((shape.site.element.as_ref()?.path.to_string(), frame))
        })
        .collect();
    let mut out = vec![Stretch::default()];
    for entry in slide.children.iter().filter_map(child) {
        let mut shapes = Vec::new();
        let reads = is_written_on(slide, entry) && shapes_of(entries, entry, &mut shapes);
        let units = reads.then(|| {
            let units = shapes.iter().map(|shape| {
                let frame = frames.get(&shape.path.to_string())?;
                unit(entries.registry, shape, *frame)
            });
            units.collect::<Option<Vec<DiagramUnit>>>()
        });
        match (units.flatten(), out.last_mut()) {
            (Some(units), Some(last)) if !units.is_empty() => {
                last.entries.push((entry, last.shapes.len()));
                last.shapes.extend(shapes);
                last.units.extend(units);
            }
            _ => out.push(Stretch::default()),
        }
    }
    out
}

fn child(child: &Child) -> Option<&Node> {
    match child {
        Child::Node(node) => Some(node),
        Child::Text(_) => None,
    }
}

fn is_shape(node: &Node) -> bool {
    matches!(node.component.as_str(), "Shape" | "Connector")
}

/// Adds the shapes that stand on the slide for `entry` to `out`, in order: itself, those a `Box`
/// places, or the one a component of the deck draws, which is how the import writes a form the
/// deck repeats. False where anything else stands there.
fn shapes_of<'t>(entries: &Entries<'_>, entry: &'t Node, out: &mut Vec<&'t Node>) -> bool {
    if is_shape(entry) {
        out.push(entry);
        return true;
    }
    if !entries.gives_way(entry) {
        return false;
    }
    let mut stands = entry.children.iter().map(child);
    if entry.component == "Box" {
        return stands.all(|node| node.is_some_and(|node| shapes_of(entries, node, out)));
    }
    match (stands.next().flatten(), stands.next()) {
        (Some(shape), None) if is_shape(shape) => {
            out.push(shape);
            true
        }
        _ => false,
    }
}

/// Runs `f` on each shape [`shapes_of`] gives for `entry`, in the same order.
fn each_shape(entry: &mut Node, f: &mut dyn FnMut(&mut Node)) {
    if is_shape(entry) {
        return f(entry);
    }
    for child in entry.children.iter_mut() {
        if let Child::Node(node) = child {
            each_shape(node, f);
        }
    }
}

/// `shape`, which stands at `frame`, as a reader takes it; none where its geometry is no preset
/// or its text is more than one line of one look.
fn unit(registry: &Registry, shape: &Node, frame: UnitFrame) -> Option<DiagramUnit> {
    let folded = registry.fold_element(shape);
    let shape = folded.as_ref().unwrap_or(shape);
    let (preset, adjust) = match shape.props.get("geometry")? {
        Prop::String(preset) => (preset, None),
        Prop::Object(geometry) => match (geometry.get("preset")?, geometry.get("adjust")) {
            (Prop::String(preset), Some(Prop::Object(adjust))) => {
                let one = adjust.values().next().filter(|_| adjust.len() == 1);
                let value = match one {
                    Some(Prop::Number(n)) => Some(*n),
                    _ => None,
                };
                (preset, value)
            }
            (Prop::String(preset), _) => (preset, None),
            _ => return None,
        },
        _ => return None,
    };
    let mut paragraphs = shape.children.iter();
    let run = match (paragraphs.next(), paragraphs.next()) {
        (None, _) => None,
        (Some(Child::Node(p)), None) if p.component == "P" => match p.children.as_slice() {
            [] => None,
            [Child::Node(run)] if run.component == "R" => Some(run),
            _ => return None,
        },
        _ => return None,
    };
    let text = match run.map(|run| run.children.as_slice()) {
        None | Some([]) => String::new(),
        Some([Child::Text(text)]) => text.to_string(),
        Some(_) => return None,
    };
    let of_run = |name: &str| run.and_then(|run| run.props.get(name)).cloned();
    Some(DiagramUnit {
        preset: preset.clone(),
        adjust,
        frame,
        text,
        fill: shape.props.get("fill").cloned(),
        color: of_run("color"),
        size: of_run("size"),
    })
}

/// The shapes a call would write, and the entries of the slide they stand in.
struct Members<'t> {
    entries: Vec<&'t Node>,
    shapes: &'t [&'t Node],
}

/// What the calls on one slide are compared on.
struct Proof<'s> {
    src: &'s BuildSources<'s>,
    slide: &'s Node,
    stage: Stage,
    entries: &'s Entries<'s>,
}

impl<'s> Proof<'s> {
    fn new(src: &'s BuildSources<'s>, slide: &'s Node, entries: &'s Entries<'s>) -> Option<Self> {
        let layout = match slide.props.get("layout") {
            Some(Prop::String(layout)) => Some(layout.as_str()),
            _ => None,
        };
        let stage = stage(src.tree, layout).ok()?;
        Some(Proof {
            src,
            slide,
            stage,
            entries,
        })
    }

    /// The item that writes `of` as `read` in the first design that draws it, with the farthest
    /// a shape moves; none where every such call draws anything else.
    fn item(&self, of: &Members<'_>, read: &DiagramRead, tolerance: i64) -> Option<Suggestion> {
        let registry = self.entries.registry;
        let keys: Vec<&str> = of.shapes.iter().filter_map(|s| s.key.as_deref()).collect();
        if keys.len() < of.shapes.len() || self.is_named_elsewhere(&keys, of) {
            return None;
        }
        let drawn = registry.contracts().flat_map(|contract| {
            let designs = registry.designs(contract.id).into_iter();
            designs.map(move |design| (contract.id, design))
        });
        let mut drawn = drawn.filter(|(_, design)| {
            matches!(design.form, DesignForm::Native { expansion } if expansion == read.expansion)
        });
        drawn.find_map(|(component, design)| {
            let mut call = Node::new(component);
            call.key = Some(self.free_key(&format!("{}-{}", kebab(component), keys[0])));
            call.props.clone_from(&read.props);
            call.props
                .insert(DESIGN_PROP.to_owned(), Prop::String(design.id.to_owned()));
            call.props.extend(read.placed());
            // The call draws at the versions the edit pins with it.
            let pins = library_pins(registry, self.src, (component, design.id)).ok()?;
            let files = pinned_beside(self.src.files, &pins).ok()?;
            let (call, moved) = self.least(of, call, &files)?;
            if moved > tolerance {
                return None;
            }
            let unit = authoring_unit(self.src.tree);
            let target = |entry: &Node| Target::Path {
                element: entry.path.to_string(),
            };
            let (first, rest) = of.entries.split_first()?;
            let mut edits = vec![AstEdit::Replace {
                target: target(first),
                tsx: print_element(&call),
            }];
            edits.extend(rest.iter().map(|entry| AstEdit::Remove {
                target: target(entry),
            }));
            if !pins.is_empty() {
                edits.push(AstEdit::SetLibraryPins { pins });
            }
            Some(Suggestion {
                kind: SuggestionKind::Library,
                slide: String::new(),
                elements: keys.iter().map(ToString::to_string).collect(),
                equality: (moved == 0).then_some(Equality::C),
                moved: (moved > 0).then(|| format!("{}{}", unit.of(moved), unit.as_str())),
                clears_residue: !registry.keeps_residue(&replaced(self.slide, &of.entries, &call)),
                edits,
                component: Some(component.to_owned()),
                design: Some(design.id.to_owned()),
            })
        })
    }

    /// Of `call` and `call` without the settings of its look its expansion can choose, the one
    /// that states the least among those that draw `of` from `files`, with how far that moves a
    /// shape.
    fn least(
        &self,
        of: &Members<'_>,
        call: Node,
        files: &dyn DocumentFiles,
    ) -> Option<(Node, i64)> {
        let shapes = renamed(of, &call, &Pins::of_files(files), self.entries)?;
        let shapes = self.built(shapes, files)?;
        let without = |names: &[&str]| {
            let mut call = call.clone();
            call.props.retain(|name, _| !names.contains(&name.as_str()));
            call
        };
        let [color, size] = LOOK;
        let mut tried: Vec<Node> = Vec::new();
        for call in [&[color, size][..], &[color], &[size], &[]].map(without) {
            if tried.iter().any(|before| before.props == call.props) {
                continue;
            }
            let moved = self
                .built(vec![Child::from(call.clone())], files)
                .and_then(|drawn| farthest(&shapes, &drawn));
            if let Some(moved) = moved {
                return Some((call, moved));
            }
            tried.push(call);
        }
        None
    }

    /// A slide that looks as this one does, holding `children` alone, built from `files`; none
    /// where they do not build.
    fn built(&self, children: Vec<Child>, files: &dyn DocumentFiles) -> Option<Built> {
        let mut slide = dressed_as(self.slide);
        slide.children = children.into();
        let tree = scratch_tree(&self.stage, [slide]);
        build_beside(&tree, files, None, &mut DocumentFaces::default()).ok()
    }

    /// Whether a value on the slide outside `of` is one of `keys`: something that names a shape
    /// by it.
    fn is_named_elsewhere(&self, keys: &[&str], of: &Members<'_>) -> bool {
        fn names(value: &Prop, keys: &[&str]) -> bool {
            match value {
                Prop::String(text) => keys.contains(&text.as_str()),
                Prop::List(items) => items.iter().any(|item| names(item, keys)),
                Prop::Object(fields) => fields.values().any(|field| names(field, keys)),
                _ => false,
            }
        }
        fn within(node: &Node, keys: &[&str], of: &Members<'_>) -> bool {
            !of.entries.iter().any(|entry| entry.path == node.path)
                && (node.props.values().any(|value| names(value, keys))
                    || node
                        .children
                        .iter()
                        .filter_map(child)
                        .any(|node| within(node, keys, of)))
        }
        within(self.slide, keys, of)
    }

    /// `key`, with a number after it where the slide has it already.
    fn free_key(&self, key: &str) -> String {
        fn keys<'t>(node: &'t Node, out: &mut BTreeSet<&'t str>) {
            out.extend(node.key.as_deref());
            for node in node.children.iter().filter_map(child) {
                keys(node, out);
            }
        }
        let mut taken = BTreeSet::new();
        keys(self.slide, &mut taken);
        let numbered = (2..).map(|n| format!("{key}-{n}"));
        let mut free = iter::once(key.to_owned()).chain(numbered);
        free.find(|key| !taken.contains(key.as_str()))
            .unwrap_or_else(|| key.to_owned())
    }
}

/// The entries of `of` as they stand on their slide, their shapes under the keys the shapes `call`
/// draws at the versions of `pins` have, in order, with no name of their own, so that a comparison
/// meets each with the one the call draws; none where the call draws another number of them.
fn renamed(
    of: &Members<'_>,
    call: &Node,
    pins: &Pins,
    entries: &Entries<'_>,
) -> Option<Vec<Child>> {
    let mut slide = Node::new("Slide");
    slide.children.push(Child::from(call.clone()));
    let (drawn, _) = entries.registry.expand_tree_pinned(&slide, pins);
    let mut drawn_shapes = Vec::new();
    let mut drawn = drawn.children.iter().filter_map(child);
    if !drawn.all(|entry| shapes_of(entries, entry, &mut drawn_shapes))
        || drawn_shapes.len() != of.shapes.len()
    {
        return None;
    }
    let keys: BTreeMap<&str, Option<&str>> = of
        .shapes
        .iter()
        .zip(&drawn_shapes)
        .filter_map(|(shape, drawn)| Some((shape.key.as_deref()?, drawn.key.as_deref())))
        .collect();
    let mut drawn = drawn_shapes.iter();
    let mut rename = |shape: &mut Node| {
        shape.key = drawn.next().and_then(|drawn| drawn.key.clone());
        shape.props.remove("name");
        // The shapes a connector joins.
        for end in ["from", "to"] {
            if let Some(Prop::Object(end)) = shape.props.get_mut(end)
                && let Some(Prop::String(joined)) = end.get_mut("shape")
                && let Some(key) = keys.get(joined.as_str()).copied().flatten()
            {
                *joined = key.to_owned();
            }
        }
    };
    let renamed = of.entries.iter().map(|entry| {
        let mut entry = Node::clone(entry);
        each_shape(&mut entry, &mut rename);
        Child::from(entry)
    });
    Some(renamed.collect())
}

/// How far, in EMU, an edge of a shape of `a` stands from where `b` has it, at the most; none where
/// the two differ in anything else.
fn farthest(a: &Built, b: &Built) -> Option<i64> {
    let Err(differences) = same_deck(a, b, &Tier::Applied) else {
        return Some(0);
    };
    let moved = |difference: &Difference| {
        const PLACE: [&str; 4] = ["/xfrm/off@x", "/xfrm/off@y", "/xfrm/ext@cx", "/xfrm/ext@cy"];
        let path = &difference.path.0;
        if !PLACE.iter().any(|place| path.ends_with(place)) {
            return None;
        }
        let (left, right): (i64, i64) = (
            difference.left.parse().ok()?,
            difference.right.parse().ok()?,
        );
        Some((left - right).abs())
    };
    let moved: Option<Vec<i64>> = differences.iter().map(moved).collect();
    let farthest = moved?.into_iter().max()?;
    Some(if farthest > ROUNDING { farthest } else { 0 })
}

/// `ProcessSteps` as `process-steps`.
fn kebab(tag: &str) -> String {
    let mut out = String::new();
    for letter in tag.chars() {
        if letter.is_uppercase() && !out.is_empty() {
            out.push('-');
        }
        out.extend(letter.to_lowercase());
    }
    out
}
