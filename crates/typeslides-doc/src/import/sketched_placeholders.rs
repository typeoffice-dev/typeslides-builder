//! A slide's sketched placeholder whose sketch stores no geometry (`docs/design/import-
//! restructuring.md`, R2 스케치 윤곽선): PowerPoint 16.114 writes such a placeholder with the path
//! generated from the geometry it inherits from its slide layout and master, which the element
//! alone does not name. Before the rewrites run, each one whose stated path is, in the model, the
//! path the build writes from that geometry at its size is given the custom geometry awaiting its
//! path ([`Registry::await_sketched_path`]); R2 then folds it to `line.sketch`, and the build writes
//! the path again. One whose path is anything else keeps what it states.
//!
//! The tree the rewrites start from differs from the literal one only there; the deck-wide verdict
//! judges the restructured deck against the literal one, which states every path, so a fold the
//! build does not write back to the EMU is sent back.

use std::collections::BTreeMap;

use typecore_model::geometry::{sketch_stores_nothing, sketched_own_geometry, store_geometry};
use typecore_model::schema::a;
use typecore_registry::{Child, Node, Prop};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_registry::Registry;
use typeslides_registry::layout::PartRef;
use typeslides_registry::restructure::PART_COMPONENTS;

use crate::layout::sketch::inherited_geometry;
use crate::layout::tree::tree_of;

/// Whether the slide shape-tree `entry`, a placeholder in `scope`, states the sketched path the build writes for
/// it from the geometry it inherits, its sketch storing none.
fn holds_inherited_path<'a>(scope: &Scope<'a>, entry: &'a p::GroupShapeChoiceChoice) -> bool {
    let p::GroupShapeChoiceChoice::Sp(sp) = entry else {
        return false;
    };
    let placeholder = sp
        .nv_sp_pr
        .as_deref()
        .and_then(|nv| nv.nv_pr.as_deref())
        .is_some_and(|pr| pr.ph.is_some());
    let Some(sp_pr) = sp.sp_pr.as_deref() else {
        return false;
    };
    if !placeholder || !sketch_stores_nothing(sp_pr) {
        return false;
    }
    let Some(stated @ a::ShapePropertiesChoiceChoice::CustGeom(_)) = sp_pr.choice.as_ref() else {
        return false;
    };
    let Some((width, height)) = scope
        .transform(Placed::Shape(sp))
        .and_then(|xfrm| {
            let ext = xfrm.value.ext.as_deref()?;
            Some((ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0)))
        })
        .filter(|(w, h)| *w > 0 && *h > 0)
    else {
        return false;
    };
    let inherited = inherited_geometry(scope, entry);
    // PowerPoint 16.114 offers no sketch style for the line preset.
    if matches!(&inherited, a::ShapePropertiesChoiceChoice::PrstGeom(g) if g.prst == Some(a::ShapeType::Line))
    {
        return false;
    }
    sketched_own_geometry(&store_geometry(sp_pr, &inherited), width, height).as_ref()
        == Some(stated)
}

/// `root`, the literal deck tree of `deck`, with every slide placeholder that holds the path
/// its inherited geometry makes ([`holds_inherited_path`]) given the custom geometry awaiting
/// its path.
pub(super) fn await_inherited_paths(registry: &Registry, root: &Node, deck: &Deck) -> Node {
    let mut out = root.clone();
    let mut slide = 0;
    walk(registry, &mut out, deck, &mut slide);
    out
}

/// Gives the slides under `node` (the deck, or a section) in document order, the next one the
/// slide of index `slide` of `deck`, the custom geometry awaiting their placeholders' paths.
fn walk(registry: &Registry, node: &mut Node, deck: &Deck, slide: &mut usize) {
    for child in &mut node.children {
        let Child::Node(part) = child else { continue };
        if part.component != "Slide" {
            if !PART_COMPONENTS.contains(&part.component.as_str()) {
                walk(registry, part, deck, slide);
            }
            continue;
        }
        let index = *slide;
        *slide += 1;
        let (Ok(scope), Some(tree)) = (
            Scope::slide(deck, index),
            tree_of(deck, PartRef::Slide(index)),
        ) else {
            continue;
        };
        let entries = registry.shape_tree_entries(part);
        // The literal tree holds the slide's shape-tree entries one for one, in order; an entry
        // of another kind than the model's at its place is left alone.
        let found: Vec<usize> = tree
            .choice
            .iter()
            .enumerate()
            .filter(|(_, entry)| holds_inherited_path(&scope, entry))
            .filter_map(|(at, _)| entries.get(at).copied())
            .collect();
        for at in found {
            let Some(Child::Node(node)) = part.children.get_mut(at) else {
                continue;
            };
            if !sketched_placeholder(node) {
                continue;
            }
            let mut awaiting: Node = (**node).clone();
            if registry.await_sketched_path(&mut awaiting) && folds_to_sketch(registry, &awaiting) {
                **node = awaiting;
            }
        }
    }
}

/// Whether `node` is a placeholder shape of schema props whose line's sketch stores no
/// geometry: the node the model entry at its place describes.
fn sketched_placeholder(node: &Node) -> bool {
    let object = |props: &BTreeMap<String, Prop>, key: &str| match props.get(key) {
        Some(Prop::Object(o)) => Some(o.clone()),
        _ => None,
    };
    let placeholder = object(&node.props, "nvSpPr")
        .and_then(|nv| object(&nv, "nvPr"))
        .is_some_and(|pr| pr.contains_key("ph"));
    let Some(ext) = object(&node.props, "spPr")
        .and_then(|sp| object(&sp, "ln"))
        .and_then(|ln| object(&ln, "extLst"))
        .and_then(|lst| lst.get("ext").cloned())
    else {
        return false;
    };
    let stores_nothing = |e: &Prop| match e {
        Prop::Object(e) => matches!(
            e.get("lineSketchStyleProps"),
            Some(Prop::Object(s)) if !s.contains_key("prstGeom") && !s.contains_key("custGeom")
        ),
        _ => false,
    };
    let sketch = match &ext {
        Prop::List(exts) => exts.iter().any(stores_nothing),
        one => stores_nothing(one),
    };
    node.component == "Shape" && placeholder && sketch
}

/// Whether R2 folds the placeholder `awaiting` to its sketch and the folded element writes the
/// element awaiting its path writes: a placeholder R2 would leave as it is keeps the path it
/// states, so nothing is left awaiting a path no rewrite asks the build for.
fn folds_to_sketch(registry: &Registry, awaiting: &Node) -> bool {
    let Some(folded) = registry.fold_element(awaiting) else {
        return false;
    };
    let sketched =
        matches!(folded.props.get("line"), Some(Prop::Object(l)) if l.contains_key("sketch"));
    let preserved = BTreeMap::new();
    let written = |node: &Node| {
        registry
            .shape_tree_xml(&[Child::from(node.clone())], &preserved)
            .ok()
            .map(|proof| proof.xml)
    };
    sketched && written(&folded).is_some_and(|xml| Some(xml) == written(awaiting))
}
