//! The review diagnostics of a built deck (`docs/design/agent-authoring.md`, visual review
//! diagnostics, layout report, structure fingerprint): computed from its layout and its
//! inherited values, never from a rendered picture, over its slides.
//!
//! Every threshold comes from the deck policy of the deck config, and a check whose key the
//! policy lacks does not run; only the contrast thresholds have defaults. The overflow,
//! off-slide and font substitution checks need no threshold and always run.

mod access;
mod cache;
mod calls;
mod capacity;
mod composition;
mod found;
mod geometry;
mod inventory;
mod kept;
mod layout;
mod memo;
mod named;
mod overflow;
mod parallel;
mod report;
mod rhythm;
mod room;
mod runs;
mod stored;
mod style;
mod visual;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_font::{AppFonts, FontSubstitution};
use typecore_registry::Diagnostic;
use typeslides_registry::plan::PlanFile;

use self::access::Checks;
use self::found::Finding;
use self::inventory::Slide;
use crate::DeckModel;
use crate::DocumentFiles;
use crate::config::{DeckConfig, deck_config};
use crate::plan::read_plan;
use typecore_doc::DocumentFaces;

pub use cache::InventoryCache;
pub use capacity::{
    Autofit, Capacity, MeasureCache, PlaceholderMeasure, REFERENCE_TEXTS, placeholder_measures,
    placeholder_measures_with, scheme_uses,
};
pub(crate) use found::{PlacedBy, element_site, slide_site};
pub use memo::{ReviewMemo, StyleInUse};
pub use overflow::{Overflow, slide_overflows};
pub use report::{
    EXCERPT_CHARS, ElementKind, ElementRecord, EmuBox, FingerprintRun, FontUse, OverlapRecord,
    RenderReason, SlideRecord, TextRecord, fingerprint_runs, slide_records, slide_records_with,
};
pub use rhythm::{Composition, Fingerprint, fingerprint};
pub use stored::{MEASURES, MEASURES_MAX_BYTES};
pub use visual::{LowContrast, LowWords};

thread_local! {
    /// The inventories read on this thread, the work a caller sharing one is counted by.
    static READS: Cell<u64> = const { Cell::new(0) };
}

/// The inventories read on the calling thread so far ([`Inventory::read`]): reading one
/// measures every text of the deck, the costliest step of the review and the reports.
pub fn inventory_reads() -> u64 {
    READS.with(Cell::get)
}

/// One reading of a built deck's slides: every shape-tree element with its frame, its fill
/// and its text measured at its frame, and the families its text named that another face
/// answered. The review diagnostics ([`review_of`]), the slide records
/// ([`slide_records_of`]), the conventions ([`conventions_of`]) and the structure
/// fingerprints ([`fingerprints_of`]) all read it, so a caller wanting several measures the
/// deck once. It holds the deck config and the plan file read from the deck's files with it.
pub struct Inventory<'d> {
    built: &'d Built,
    slides: Vec<inventory::Slide<'d>>,
    /// The answers each slide's measuring asked for, beside `slides`.
    asked: Vec<Vec<FontSubstitution>>,
    config: DeckConfig,
    plan: Option<PlanFile>,
}

impl<'d> Inventory<'d> {
    /// Reads `built`, the deck built from `files` and laid out with `fonts`.
    pub fn read(
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
    ) -> Self {
        Self::reading(built, files, fonts, &mut DocumentFaces::default(), None)
    }

    /// [`Inventory::read`] taking the fonts under `fonts/` from `folder` where their content
    /// is unchanged: a caller that built `built` through a [`Memo`](crate::Memo) hands it
    /// the faces that build parsed ([`Memo::deck_faces`](crate::Memo::deck_faces)).
    pub fn read_with(
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
    ) -> Self {
        Self::reading(built, files, fonts, folder, None)
    }

    /// [`Inventory::read_with`], taking each slide measured before from `cache` and keeping
    /// the slides measured now in it.
    pub fn read_cached(
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: &mut InventoryCache,
    ) -> Self {
        Self::reading(built, files, fonts, folder, Some(cache))
    }

    /// [`Inventory::read_with`] reading only the slides at the indices `only` where their
    /// records are the ones a reading of every slide gives them: where the deck config keeps
    /// no review finding. A kept finding marks the elements it was found at, and the findings
    /// judged across slides (`contrast-low`, `style-divergent`) need every slide, so with one
    /// kept every slide is read. A slide's own texts are measured alike either way.
    pub fn read_slides(
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        only: &BTreeSet<usize>,
    ) -> Self {
        Self::reading_only(built, files, fonts, folder, None, Some(only), false)
    }

    /// [`Inventory::read_slides`] taking each slide measured before from `cache` and keeping
    /// the slides measured now in it, without measuring the texts again by the extracted
    /// table's rows of the substituted families (`font-substituted` reads those lines) and
    /// without searching for an overflowing text's fitting size, which stays `None`: the
    /// texts' own lines and boxes, as a caller fitting text to its boxes reads them. A slide's
    /// own texts are measured as [`Inventory::read`] measures them. `cache` holds only
    /// readings of this kind.
    pub fn read_slides_cached(
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: &mut InventoryCache,
        only: &BTreeSet<usize>,
    ) -> Self {
        Self::reading_only(built, files, fonts, folder, Some(cache), Some(only), true)
    }

    /// [`Inventory::read_slides`] taking each text measured before from `cache` and keeping
    /// the texts measured now in it; the texts of the slides not read stay in it. The texts are
    /// measured as [`Inventory::read_cached`] measures them, whose cache may be this one.
    pub fn read_slides_kept(
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: &mut InventoryCache,
        only: &BTreeSet<usize>,
    ) -> Self {
        Self::reading_only(built, files, fonts, folder, Some(cache), Some(only), false)
    }

    fn reading(
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: Option<&mut InventoryCache>,
    ) -> Self {
        Self::reading_only(built, files, fonts, folder, cache, None, false)
    }

    fn reading_only(
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: Option<&mut InventoryCache>,
        only: Option<&BTreeSet<usize>>,
        fitting: bool,
    ) -> Self {
        READS.with(|r| r.set(r.get() + 1));
        // A config that does not read is reported by the build, a plan by `check_plan`.
        let config = deck_config(files).unwrap_or_default();
        let plan = read_plan(files).ok().flatten();
        let mut checks = Checks::new(plan.as_ref(), &config);
        checks.fitting = fitting;
        let only = only.filter(|_| config.review.kept.is_empty());
        let (slides, asked) =
            inventory::read(built, files, fonts, !fitting, folder, cache, &checks, only);
        Inventory {
            built,
            slides,
            asked,
            config,
            plan,
        }
    }
}

/// The review diagnostics of `built`, the deck built from `files`: its layout codes
/// (`layout-overflow`, `layout-off-slide`, `layout-overlap`, `font-substituted`), its visual
/// codes (`density`, `contrast-low`, `contrast-theme-slot`, `letter-spacing-cjk`,
/// `line-pitch-tight`, `alignment-drift`, `size-unanchored`), its style codes
/// (`style-divergent`, `override-redundant`), its rhythm codes (`repetition-run`, and
/// `rhythm-breathing-dense` over the slides the plan file among `files` marks as a rest),
/// its accessibility codes (`alt-text-missing`, `slide-title-missing`,
/// `slide-title-duplicate`, `reading-order`, `table-header-missing`) and its composition
/// codes (`comparison-unequal` and `focus-competing`, over the slides whose planned intent
/// is `equal-comparison` and `focal-claim`).
/// `fonts` are the app font set the deck was laid out with. A finding the deck config keeps
/// (`review.kept`) is information, its reason beside its message.
pub fn review(
    built: &Built,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
) -> Vec<Diagnostic> {
    review_of(&Inventory::read(built, files, fonts))
}

/// [`review`] over a deck already read.
pub fn review_of(inventory: &Inventory<'_>) -> Vec<Diagnostic> {
    memo::kept(
        findings(
            &inventory.slides,
            &inventory.asked,
            inventory.built,
            &inventory.config,
            inventory.plan.as_ref(),
        ),
        &inventory.config,
    )
}

/// Every review diagnostic of `slides` (each beside the answers its measuring asked for) with
/// the elements it was found at, placed, before `review.kept` lowers the findings the author
/// keeps: the slides' reviews judged together, as a [`ReviewMemo`] judges the ones it keeps.
fn findings(
    slides: &[Slide<'_>],
    asked: &[Vec<FontSubstitution>],
    built: &Built,
    config: &DeckConfig,
    plan: Option<&PlanFile>,
) -> Vec<Finding> {
    let model = DeckModel::of(built);
    let reviews: Vec<memo::SlideReview> = slides
        .iter()
        .zip(asked)
        .map(|(s, a)| memo::SlideReview::of(s, model, a, config, plan))
        .collect();
    let reviews: Vec<(usize, &memo::SlideReview)> =
        slides.iter().map(|s| s.index).zip(&reviews).collect();
    let substitutions = memo::substitutions(&reviews, built);
    memo::judge(&reviews, built, config, plan, &substitutions)
}

/// The value most slides holding one placeholder of one layout give one of its properties:
/// the deck's convention for it, which `style-divergent` reports the other slides against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Convention {
    /// The slide layout's id.
    pub layout: String,
    /// The placeholder's `type` and `idx`.
    pub placeholder: (String, Option<i64>),
    /// `frame` (x, y, width and height in centimetres), `size` (the first visible run's
    /// drawn size) or `color` (its glyph color).
    pub property: &'static str,
    /// For `color`, the background class (`dark`, `light`, `other`) of the slides it was
    /// counted among.
    pub background: Option<&'static str>,
    pub value: String,
    /// The frame, in EMU, where the property is `frame`.
    pub frame: Option<EmuBox>,
    /// How many of the slides give it the value, and how many hold the placeholder.
    pub count: usize,
    pub of: usize,
}

/// Every convention of the deck's placeholders, by layout, placeholder and property.
pub fn conventions(
    built: &Built,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
) -> Vec<Convention> {
    conventions_in(&inventory::slides(
        built,
        files,
        fonts,
        &mut DocumentFaces::default(),
    ))
}

/// [`conventions`] of a deck already read.
pub fn conventions_of(inventory: &Inventory<'_>) -> Vec<Convention> {
    conventions_in(&inventory.slides)
}

fn conventions_in(slides: &[inventory::Slide<'_>]) -> Vec<Convention> {
    let placeholders: Vec<(&'static str, Vec<style::Placeholder>)> =
        slides.iter().map(style::placeholders).collect();
    let styled: Vec<style::Styled<'_>> = slides
        .iter()
        .zip(&placeholders)
        .map(|(s, (background, placeholders))| style::Styled {
            index: s.index,
            key: s.key,
            layout: s.layout,
            background,
            placeholders,
        })
        .collect();
    conventions_among(&styled)
}

/// Every convention of the placeholders of `styled`.
fn conventions_among(styled: &[style::Styled<'_>]) -> Vec<Convention> {
    style::majorities(styled)
        .into_iter()
        .map(|m| Convention {
            frame: (m.property == "frame")
                .then(|| {
                    m.members
                        .iter()
                        .find(|(_, v)| v.as_ref() == Some(&m.value))
                        .and_then(|((si, pi), _)| styled[*si].placeholders[*pi].frame)
                        .map(EmuBox::from)
                })
                .flatten(),
            layout: m.layout,
            placeholder: m.placeholder,
            property: m.property,
            background: m.background,
            value: m.value,
            count: m.count,
            of: m.of,
        })
        .collect()
}

/// Every slide of a deck already read, as the layout report reads it ([`slide_records`]).
pub fn slide_records_of(inventory: &Inventory<'_>) -> Vec<SlideRecord> {
    report::records(
        &inventory.slides,
        &inventory.asked,
        inventory.built,
        &inventory.config,
        inventory.plan.as_ref(),
    )
}

/// Every slide's structure fingerprint of a deck already read, in slide order
/// ([`fingerprint`]).
pub fn fingerprints_of(inventory: &Inventory<'_>) -> Vec<Fingerprint> {
    rhythm::fingerprints(&inventory.slides)
}
