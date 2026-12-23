//! The texts of one slide that take more lines than their boxes hold, as `layout-overflow` finds
//! them, with where their lines run past: what a window marks on the slide it shows.
//!
//! One edit: one slide read, its texts taken from the cache but for the ones the edit changed;
//! no other slide is looked at.
//!
//! Bound: the texts of the slides read, which the cache holds.

use std::collections::BTreeSet;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::DocumentFaces;
use typecore_font::AppFonts;
use typecore_text::BlockAnchor;
use typecore_units::rotation_to_degrees;

use super::access::Checks;
use super::cache::InventoryCache;
use super::found::{Found, place};
use super::inventory::{self, Item};
use super::layout;
use super::memo::measured;
use super::report::EmuBox;
use crate::config::deck_config;
use crate::{DeckModel, DocumentFiles};

/// A text that takes more lines than its box holds. Lengths are in EMU.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Overflow {
    /// The element's frame on the slide, before its own turn.
    pub frame: EmuBox,
    /// The element's own turn, clockwise about the middle of its frame, in degrees.
    pub turn: f64,
    /// How much taller than the frame the text is, as the finding tells it.
    pub past: i64,
    /// How far its lines run past the frame's top edge and past its bottom edge: at the bottom for
    /// a text held at the top, at both for one held in the middle. Both are 0 where the lines
    /// fill no more than the frame's insets, and for words that run down.
    pub above: i64,
    pub below: i64,
}

impl Overflow {
    /// The overflow of `item`, whose text takes more lines than its box holds.
    fn of(item: &Item<'_>) -> Option<Self> {
        let (frame, text) = (item.frame?, item.text.as_ref()?);
        let past = text.overflow;
        let (top, bottom) = (text.rect.y - frame.y, frame.bottom() - text.rect.bottom());
        let (above, below) = match text.anchor {
            Some(BlockAnchor::Top) => (0, past - bottom),
            Some(BlockAnchor::Centre) => (past / 2 - top, past / 2 - bottom),
            Some(BlockAnchor::Bottom) => (past - top, 0),
            None => (0, 0),
        };
        Some(Overflow {
            frame: frame.into(),
            turn: rotation_to_degrees(item.turn),
            past,
            above: above.max(0),
            below: below.max(0),
        })
    }
}

/// The texts of the slide at the index `slide` of `built` that take more lines than their boxes
/// hold, in drawing order, without the ones the deck config keeps (`review.kept`). `built` is the
/// deck built from `files` and laid out with `fonts`; the deck's own faces are taken from `folder`
/// where their content is unchanged. The slide's texts are measured as
/// [`Inventory::read_slides_cached`](super::Inventory::read_slides_cached) measures them, the ones
/// measured before taken from `cache`, which holds only readings of that kind; its owner clears
/// it when a font under `fonts/` changes.
pub fn slide_overflows(
    built: &Built,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
    cache: &mut InventoryCache,
    slide: usize,
) -> Vec<Overflow> {
    let checks = Checks::for_fitting();
    let only = BTreeSet::from([slide]);
    let (slides, _) = inventory::read(
        built,
        files,
        fonts,
        false,
        folder,
        Some(cache),
        &checks,
        Some(&only),
    );
    let Some(read) = slides.first() else {
        return Vec::new();
    };
    let measured = measured(DeckModel::of(built));
    let mut found = Found::default();
    for item in &read.items {
        layout::overflow(read, item, measured, &mut found);
    }
    // A config that does not read is reported by the build, and keeps no finding.
    let kept = deck_config(files).unwrap_or_default().review.kept;
    place(found.into_findings(), built)
        .iter()
        .filter(|finding| !kept.iter().any(|k| k.keeps(&finding.diagnostic)))
        .filter_map(|finding| {
            let (_, location) = finding.at.first()?;
            let item = read.items.iter().find(|i| i.location == *location)?;
            Overflow::of(item)
        })
        .collect()
}
