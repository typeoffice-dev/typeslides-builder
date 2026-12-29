//! Equality tiers (`docs/design/import-restructuring.md`, 「같음의 등급」): whether two built
//! decks are the same deck at a tier, and where they differ, as key-based model paths.
//!
//! Both decks are assembled into their parts and compared part by part, so a path names the
//! XML the model writes (`slide:plan/shape:title/spPr/prstGeom/avLst`). A slide, a slide
//! layout and a master are named by their keys; a shape-tree element by its JSX key, which
//! the build's sites hold, or by its place in the shape tree where it has none.

mod applied;
mod canonical;
mod content;
mod design;
mod diff;
mod xml;

use std::collections::BTreeSet;
use typeslides_registry::{part_sites, sited_parts};

use typecore_registry::Source;

pub(crate) use applied::{applied_text, canonical_runs, shape_at};
pub use content::{ChartContent, ContentSummary, SeriesContent, SlideContent};
pub use design::design_hash;
pub use diff::{
    DeckDiff, ElementDiff, ElementName, FieldChange, Moved, SlideChange, SlideDiff, SlideOrder,
    deck_diff, element_frame, paired_elements, slide_difference,
};
pub(crate) use diff::{
    Entry, HashBasis, c_nv_pr, creation_keys, entries_in, same_drawn, slide_hash,
};

use typecore_doc::Built;
use typecore_doc::DocError;
use typecore_doc::{Difference, FieldPath, Tier};
use xml::{Parts, compare_xml, shape_segment, site_part_path};

use crate::DeckModel;

/// Whether `a` and `b` are the same deck at `tier`, and where they differ when they are not.
/// Shapes are named by the keys the builds' sites record.
pub fn same_deck(a: &Built, b: &Built, tier: &Tier) -> Result<(), Vec<Difference>> {
    let differences = differences(a, b, tier).unwrap_or_else(|e| {
        vec![Difference {
            path: FieldPath::new("package"),
            left: String::new(),
            right: e.to_string(),
        }]
    });
    if differences.is_empty() {
        Ok(())
    } else {
        Err(differences)
    }
}

fn differences(a: &Built, b: &Built, tier: &Tier) -> Result<Vec<Difference>, DocError> {
    let a_model = DeckModel::of(a);
    if *tier == Tier::Content {
        return Ok(ContentSummary::of(&a_model.deck)?
            .differences(&ContentSummary::of(&DeckModel::of(b).deck)?));
    }
    let left = Parts::of(a)?;
    let right = Parts::of(b)?;
    let mut out = Vec::new();
    // The slide order is the deck's own: the parts would not show it, since slides are
    // matched by key.
    let order = |b: &Built| -> Vec<String> {
        DeckModel::of(b)
            .deck
            .slides
            .iter()
            .map(|s| s.key.clone())
            .collect()
    };
    if order(a) != order(b) {
        out.push(Difference {
            path: FieldPath::new("slides"),
            left: order(a).join(", "),
            right: order(b).join(", "),
        });
    }
    // Parts are matched by path, so a slide is compared with the slide of its key wherever
    // the deck puts it.
    let mut seen = BTreeSet::new();
    for path in left.paths().chain(right.paths()) {
        if !seen.insert(path.as_str()) {
            continue;
        }
        match (left.at(path), right.at(path)) {
            (Some(l), Some(r)) if l == r => {}
            (Some(l), Some(r)) if *tier != Tier::Package => {
                match (std::str::from_utf8(l), std::str::from_utf8(r)) {
                    (Ok(lx), Ok(rx)) => compare_xml(path, lx, rx, &left, &right, &mut out),
                    _ => out.push(Difference {
                        path: FieldPath::new(path.clone()),
                        left: format!("{} bytes", l.len()),
                        right: format!("{} bytes", r.len()),
                    }),
                }
            }
            (l, r) => out.push(Difference {
                path: FieldPath::new(path.clone()),
                left: l.map_or("absent".into(), |l| format!("{} bytes", l.len())),
                right: r.map_or("absent".into(), |r| format!("{} bytes", r.len())),
            }),
        }
    }
    match tier {
        Tier::Field(paths) => out.retain(|d| !paths.iter().any(|p| p.covers(&d.path))),
        Tier::Applied => applied::drop_unapplied(a, b, &mut out),
        _ => {}
    }
    Ok(out)
}

/// Whether two XML texts of one part are the same at `tier`: byte-equal at tier A, equal in
/// their canonical form ([`canonical`]) at tier B and under. P1 compares a part's shape tree
/// written with and without a candidate by this.
pub(crate) fn same_part_xml(left: &str, right: &str, tier: &Tier) -> bool {
    if left == right {
        return true;
    }
    if *tier == Tier::Package {
        return false;
    }
    let read = |xml: &str| {
        roxmltree::Document::parse(xml).ok().map(|d| {
            let mut e = canonical::read_element(d.root_element());
            canonical::canonicalise(&mut e);
            e
        })
    };
    match (read(left), read(right)) {
        (Some(l), Some(r)) => l == r,
        _ => false,
    }
}

/// The path of the shape-tree element written at `source` in `built`, as [`same_deck`] names
/// it: the path the paths a safe fix declares are under. `None` for a source no shape-tree
/// element was written at.
pub fn element_field_path(built: &Built, source: &Source) -> Option<FieldPath> {
    let deck_model = DeckModel::of(built);
    let (part, site) = sited_parts(&built.sites, &deck_model.deck)
        .find(|(_, s)| s.site.source.as_ref() == Some(source))?;
    let mut path = site_part_path(&deck_model.deck, part)?;
    let own = part_sites(&built.sites, &deck_model.deck, part);
    for depth in 1..=site.location.len() {
        let location = &site.location[..depth];
        let key = own
            .iter()
            .find(|s| s.part == site.part && s.location == location)
            .and_then(|s| s.site.element.as_ref()?.key.as_deref());
        path.push('/');
        path.push_str(&shape_segment(key, location));
    }
    Some(FieldPath(path))
}
