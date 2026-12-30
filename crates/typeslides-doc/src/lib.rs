//! The deck built from its sources: evaluation, model and identifiers. The deck's single
//! owner, with its write lock and file watching, is `typeslides-session`, which builds
//! through this crate.
//!
//! A deck's sources are its files by deck-relative path. [`build`] transforms every TSX and
//! TS source (`typeslides-author`), evaluates the entry module (`typeslides-script`),
//! builds the parts from the tree it evaluates to (`typeslides-registry`), and
//! [`export_pptx`] writes them as a package (`typeslides-pptx`). [`Memo`] runs the same
//! build again, taking from the build before it what the same input computes.

// The deck model nests deep enough that the compiler checks a shared deck or slide is `Send`
// and `Sync` past its default depth.
#![recursion_limit = "256"]

mod changes;
mod check;
mod cleanup;
mod components;
mod config;
mod embed_fonts;
pub mod fix_kinds;
mod hidden;
mod import;
mod ink;
mod layout;
mod lint;
mod locator;
mod memo;
mod narration;
mod patch;
mod placed;
mod plan;
mod recorded_ink;
mod replaced;
mod review;
mod same;
mod slide_stub;
mod slides_memo;
mod terms;
mod theme_slots;
mod timings;
mod variants;
mod write_back;

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::Arc;

pub use changes::{
    ChangeWork, Fresh, SlideKeys, changes_between, changes_between_counting, drawn_changes_between,
    presentation_redraws,
};
pub use check::{package_diagnostics, package_diagnostics_deferred, package_diagnostics_with};
pub use cleanup::{element_form, omit_inherited};
pub use config::{
    Breathing, CONFIG, Contrast, DeckConfig, DeckPolicy, FontSlot, Length, LintSettings, Ratio,
    Repetition, Rhythm, TextRole, Typography, config_schema, deck_config,
};
pub use embed_fonts::{
    EmbedFonts, EmbeddedFace, FaceSource, FontEmbedding, NotEmbedded, NotEmbeddedReason, Slot,
    embed_fonts,
};
pub use hidden::{HiddenError, slides_hidden_patches};
pub use import::{
    ImportForm, ImportMetrics, ImportOptions, ImportPlace, ImportPlaces, ImportReport, Imported,
    ImportedClip, Normalisations, RewriteCount, WEB_SLIDES, default_master, default_page_master,
    default_page_placeholder, default_placeholder, import_against, import_clip, import_clip_into,
    import_pptx, import_pptx_deferred, import_pptx_with, import_pptx_with_options,
    inserted_layout_name, inserted_theme_name,
};
pub use ink::{INK_FOLDER, InkChange, InkEdit, InkEditError, ink_box, ink_part, slide_ink_edit};
pub use layout::{
    DeckEmbedded, DiagramNote, ElementInfo, InstalledUse, InstalledUses, LayoutFailure, LayoutInfo,
    PartInfo, SlideTrial, WordSizes, folder_faces_changed, text_resolver, text_resolver_reporting,
    text_resolver_with,
};
pub use lint::hex_colors;
pub use locator::{
    DeckOrigin, ElementMatch, HASH_DIGITS, Locator, LocatorElement, LocatorError, LocatorWork,
    Resolved, SlideMatch, element_default_name, element_text, element_text_in, key_location,
    locate, locate_in, locator_work, resolve, resolve_in, slide_content_hash,
};
pub use memo::{Memo, Slides};
pub use narration::{
    NARRATION_FOLDER, Narration, NarrationAudio, NarrationEdit, NarrationError, has_narration,
    narration_edit, recording_clear_edit, sound_icon,
};
pub use placed::{DESCRIBED_WORDS, KeptPlaces, place_diagnostics, slide_nodes};
pub use plan::{
    PLAN, PlanCheck, PlanMemo, body_text, check_plan, compare_plan, plan_rows_renamed, planned_as,
    read_plan, slide_title, title_shape,
};
pub use recorded_ink::{RecordedStroke, ink_actions, ink_frame};
pub use review::{
    Autofit, Capacity, Composition, Convention, EXCERPT_CHARS, ElementKind, ElementRecord, EmuBox,
    Fingerprint, FingerprintRun, FontUse, Inventory, InventoryCache, LowContrast, LowWords,
    MEASURES, MEASURES_MAX_BYTES, MeasureCache, Overflow, OverlapRecord, PlaceholderMeasure,
    REFERENCE_TEXTS, RenderReason, ReviewMemo, SlideRecord, StyleInUse, TextRecord, conventions,
    conventions_of, fingerprint as structure_fingerprints, fingerprint_runs, fingerprints_of,
    inventory_reads, placeholder_measures, placeholder_measures_with, review, review_of,
    scheme_uses, slide_overflows, slide_records, slide_records_of, slide_records_with,
};
pub use same::{
    ChartContent, ContentSummary, DeckDiff, ElementDiff, ElementName, FieldChange, Moved,
    SeriesContent, SlideChange, SlideContent, SlideDiff, SlideOrder, deck_diff, design_hash,
    element_field_path, element_frame, paired_elements, same_deck, slide_difference,
};
pub use slides_memo::{SlidesMemo, SlidesWork};
pub use terms::{GLOSSARY, TermReview};
pub use theme_slots::SlideColors;
pub use timings::{RecordedTimes, timing_clear_edit, timings_edit};
use typecore_doc::data;
use typecore_doc::data::DataInputs;
pub use typecore_doc::data::{DataFile, DataReport, DataStatus, DataUse};
use typecore_doc::variants::{OverlayFiles, VariantEvaluated, apply};
use typecore_font::AppFonts;
use typecore_layout::taffy::{Display, FlexDirection};
use typecore_layout::{Laid, NodeKind};
pub use typecore_model::assets::{AssetError, DocumentFiles, FileBytes};
use typecore_package::{CryptoError, Question};
use typecore_registry::layout::{LayoutPlan, PartPlan, PlanKey, PlanNode};
use typecore_registry::part::{PartHash, PartId, PartIndex, PartOrder};
use typecore_registry::sites::Sites;
pub use typecore_registry::steps;
use typecore_registry::steps::{block_on, yield_now};
pub use typecore_registry::variants::{Axis, VariantFile, VariantSelection, variant_path};
pub use typecore_registry::{
    Applicability, Code, Diagnostic, ElementRef, ExpectedRange, Fix, KeyRules, Measured, Severity,
    SourceEdit,
};
pub use typecore_registry::{BuildPhase, BuildProgress};
use typecore_registry::{Child, Node, Profile, Profiles};
pub use typecore_text::terms::{
    DICTIONARY_SHA256, DictionaryError, DictionaryState, dictionary_state, install_dictionary,
};
use typeslides_model::deck::Deck;
use typeslides_pptx::clipboard::ClipError;
use typeslides_pptx::{AssembleError, DisassembleError, MergeError, PptxError, date_package};
pub use typeslides_pptx::{Properties, SavedAt, titled_part};
use typeslides_registry::contract::DeckComponents;
use typeslides_registry::kinds::SLIDE;
use typeslides_registry::layout::PartRef;
use typeslides_registry::{
    Built as RegistryBuilt, CommentIndex, CommentSites, PRESENTATION_COMPONENTS, Registry,
    SlideMemo, SlideTally, build_deck_preview_stepping, build_deck_stepping, build_deck_with,
};
pub use variants::{PRESENTATION_VARIANTS, export_name, variants_report};
pub use write_back::{RoundTrip, WriteBack, round_trip};

/// The file a deck's sources start from.
pub const ENTRY: &str = "deck.tsx";

/// What a deck refuses of its own building and writing, which the shared build carries as
/// its product error (`DocError::Product`).
#[derive(Debug)]
pub enum DeckError {
    /// The parts could not be put into a package.
    Assemble(AssembleError),
    /// The package could not be written.
    Write(PptxError),
    /// A package could not be read.
    Read(PptxError),
    /// A package read has no deck.
    Disassemble(DisassembleError),
    /// The deck's `Box`es and item props could not be laid out.
    Layout(LayoutFailure),
    /// A clipboard package could not be read.
    Clip(ClipError),
    /// An edit could not be written into the package the deck was imported from.
    Merge(MergeError),
}

impl fmt::Display for DeckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeckError::Assemble(e) => write!(f, "{e}"),
            DeckError::Write(e) => write!(f, "{e}"),
            DeckError::Read(e) => write!(f, "{e}"),
            DeckError::Disassemble(e) => write!(f, "{e}"),
            DeckError::Layout(e) => write!(f, "{e}"),
            DeckError::Clip(e) => write!(f, "{e}"),
            DeckError::Merge(e) => write!(f, "{e}"),
        }
    }
}

impl Error for DeckError {}

impl ProductError for DeckError {
    /// An assembly refusal as its code without a source position; a package that cannot be
    /// read or written, a layout that failed and a refused clipboard or merge have no code.
    fn diagnostics(&self) -> Vec<Diagnostic> {
        match self {
            DeckError::Assemble(e) => vec![assembly(e)],
            DeckError::Write(_)
            | DeckError::Read(_)
            | DeckError::Disassemble(_)
            | DeckError::Layout(_)
            | DeckError::Clip(_)
            | DeckError::Merge(_) => Vec::new(),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    /// An encrypted package asks for its password, a wrong password for another, a package whose
    /// integrity check fails asks whether to open it anyway, and one that needs repairing asks
    /// whether to repair it.
    fn question(&self) -> Option<Question> {
        match self {
            DeckError::Read(PptxError::Encrypted) => Some(Question::Password),
            DeckError::Read(PptxError::Encryption(CryptoError::WrongPassword)) => {
                Some(Question::WrongPassword)
            }
            DeckError::Read(PptxError::Encryption(CryptoError::Integrity)) => {
                Some(Question::Unverified)
            }
            DeckError::Read(PptxError::NeedsRepair(_)) => Some(Question::Repair),
            _ => None,
        }
    }

    /// A layout that failed fails again for the same inputs; every other refusal is met anew.
    fn kept(&self) -> bool {
        matches!(self, DeckError::Layout(_))
    }
}

impl From<DeckError> for DocError {
    fn from(error: DeckError) -> Self {
        DocError::Product(Arc::new(error))
    }
}

/// The code of what assembling a package refused.
fn assembly(e: &AssembleError) -> Diagnostic {
    let code = match e {
        AssembleError::NoMaster | AssembleError::NotesWithoutMaster { .. } => Code::RequiredMissing,
        AssembleError::UnknownLayout { .. } => Code::LayoutUnknown,
        AssembleError::DuplicateKey(_) => Code::KeyDuplicate,
        AssembleError::SectionMembership { .. } => Code::ChildNotAllowed,
        AssembleError::DanglingTarget { .. } | AssembleError::UnlinkedSlideJump { .. } => {
            Code::ReferenceDangling
        }
        AssembleError::UnknownFileType(_) => Code::ValueInvalid,
        AssembleError::Workbook(_) => Code::PartInvalid,
        AssembleError::Asset(_) => Code::AssetMissing,
        AssembleError::RefusedAdjusts { .. } => Code::AdjustPartial,
    };
    Diagnostic::new(code, e.to_string())
}

/// Whether a changed file is one the queries read and no build does: the plan file, the
/// glossary and a deck component's text. A change to any other file that is not a module can
/// change the build.
pub fn is_query_input(path: &str) -> bool {
    path == PLAN || path == GLOSSARY || components::is_component_strings(path)
}

pub use components::is_component_record;

use typecore_author::{jsx_tags, one_import_renamed};
use typecore_script::Host;
/// A deck's evaluated tree and the error elements of its evaluation, as diagnostics.
pub use typecore_script::{Evaluated, Renewed};
use typeslides_author::{presentation, transform};
use typeslides_script::evaluate_with_host;
// The folder reading below shares its name with the shared one it calls, named through the
// crate.
#[cfg(not(target_arch = "wasm32"))]
use typecore_doc as shared;
use typecore_doc::OwnFolder;
use typecore_doc::{
    Built, DocError, DocumentFaces, DocumentModel, ModuleIndexes, ProductError, VariantCache,
    is_module, profiles, transform_modules, variables_findings,
};
#[cfg(not(target_arch = "wasm32"))]
use typecore_doc::{Files, Sources};
use typecore_model::assets::AssetSource;

/// Transforms every module source and evaluates `entry`, its data reads answered from the
/// deck's data files.
pub fn evaluate(files: &dyn DocumentFiles, entry: &str) -> Result<Evaluated, DocError> {
    evaluate_reading(
        files,
        entry,
        &DataInputs::of(files, &PRESENTATION_COMPONENTS),
    )
}

fn evaluate_reading(
    files: &dyn DocumentFiles,
    entry: &str,
    inputs: &DataInputs,
) -> Result<Evaluated, DocError> {
    let mut tags = BTreeMap::new();
    let mut modules = transform_modules(
        files,
        |_| None,
        |path, text, _| {
            tags.insert(path.to_string(), jsx_tags(path, text));
            transform(path, text).map(Arc::from)
        },
    )?;
    components::link(files, entry, &mut modules, &|path| tags.get(path));
    let host: Arc<dyn Host> = Arc::new(data::DataHost(Arc::clone(inputs.store())));
    evaluate_with_host(modules, entry, Some(host)).map_err(DocError::Script)
}

/// [`evaluate`] in `selection`: the chosen options' values and translations applied to module
/// copies, the positions of what they evaluate to moved back to the sources as written, and the
/// selection applied to the tree. A `variant-invalid` of the settings or the files keeps the
/// deck from being evaluated.
pub fn evaluate_variant(
    files: &dyn DocumentFiles,
    entry: &str,
    selection: &VariantSelection,
) -> Result<VariantEvaluated, DocError> {
    let checked = Checked::of(files);
    let default = DeckConfig::default();
    let config = checked.config.as_ref().unwrap_or(&default);
    let applied = apply(
        files,
        &PRESENTATION_VARIANTS,
        config.variants.as_ref(),
        selection,
        &mut VariantCache::default(),
    );
    if applied.findings.iter().any(Diagnostic::is_error) {
        return Err(DocError::Model(applied.findings));
    }
    let copies = OverlayFiles {
        base: files,
        overlays: &applied.overlays,
    };
    let inputs = DataInputs::of(&copies, &PRESENTATION_COMPONENTS);
    let evaluated =
        evaluate_reading(&copies, entry, &inputs).map_err(|e| applied.script_error(e))?;
    let data = applied.data_report(inputs.report(&copies));
    let mut selected = applied.finish(evaluated, selection);
    selected.data = data;
    Ok(selected)
}

/// Every module among `files` that reads, by path.
fn read_modules(files: &dyn DocumentFiles) -> Vec<(&str, FileBytes<'_>)> {
    files
        .paths()
        .filter(|p| is_module(p))
        .filter_map(|path| Some((path, files.read(path).ok()?)))
        .collect()
}

/// The syntax lint of every module among `files` checked as authored; with `kept`, a module
/// whose text is the one it holds gives what it gave then, read without comparing when
/// `kept` was told it is unchanged ([`lint::ModuleLints::unchanged`]). Run in steps
/// (`typecore_registry::steps`): it yields after each module it reads.
async fn lint_modules(
    files: &dyn DocumentFiles,
    profiles: &Profiles,
    kept: Option<&mut lint::ModuleLints>,
) -> Vec<Diagnostic> {
    one_import_renamed(module_lints(files, profiles, kept).await)
}

/// [`lint_modules`] with each module's `import-renamed` warnings as they are.
async fn module_lints(
    files: &dyn DocumentFiles,
    profiles: &Profiles,
    kept: Option<&mut lint::ModuleLints>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some(kept) = kept else {
        for (path, bytes) in read_modules(files) {
            if profiles.of(path) != Profile::Authored {
                continue;
            }
            if let Ok(text) = std::str::from_utf8(&bytes) {
                out.extend(typeslides_author::lint(path, text));
            }
        }
        return out;
    };
    kept.start();
    for path in files.paths().filter(|p| is_module(p)) {
        if profiles.of(path) != Profile::Authored {
            continue;
        }
        if let Some(found) = kept.taken(path) {
            out.extend(found.iter().cloned());
            continue;
        }
        let Ok(bytes) = files.read(path) else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        out.extend(kept.lint(path, text));
        yield_now().await;
    }
    kept.finish();
    out
}

/// The deck config, or the finding that it does not read, and the lint profile of each
/// module by it (by the default config where it does not read).
#[derive(Clone)]
struct Checked {
    config: Result<DeckConfig, Box<Diagnostic>>,
    profiles: Profiles,
}

impl Checked {
    fn of(files: &dyn DocumentFiles) -> Self {
        let config = deck_config(files);
        let profiles = match &config {
            Ok(config) => profiles(files, &config.profiles),
            Err(_) => profiles(files, &DeckConfig::default().profiles),
        };
        Checked { config, profiles }
    }

    /// These, with the modules `paths` names read again from `files`: the config is as it
    /// was.
    fn updated(&self, files: &dyn DocumentFiles, paths: &BTreeSet<String>) -> Self {
        let default = DeckConfig::default();
        let config = self.config.as_ref().unwrap_or(&default);
        let read: Vec<(&str, Option<FileBytes<'_>>)> = paths
            .iter()
            .map(|p| (p.as_str(), files.read(p).ok()))
            .collect();
        let modules = read.iter().map(|(path, bytes)| {
            (
                *path,
                bytes.as_ref().and_then(|b| std::str::from_utf8(b).ok()),
            )
        });
        Checked {
            config: self.config.clone(),
            profiles: self.profiles.updated(modules, &config.profiles.rules()),
        }
    }
}

/// Builds the parts from what `evaluate` gave, taking unchanged slides and their lint
/// findings from `memo` where one is given: one run reports the deck config's, the evaluation's, the data references',
/// the lint's and the build's diagnostics together, and an error among them keeps the deck
/// from being built.
fn build_parts(
    evaluated: &Evaluated,
    files: &dyn DocumentFiles,
    checked: &Checked,
    variant_and_data_findings: &[Diagnostic],
    memo: Option<(&mut SlideMemo, &mut lint::LintMemo)>,
) -> Result<RegistryBuilt, DocError> {
    block_on(build_parts_stepping(
        evaluated,
        files,
        checked,
        variant_and_data_findings,
        memo,
        None,
    ))
}

/// [`build_parts`] run in steps (`typecore_registry::steps`): a build taking slides from a
/// memo yields after each slide a stage of it reads or builds anew.
async fn build_parts_stepping(
    evaluated: &Evaluated,
    files: &dyn DocumentFiles,
    checked: &Checked,
    variant_and_data_findings: &[Diagnostic],
    mut memo: Option<(&mut SlideMemo, &mut lint::LintMemo)>,
    preview: Option<&BTreeSet<usize>>,
) -> Result<RegistryBuilt, DocError> {
    let mut found = evaluated.diagnostics.clone();
    found.extend_from_slice(variant_and_data_findings);
    let default = DeckConfig::default();
    let config = match &checked.config {
        Ok(config) => config,
        Err(d) => {
            found.push((**d).clone());
            &default
        }
    };
    let profiles = &checked.profiles;
    // A preview reports what the whole's build reports, which it is followed by.
    if preview.is_none() {
        let kept = memo.as_mut().map(|(_, lints)| lints.modules());
        found.extend(lint_modules(files, profiles, kept).await);
        found.extend(variables_findings(
            files,
            CONFIG,
            config.variables.as_deref(),
        ));
    }
    let registry = Registry::shared();
    let built = match memo.as_mut() {
        Some((slides, _)) => match preview {
            Some(wanted) => {
                build_deck_preview_stepping(
                    registry,
                    &evaluated.root,
                    files,
                    profiles,
                    slides,
                    wanted,
                )
                .await
            }
            None => build_deck_stepping(registry, &evaluated.root, files, profiles, slides).await,
        },
        None => build_deck_with(registry, &evaluated.root, files, profiles),
    };
    match built {
        Ok(mut built) => {
            if preview.is_none() {
                let linted = lint::tree_lints(
                    &evaluated.root,
                    &built.deck,
                    profiles,
                    config,
                    memo.map(|(slides, lints)| (lints, &*slides)),
                );
                found.extend(linted.await);
            }
            // An error among what the builder answers beside a deck is one it built the deck
            // with.
            let fails = found.iter().any(Diagnostic::is_error) || !evaluated.diagnostics.is_empty();
            found.append(&mut built.diagnostics);
            if fails {
                Err(DocError::Model(found))
            } else {
                built.diagnostics = found;
                Ok(built)
            }
        }
        Err(errors) => {
            found.extend(errors);
            Err(DocError::Model(found))
        }
    }
}

/// A deck as the model of its build ([`Built::model`]): the deck and what laying it out found
/// of each slide, and where each slide's comments were written. Two are the same when their
/// decks, layouts and comment sites are equal; the deck's equality
/// is total for an `xsd:double`, so a deck holding a `NaN` (a SmartArt layout's rule factors)
/// equals itself. The presentation reads them through [`DeckModel::of`], once per build it
/// reads, and hands the deck and the layout on.
#[derive(Debug)]
pub struct DeckModel {
    pub deck: Arc<Deck>,
    /// What laying the deck out found of each slide, shared by the builds that keep it.
    pub layout: Arc<LayoutInfo>,
    /// Where each slide's comments were written, by the slide's position, each slide's record
    /// shared by the builds that keep the slide.
    pub comments: Arc<[CommentSites]>,
    /// The slides each comment element yields comments on, by its source: what an edit of one
    /// comment reads to learn whether the element yields others, without reading every
    /// slide's comments.
    pub comment_index: CommentIndex,
    /// How many slides hold ink and comments, kept with the slides' records: whether the deck
    /// holds either is read from it, never from every slide.
    pub tally: SlideTally,
}

impl DocumentModel for DeckModel {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn same(&self, other: &dyn DocumentModel) -> bool {
        other
            .as_any()
            .downcast_ref::<DeckModel>()
            .is_some_and(|other| {
                *self.deck == *other.deck
                    && *self.layout == *other.layout
                    && *self.comments == *other.comments
                    && self.comment_index == other.comment_index
                    && self.tally == other.tally
            })
    }
}

impl DeckModel {
    /// The deck and its layout of `built`, a build of a presentation.
    ///
    /// # Panics
    ///
    /// When `built` is not a presentation's build: the presentation's builds alone reach
    /// the code that reads a deck.
    #[must_use]
    pub fn of(built: &Built) -> &DeckModel {
        built
            .model
            .as_any()
            .downcast_ref::<DeckModel>()
            .expect("a presentation's build holds its deck as its model")
    }
}

/// A build of `deck`, laid out as `layout`, with what its build and layout found.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn deck_built(
    deck: Arc<Deck>,
    layout: LayoutInfo,
    comments: Arc<[CommentSites]>,
    comment_index: CommentIndex,
    tally: SlideTally,
    diagnostics: Vec<Arc<Diagnostic>>,
    sites: Arc<Sites>,
    plan: LayoutPlan,
    data_files: Vec<DataFile>,
    data_uses: Vec<DataUse>,
    parts: PartIndex,
    modules: Arc<ModuleIndexes>,
) -> Built {
    Built {
        model: Arc::new(DeckModel {
            deck,
            layout: Arc::new(layout),
            comments,
            comment_index,
            tally,
        }),
        parts,
        diagnostics,
        sites,
        plan,
        data_files,
        data_uses,
        modules,
    }
}

/// `built` with `deck` in place of its deck, its layout kept.
#[must_use]
pub fn with_deck(built: Built, deck: Arc<Deck>) -> Built {
    let model = DeckModel::of(&built);
    let (layout, comments) = (Arc::clone(&model.layout), Arc::clone(&model.comments));
    let comment_index = model.comment_index.clone();
    let tally = SlideTally::of(deck.slides.iter().map(AsRef::as_ref));
    Built {
        model: Arc::new(DeckModel {
            deck,
            layout,
            comments,
            comment_index,
            tally,
        }),
        ..built
    }
}

/// The shape-tree locations of the elements the layout places on the slide at `index` of
/// `built`: the leaves of its layout plan, which a `Box` or item props place, without the
/// connectors the build routes ([`routed_connectors`]).
pub fn layout_placed(built: &Built, index: usize) -> BTreeSet<Vec<usize>> {
    let mut out = BTreeSet::new();
    if let Some(part) = slide_plan(built, index) {
        layout_leaves(&part.root, &mut out);
        out.retain(|location| !part.routes.contains_key(location));
    }
    out
}

/// The shape-tree locations of the connectors of `part` (a slide, a slide layout or a master of
/// `built`) that the build routes from where one end stands to where the other does: those that
/// state no frame. No layout places them, one written in a `Box` neither, so they are moved and
/// stacked as any other element.
pub fn routed_connectors(built: &Built, part: &PartId) -> BTreeSet<Vec<usize>> {
    let order = built.parts.order();
    built
        .plan
        .part(order, part.kind, &part.key)
        .or_else(|| {
            // The plans of the parts that are no slide stand before the slides'.
            built
                .plan
                .parts
                .iter()
                .take_while(|p| order.position(p.part.kind, &p.part.key).is_none())
                .find(|p| p.of(part.kind, &part.key))
        })
        .map(|plan| plan.routes.keys().cloned().collect())
        .unwrap_or_default()
}

/// The shape-tree locations of the elements of the slide at `index` of `built` whose frames the
/// build works out, so that no value of the source states them: those the layout places
/// ([`layout_placed`]) and the connectors routed ([`routed_connectors`]).
pub fn computed_frames(built: &Built, index: usize) -> BTreeSet<Vec<usize>> {
    let mut out = layout_placed(built, index);
    if let Some(part) = slide_plan(built, index) {
        out.extend(part.routes.keys().cloned());
    }
    out
}

/// The shape-tree locations of the elements under `node`, added to `out`.
fn layout_leaves(node: &PlanNode, out: &mut BTreeSet<Vec<usize>>) {
    match &node.kind {
        NodeKind::Leaf(el) => {
            out.insert(el.location.clone());
        }
        NodeKind::Container(children) => children.iter().for_each(|c| layout_leaves(c, out)),
    }
}

/// How a container of a layout seats what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutKind {
    Grid,
    Row,
    Column,
}

/// One outermost container of a slide's layout: how it seats what it holds and the shape-tree
/// locations of the elements in it, in the order they are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutGroup {
    pub kind: LayoutKind,
    pub items: Vec<Vec<usize>>,
}

/// The outermost containers (`Box`) of the layout of the slide at `index` of `built`, in the
/// order they are written; one that holds no element is left out. An element placed by item props
/// alone stands in none of them.
pub fn layout_groups(built: &Built, index: usize) -> Vec<LayoutGroup> {
    let Some(part) = slide_plan(built, index) else {
        return Vec::new();
    };
    // The part's root is the slide itself; the containers under it are the ones written.
    let NodeKind::Container(written) = &part.root.kind else {
        return Vec::new();
    };
    written
        .iter()
        .filter(|node| matches!(node.kind, NodeKind::Container(_)))
        .filter_map(|node| {
            let mut items = BTreeSet::new();
            layout_leaves(node, &mut items);
            if items.is_empty() {
                return None;
            }
            let style = node.style.style();
            let kind = match (style.display, style.flex_direction) {
                (Display::Grid, _) => LayoutKind::Grid,
                (Display::Flex, FlexDirection::Row | FlexDirection::RowReverse) => LayoutKind::Row,
                _ => LayoutKind::Column,
            };
            Some(LayoutGroup {
                kind,
                items: items.into_iter().collect(),
            })
        })
        .collect()
}

/// The layout plan of the slide at `index` of `built`, found by the slide's unit: the build's
/// units are its slides, in deck order.
fn slide_plan(built: &Built, index: usize) -> Option<&Arc<PartPlan>> {
    let unit = built.parts.get(index)?;
    built.plan.part(built.parts.order(), SLIDE, &unit.key)
}

/// The layout plan of the slide at `index` of `built` and that plan laid out, both filed under
/// the plan's keys: what an edit of a layout reads. `None` for a slide with nothing laid out.
#[must_use]
pub fn laid_slide(built: &Built, index: usize) -> Option<(&PartPlan, &Laid<PlanKey>)> {
    let plan = slide_plan(built, index)?;
    // The parts are laid out in the order of the plan: the slides last, in deck order.
    let parts = &DeckModel::of(built).layout.parts;
    let at = parts.partition_point(|p| match p.part {
        PartRef::Slide(slide) => slide < index,
        _ => true,
    });
    let info = parts.get(at).filter(|p| p.part == PartRef::Slide(index))?;
    Some((plan, &info.laid))
}

/// The shape-tree locations of the elements whose text the build fits on the slide at
/// `index` of `built`, which a composing overlay refits as the build will
/// (`typeslides_render`'s `Composing::refit`): the elements the layout places
/// ([`layout_placed`]) and the shapes that ask the build to fit their text (`autofit`). A
/// shape that states its autofit values without asking keeps them and is drawn as written.
pub fn autofit_placed(built: &Built, index: usize) -> BTreeSet<Vec<usize>> {
    let mut out = layout_placed(built, index);
    if let Some(part) = slide_plan(built, index) {
        out.extend(part.fits.iter().cloned());
    }
    out
}

/// Builds a deck's parts from its files and lays out its `Box`es and item props, measuring
/// text in `fonts` (the app font set), or by estimate where none is given. The deck is built in
/// every variant axis's default.
pub fn build(
    files: &dyn DocumentFiles,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Built, DocError> {
    build_variant(files, entry, fonts, &VariantSelection::default())
}

/// [`build`] in a variant selection ([`evaluate_variant`]).
pub fn build_variant(
    files: &dyn DocumentFiles,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    selection: &VariantSelection,
) -> Result<Built, DocError> {
    let evaluated = evaluate_variant(files, entry, selection)?;
    build_selected(&evaluated, files, fonts)
}

/// [`build_variant`] from what [`evaluate_variant`] gave, for a caller that also reads the
/// evaluated tree.
pub fn build_selected(
    evaluated: &VariantEvaluated,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Built, DocError> {
    build_from(
        &evaluated.evaluated,
        files,
        fonts,
        &evaluated.findings,
        evaluated.data.clone(),
        &mut DocumentFaces::default(),
    )
}

/// [`build`] parsing the deck's own faces (the embedded ones and those under `fonts/`) into
/// `faces`, for a caller that draws the deck afterwards through
/// [`text_resolver_with`] and so reads each face once.
pub fn build_with_faces(
    files: &dyn DocumentFiles,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    faces: &mut DocumentFaces,
) -> Result<Built, DocError> {
    let evaluated = evaluate_variant(files, entry, &VariantSelection::default())?;
    build_from(
        &evaluated.evaluated,
        files,
        fonts,
        &evaluated.findings,
        evaluated.data.clone(),
        faces,
    )
}

/// Builds and lays out an evaluated tree with what its variant selection and its data
/// references found, the deck's own faces taken from and kept in `faces`.
fn build_from(
    evaluated: &Evaluated,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    variant_findings: &[Diagnostic],
    report: DataReport,
    faces: &mut DocumentFaces,
) -> Result<Built, DocError> {
    let built = build_parts(
        evaluated,
        files,
        &Checked::of(files),
        &[variant_findings, report.diagnostics.as_slice()].concat(),
        None,
    )?;
    let mut built = lay_out_with(built, files, fonts, faces, None)?;
    built.data_files = report.files;
    built.data_uses = report.uses;
    Ok(built)
}

/// [`build`] from what [`evaluate`] gave, for a caller that also reads the evaluated tree: the
/// tree is built in every variant axis's default.
pub fn build_evaluated(
    evaluated: &Evaluated,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Built, DocError> {
    let checked = Checked::of(files);
    let default = DeckConfig::default();
    let config = checked.config.as_ref().unwrap_or(&default);
    let selection = VariantSelection::default();
    let applied = apply(
        files,
        &PRESENTATION_VARIANTS,
        config.variants.as_ref(),
        &selection,
        &mut VariantCache::default(),
    );
    let selected = applied.finish(evaluated.clone(), &selection);
    build_from(
        &selected.evaluated,
        files,
        fonts,
        &selected.findings,
        DataInputs::of(files, &PRESENTATION_COMPONENTS).report(files),
        &mut DocumentFaces::default(),
    )
}

/// Builds and lays out `evaluated`, a tree that stands beside the deck `files` hold: a gallery's
/// samples on the deck's masters, made of nodes the deck's own evaluation gave. The build reads
/// what the tree names (assets, fonts, kits, component records and library pins) and no module
/// but those its nodes were written in, whose lint profile the build asks for. It lints
/// nothing, reads no data reference and selects no variant: the nodes hold what those gave the
/// deck, whose own build reports them. So the cost is the tree's, whatever the deck holds. The
/// deck's own faces are taken from and kept in `faces`.
pub fn build_beside(
    evaluated: &Evaluated,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    faces: &mut DocumentFaces,
) -> Result<Built, DocError> {
    let mut written = BTreeSet::new();
    written_in(&evaluated.root, &mut written);
    let profiles = module_profiles(files, written);
    let built = build_deck_with(Registry::shared(), &evaluated.root, files, &profiles)
        .map_err(DocError::Model)?;
    if built.diagnostics.iter().any(Diagnostic::is_error) {
        return Err(DocError::Model(built.diagnostics));
    }
    lay_out_with(built, files, fonts, faces, None)
}

/// The lint profile of each of the modules `paths` of the deck of `files`, as its build takes it
/// (`docs/design/agent-authoring.md`, 「린트 프로필」). No other module is read, and one the deck
/// does not have is authored.
pub fn module_profiles<'p>(
    files: &dyn DocumentFiles,
    paths: impl IntoIterator<Item = &'p str>,
) -> Profiles {
    let rules = deck_config(files).unwrap_or_default().profiles.rules();
    let modules: Vec<(&str, FileBytes<'_>)> = paths
        .into_iter()
        .filter_map(|path| Some((path, files.read(path).ok()?)))
        .collect();
    let texts = modules
        .iter()
        .filter_map(|(path, bytes)| Some((*path, std::str::from_utf8(bytes).ok()?)));
    Profiles::new(texts, &rules)
}

/// Adds the modules the nodes of `node`'s subtree were written in to `out`.
fn written_in<'n>(node: &'n Node, out: &mut BTreeSet<&'n str>) {
    if let Some(source) = &node.source {
        out.insert(source.file.as_str());
    }
    for child in &node.children {
        if let Child::Node(child) = child {
            written_in(child, out);
        }
    }
}

/// `.typeslides/deck.d.ts` for a deck: its slide layout ids, theme colors and components as
/// the components' types take them, from a build of its files.
pub fn deck_types(files: &dyn DocumentFiles, entry: &str) -> Result<String, DocError> {
    let evaluated = evaluate_variant(files, entry, &VariantSelection::default())?;
    let built = build_parts(
        &evaluated.evaluated,
        files,
        &Checked::of(files),
        &[
            evaluated.findings.as_slice(),
            evaluated.data.diagnostics.as_slice(),
        ]
        .concat(),
        None,
    )?;
    Ok(deck_types_of(files, &built.deck))
}

/// The text of `.typeslides/deck.d.ts` for `deck`, built from `files`: its slide layout ids,
/// theme colors, own components and designs of library components.
pub fn deck_types_of(files: &dyn DocumentFiles, deck: &Deck) -> String {
    let registry = Registry::shared();
    typeslides_registry::deck_types(registry, deck, &DeckComponents::of_files(registry, files))
}

/// Where `typeslides types` writes a deck's declarations, under the deck folder.
pub const DECK_TYPES: &str = ".typeslides/deck.d.ts";

/// Lays out what the registry built: every frame its plan computes is written into the
/// deck. `files` are the files the registry built it from: the fonts under their
/// `fonts/` measure the text set in their typefaces, after the deck's embedded faces and
/// before the app font set, and are not written into the deck.
pub fn lay_out(
    built: RegistryBuilt,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Built, DocError> {
    lay_out_with(built, files, fonts, &mut DocumentFaces::default(), None)
}

/// What a memoized layout reuses: the memo, the slide each slide was taken from, and the
/// slides and hashes of the build before.
type LayoutReuse<'a> = (
    &'a mut layout::LayoutMemo,
    &'a [Option<usize>],
    Option<&'a same::HashBasis>,
);

/// [`lay_out`] taking the faces under `fonts/` from `folder` where their content is
/// unchanged, and, given a layout memo with the slides the registry took, the layout of
/// each slide whose inputs are unchanged from that memo.
fn lay_out_with(
    built: RegistryBuilt,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
    reuse: Option<LayoutReuse<'_>>,
) -> Result<Built, DocError> {
    block_on(lay_out_stepping(built, files, fonts, folder, reuse, None))
}

/// [`lay_out_with`] run in steps (`typecore_registry::steps`): it yields once as it starts,
/// so its owner shows the layout under way, and a layout given a memo yields before each part
/// a plan lays out and after each slide it hashes. Given `assets`, the deck's asset store lets go of what that source reads
/// again, down to the budget, before the deck is shared.
async fn lay_out_stepping(
    built: RegistryBuilt,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
    reuse: Option<LayoutReuse<'_>>,
    assets: Option<&(Arc<dyn AssetSource>, usize)>,
) -> Result<Built, DocError> {
    yield_now().await;
    let mut deck = built.deck;
    let plans: BTreeMap<usize, &Arc<PartPlan>> = built
        .plan_parts
        .iter()
        .zip(&built.layout.parts)
        .filter_map(|(part, p)| match part {
            PartRef::Slide(s) => Some((*s, p)),
            _ => None,
        })
        .collect();
    let hash = |deck: &Deck, s: usize| same::slide_hash(deck, s, plans.get(&s).map(|p| &***p));
    let (layout, parts) = match reuse {
        Some((memo, taken, basis)) => {
            let layout = layout::lay_out_reusing(
                &mut deck,
                layout::Planned {
                    plan: &built.layout,
                    parts: &built.plan_parts,
                },
                files,
                fonts,
                folder,
                memo,
                taken,
            )
            .await
            .map_err(|e| DocError::from(DeckError::Layout(e)))?;
            // A slide laid out from the inputs a slide of the build before had, its parts
            // and files of the same content, is that slide, and so is a slide that is the
            // very slide the build before held, laid out by the very plan: its hash is that
            // slide's. Only the others are hashed.
            // A slide is fresh where it is not the slide the build before held at its index:
            // hashed anew, or taken from another index.
            memo.fresh.clear();
            let mut hashes: Vec<PartHash> = Vec::with_capacity(deck.slides.len());
            for s in 0..deck.slides.len() {
                let before = basis.and_then(|basis| {
                    memo.reused_from
                        .get(s)
                        .copied()
                        .flatten()
                        .and_then(|from| basis.hash_at(from, &deck, s).map(|hash| (from, hash)))
                        .or_else(|| basis.hash_of(&deck, s, plans.get(&s).copied()))
                });
                match before {
                    Some((from, taken)) => {
                        if from != s {
                            memo.fresh.push(s);
                        }
                        hashes.push(taken);
                    }
                    None => {
                        memo.fresh.push(s);
                        memo.hashed += 1;
                        hashes.push(hash(&deck, s));
                        yield_now().await;
                    }
                }
            }
            (
                layout,
                slide_parts(
                    &built.sites.parts.table.order,
                    &hashes,
                    basis.map(same::HashBasis::parts),
                ),
            )
        }
        None => {
            let layout = layout::lay_out(
                &mut deck,
                layout::Planned {
                    plan: &built.layout,
                    parts: &built.plan_parts,
                },
                files,
                fonts,
                folder,
            )
            .map_err(|e| DocError::from(DeckError::Layout(e)))?;
            let hashes: Vec<PartHash> = (0..deck.slides.len()).map(|s| hash(&deck, s)).collect();
            (
                layout,
                slide_parts(&built.sites.parts.table.order, &hashes, None),
            )
        }
    };
    // Released before the deck is shared, so no copy keeps what the store let go.
    if let Some((source, budget)) = assets {
        deck.assets.attach_source(Arc::clone(source));
        deck.assets.release_to(*budget);
    }
    let mut diagnostics = built.diagnostics;
    if layout.estimated {
        diagnostics.push(
            Diagnostic::new(
                Code::LayoutEstimated,
                "text was measured by estimate, with no font files: where this build places \
                 text, its lines may break differently from PowerPoint's",
            )
            .expected(["TYPECORE_FONTS", "typeslides.fonts"]),
        );
    }
    Ok(deck_built(
        Arc::new(deck),
        layout,
        built.comments.into(),
        built.comment_index,
        built.tally,
        diagnostics.into_iter().map(Arc::new).collect(),
        Arc::new(built.sites),
        built.layout,
        Vec::new(),
        Vec::new(),
        parts,
        Arc::new(ModuleIndexes::new(presentation())),
    ))
}

/// The slides `order` (the slide table's, in deck order) with their `hashes`: with the index
/// of the build before, its order is shared when the slides are the same in the same order,
/// and each run of hashes that is the same; otherwise the slides are indexed in `order`.
fn slide_parts(order: &PartOrder, hashes: &[PartHash], before: Option<&PartIndex>) -> PartIndex {
    match before {
        Some(before) if before.order().shares(order) || before.order() == order => {
            before.rehashed(hashes)
        }
        _ => PartIndex::new(order.clone(), hashes, before),
    }
}

/// A deck written as a PPTX package.
#[derive(Debug, Clone, PartialEq)]
pub struct Exported {
    pub bytes: Vec<u8>,
    /// What the deck states that the written parts do not hold, one line each with the part
    /// it concerns: an imported chart's reference outside the workbook kept with it.
    pub warnings: Vec<String>,
}

/// Builds a deck from its files and writes it as a PPTX package, with what writing found.
pub fn export(
    files: &dyn DocumentFiles,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Exported, DocError> {
    write_pptx(&build(files, entry, fonts)?)
}

/// [`export`] in a variant selection.
pub fn export_variant(
    files: &dyn DocumentFiles,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    selection: &VariantSelection,
) -> Result<Exported, DocError> {
    write_pptx(&build_variant(files, entry, fonts, selection)?)
}

/// Builds a deck from its files and writes it as a PPTX package.
pub fn export_pptx(
    files: &dyn DocumentFiles,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Vec<u8>, DocError> {
    export(files, entry, fonts).map(|e| e.bytes)
}

/// Writes a built deck as a PPTX package, with what writing found.
pub fn write_pptx(built: &Built) -> Result<Exported, DocError> {
    write_pptx_at(built, None)
}

/// [`write_pptx`] stating `at` as the time the package is saved, and as the time it was made when
/// the deck states none ([`date_package`]). A build reads no clock, so whoever writes the file
/// gives the time; without one the same deck always writes the same bytes.
pub fn write_pptx_at(built: &Built, at: Option<SavedAt>) -> Result<Exported, DocError> {
    let deck_model = DeckModel::of(built);
    write_deck_pptx(&deck_model.deck, at)
}

/// [`write_pptx_at`] with the faces the deck's text uses embedded by `mode`
/// ([`embed_fonts`]), read from the deck's own fonts (`files`) and from `fonts`: each face
/// that was not embedded is a warning.
pub fn write_pptx_embedding(
    built: &Built,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    mode: EmbedFonts,
    at: Option<SavedAt>,
) -> Result<(Exported, FontEmbedding), DocError> {
    let deck_model = DeckModel::of(built);
    let (deck, embedding) = embed_fonts(&deck_model.deck, files, fonts, mode);
    let mut exported = write_deck_pptx(&deck, at)?;
    exported
        .warnings
        .extend(embedding.not_embedded.iter().map(ToString::to_string));
    Ok((exported, embedding))
}

fn write_deck_pptx(deck: &Deck, at: Option<SavedAt>) -> Result<Exported, DocError> {
    let mut package =
        typeslides_pptx::assemble(deck).map_err(|e| DocError::from(DeckError::Assemble(e)))?;
    if let Some(at) = at {
        date_package(&mut package, at);
    }
    let warnings = package
        .findings
        .iter()
        .map(|f| format!("{}: {}", f.part, f.message))
        .collect();
    let bytes =
        typeslides_pptx::write(&package).map_err(|e| DocError::from(DeckError::Write(e)))?;
    Ok(Exported { bytes, warnings })
}

/// The folder a deck keeps its own hidden files in (its config, plan, glossary, measures, lock
/// and history), and the name TypeSlides gave it: a deck that holds only `.slideglance/` is
/// read from there, and its first writing open moves it to `.typeslides/`.
pub const DECK_FOLDER: OwnFolder = OwnFolder {
    name: ".typeslides",
    earlier: &[".slideglance"],
};

/// The hidden files a deck folder's reading keeps, by deck path: the deck config
/// ([`CONFIG`]), the plan file ([`PLAN`]) and the glossary ([`GLOSSARY`]). A host that reads
/// a folder without [`read_folder`] (a wasm build's host) keeps the same files.
pub const KEPT_HIDDEN_FILES: [&str; 3] = [CONFIG, PLAN, GLOSSARY];

/// Reads a deck folder: every file under it, by deck-relative path with `/` separators,
/// skipping `node_modules` and hidden entries but for [`KEPT_HIDDEN_FILES`]
/// ([`skipped_in_document_folder`]).
#[cfg(not(target_arch = "wasm32"))]
pub fn read_folder(root: &Path) -> io::Result<Files> {
    shared::read_folder_in(root, Some(&DECK_FOLDER), &KEPT_HIDDEN_FILES)
}

/// [`Sources::read_folder`] of a deck folder, keeping [`KEPT_HIDDEN_FILES`].
#[cfg(not(target_arch = "wasm32"))]
pub fn read_sources(root: &Path, budget: usize) -> io::Result<Sources> {
    Sources::read_folder(root, Some(&DECK_FOLDER), &KEPT_HIDDEN_FILES, budget)
}

/// The file at deck path `path` of the deck folder `root`; a path inside the deck's own folder
/// is read from the earlier folder while the folder is absent ([`DECK_FOLDER`]).
#[cfg(not(target_arch = "wasm32"))]
pub fn read_deck_path(root: &Path, path: &str) -> io::Result<Vec<u8>> {
    shared::read_deck_file(
        root,
        &DECK_FOLDER.read_path(path, DECK_FOLDER.read_from(root)),
    )
}

/// Writes `bytes` at deck path `path` of the deck folder `root`; a path inside the deck's own
/// folder first moves an earlier folder to its name, as the deck's first writing open does
/// ([`DECK_FOLDER`]).
#[cfg(not(target_arch = "wasm32"))]
pub fn write_deck_path(root: &Path, path: &str, bytes: &[u8]) -> io::Result<()> {
    if path
        .strip_prefix(DECK_FOLDER.name)
        .is_some_and(|rest| rest.starts_with('/'))
    {
        DECK_FOLDER.move_earlier(root)?;
    }
    shared::write_deck_file(root, path, bytes)
}
