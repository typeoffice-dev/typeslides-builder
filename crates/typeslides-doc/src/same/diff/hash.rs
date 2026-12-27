//! The hash of what a build made of a slide: its part, notes and comments, and what its
//! relationships target by content (a picture by its bytes, a chart, a diagram or a tag list
//! by its part), so a slide whose relationships target parts renumbered because the shared
//! parts before it moved hashes the same.

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::sync::Arc;

use blake3::Hasher;
use typecore_layout::NodeKind;
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_registry::layout::{PartPlan, PlanNode};
use typeslides_model::deck::Deck;

use typecore_doc::Built;
use typecore_registry::part::{PartHash, PartIndex};

use crate::DeckModel;

/// How much text is gathered before it is hashed: the hash reads several of its chunks at a
/// time, and `Debug` writes a few letters at a time.
const GATHERED: usize = 16 * 1024;

/// What is written into it fed to a BLAKE3, so a model's `Debug` text is hashed without being
/// held whole.
pub(in crate::same) struct Hashing {
    hasher: Hasher,
    text: String,
}

impl Hashing {
    pub(in crate::same) fn new() -> Self {
        Hashing {
            hasher: Hasher::new(),
            text: String::with_capacity(GATHERED),
        }
    }

    /// Hashes the text gathered so far.
    fn take_in(&mut self) {
        self.hasher.update(self.text.as_bytes());
        self.text.clear();
    }

    pub(in crate::same) fn finish(mut self) -> PartHash {
        self.take_in();
        PartHash(*self.hasher.finalize().as_bytes())
    }
}

impl fmt::Write for Hashing {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if self.text.len() + s.len() > GATHERED {
            self.take_in();
        }
        if s.len() > GATHERED {
            self.hasher.update(s.as_bytes());
        } else {
            self.text.push_str(s);
        }
        Ok(())
    }
}

/// The hash of the slide at `index` of `deck`, laid out by `plan`: the shape of its layout
/// tree is hashed with it (each node's style, a leaf's location), its keys left out, which
/// name sources and move with the lines above them.
pub(crate) fn slide_hash(deck: &Deck, index: usize, plan: Option<&PartPlan>) -> PartHash {
    let mut h = Hashing::new();
    if let Some(plan) = plan {
        tree_shape(&mut h, &plan.root);
    }
    if let Some(slide) = deck.slides.get(index) {
        // Writing into the hasher cannot fail.
        let _ = write!(
            h,
            "{:?}\u{1}{:?}\u{1}{:?}\u{1}{:?}\u{1}{:?}\u{1}{:?}",
            slide.key,
            slide.layout,
            slide.slide,
            slide.theme_override,
            slide.comments,
            slide.legacy_comments
        );
        targets(&mut h, deck, &slide.rels);
        if let Some(notes) = &slide.notes {
            let _ = write!(h, "\u{2}{:?}", notes.notes);
            targets(&mut h, deck, &notes.rels);
        }
    }
    h.finish()
}

/// The styles of a layout tree's nodes and the locations of its leaves, in tree order.
fn tree_shape(h: &mut Hashing, node: &PlanNode) {
    let _ = write!(h, "\u{4}{:?}", node.style.style());
    match &node.kind {
        NodeKind::Leaf(e) => {
            let _ = write!(h, "\u{5}{:?}", e.location);
        }
        NodeKind::Container(children) => {
            let _ = write!(h, "\u{6}{}", children.len());
            for c in children {
                tree_shape(h, c);
            }
        }
    }
}

/// Each relationship's ID, kind and what it targets, by content.
fn targets(h: &mut Hashing, deck: &Deck, rels: &[Relationship]) {
    for rel in rels {
        let _ = write!(h, "\u{3}{}\u{1}{:?}\u{1}", rel.id, rel.kind);
        target(h, deck, &rel.target);
    }
}

/// What a relationship targets, by content.
pub(in crate::same) fn target(h: &mut Hashing, deck: &Deck, to: &RelTarget) {
    let _ = match to {
        RelTarget::Asset(path) => write!(h, "asset {path} {:?}", deck.assets.id(path)),
        RelTarget::Chart(i) => write!(h, "chart {:?}", deck.charts.get(*i)),
        RelTarget::ExtendedChart(i) => {
            write!(h, "extended chart {:?}", deck.extended_charts.get(*i))
        }
        RelTarget::Diagram(i) => write!(h, "diagram {:?}", deck.diagrams.get(*i)),
        RelTarget::Product(ProductTarget::Part(i)) => write!(h, "tags {:?}", deck.tags.get(*i)),
        to @ (RelTarget::External(_)
        | RelTarget::Internal(_)
        | RelTarget::Workbook
        | RelTarget::Product(ProductTarget::Unit(_))) => write!(h, "{to:?}"),
    };
}

/// The slides of a build and their hashes, which a later build takes the hash of each slide it
/// shares with it from: a slide is the same slide when the build holds the very `Arc<Slide>`
/// the build before held, laid out by the very plan, relating parts of the same content.
///
/// Bound: one entry per slide of the build it was made of.
pub(crate) struct HashBasis {
    deck: Arc<Deck>,
    parts: PartIndex,
    plans: Vec<Option<Arc<PartPlan>>>,
    /// The index of each slide, by the address of the slide the deck holds.
    at: HashMap<usize, usize>,
}

impl HashBasis {
    /// The basis `built` makes for the build after it.
    pub(crate) fn of(built: &Built) -> Self {
        let deck_model = DeckModel::of(built);
        let mut plans = vec![None; deck_model.deck.slides.len()];
        for part in &built.plan.parts {
            // A slide's plan stands at the slide's position among the build's units.
            if let Some(slot) = built
                .parts
                .position(part.part.kind, &part.part.key)
                .and_then(|s| plans.get_mut(s))
            {
                *slot = Some(Arc::clone(part));
            }
        }
        HashBasis {
            deck: Arc::clone(&deck_model.deck),
            parts: built.parts.clone(),
            plans,
            at: deck_model
                .deck
                .slides
                .iter()
                .enumerate()
                .map(|(i, s)| (Arc::as_ptr(s) as usize, i))
                .collect(),
        }
    }

    /// The build's units and their hashes the basis was made of.
    pub(crate) fn parts(&self) -> &PartIndex {
        &self.parts
    }

    /// The hash of the slide at `index` of the build the basis was made of, for the slide at
    /// `now` of `deck` laid out from the same inputs: `None` when a part or file its
    /// relationships or its notes' name holds other content now (a corrected picture computed
    /// in place of its provisional one has the same path and other bytes), or when its comments
    /// differ (a legacy comment takes its author's ID and index again where a slide before it
    /// added a comment by the same author).
    pub(crate) fn hash_at(&self, index: usize, deck: &Deck, now: usize) -> Option<PartHash> {
        let slide = deck.slides.get(now)?;
        let before = self.deck.slides.get(index)?;
        // The very slide holds the very comments; a copy is compared.
        let same = (Arc::ptr_eq(before, slide)
            || before.comments == slide.comments
                && before.legacy_comments == slide.legacy_comments)
            && same_targets(&self.deck, deck, &slide.rels)
            && slide
                .notes
                .as_ref()
                .is_none_or(|n| same_targets(&self.deck, deck, &n.rels));
        same.then(|| self.parts.hash_at(index)).flatten()
    }

    /// The index in the build before and the hash of the slide at `index` of `deck`, laid out
    /// by `plan`, when the build before held that very slide: the slide itself, the plan and
    /// the content of every part its relationships name are those of the build before, so
    /// nothing the hash reads differs.
    pub(crate) fn hash_of(
        &self,
        deck: &Deck,
        index: usize,
        plan: Option<&Arc<PartPlan>>,
    ) -> Option<(usize, PartHash)> {
        let slide = deck.slides.get(index)?;
        let from = *self.at.get(&(Arc::as_ptr(slide) as usize))?;
        let before = self.plans.get(from)?.as_ref();
        let same_plan = match (before, plan) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        (same_plan
            && same_targets(&self.deck, deck, &slide.rels)
            && slide
                .notes
                .as_ref()
                .is_none_or(|n| same_targets(&self.deck, deck, &n.rels)))
        .then(|| self.parts.hash_at(from).map(|hash| (from, hash)))
        .flatten()
    }
}

/// Whether each relationship of `rels` names, in `now`, the content it names in `before`: a
/// file by its content, a part by its index.
fn same_targets(before: &Deck, now: &Deck, rels: &[Relationship]) -> bool {
    rels.iter().all(|rel| match &rel.target {
        RelTarget::Asset(path) => before.assets.id(path) == now.assets.id(path),
        RelTarget::Chart(i) => before.charts.get(*i) == now.charts.get(*i),
        RelTarget::ExtendedChart(i) => {
            before.extended_charts.get(*i) == now.extended_charts.get(*i)
        }
        RelTarget::Diagram(i) => before.diagrams.get(*i) == now.diagrams.get(*i),
        RelTarget::Product(ProductTarget::Part(i)) => before.tags.get(*i) == now.tags.get(*i),
        // Written into the hash as the relationship states them, which the shared slide holds.
        RelTarget::External(_)
        | RelTarget::Internal(_)
        | RelTarget::Workbook
        | RelTarget::Product(ProductTarget::Unit(_)) => true,
    })
}
