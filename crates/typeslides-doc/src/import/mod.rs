//! `typeslides import`: a PPTX read back into the deck folder that writes it, in the literal form
//! (basic components only) or restructured (`docs/design/import-restructuring.md`): library
//! components, conveniences, unit strings and shared styles, each rewrite proved and the
//! whole deck judged the same at the chosen equality tier.

mod boxes;
mod clip;
mod default_master;
mod forms;
mod inherited;
mod metrics;
mod normalise;
mod places;
mod report;
mod restructure;
mod returned;
mod sketched_placeholders;
mod styles;
mod verdict;

use crate::DeckError;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_font::AppFonts;
use typecore_model::assets::AssetError;
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_registry::{KeyRules, Node};
use typeslides_model::deck::Deck;
use typeslides_model::names::{declare_language, unname_deck_defaults};
use typeslides_pptx::{Disassembled, Package, PptxError};
use typeslides_registry::{Registry, missing_custom_shows};

pub use clip::{ImportedClip, WEB_SLIDES, import_clip, import_clip_into};
pub use default_master::{
    default_master, default_page_master, default_page_placeholder, default_placeholder,
    inserted_layout_name, inserted_theme_name,
};
pub(crate) use forms::form_of as element_form;
pub(crate) use inherited::omit_in as omit_inherited_in;
pub use metrics::ImportMetrics;
pub use places::{ImportPlace, ImportPlaces};
pub use report::{ImportReport, RewriteCount};

use crate::{package_diagnostics_deferred, package_diagnostics_with};
use typecore_doc::DocError;
use typecore_doc::Tier;
use typecore_doc::{Files, Sources};
use typecore_registry::Diagnostic;
use typeslides_registry::PRESENTATION_COMPONENTS;
use verdict::Shared;

/// The form `typeslides import` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportForm {
    /// Basic components only, every value as the package states it (`--literal`).
    Literal,
    /// Restructured with the rewrites that keep the written package byte-identical
    /// (`--strict`, tier A).
    Package,
    /// Restructured with the rewrites that keep the package the same once shape numbers are
    /// renumbered (tier B, the default).
    Identity,
    /// Tier B's rewrites, and R10: the paragraph and run values a slide's text states equal
    /// to what it inherits taken out, every element's applied values kept (`--applied`, tier
    /// C).
    Applied,
}

impl ImportForm {
    /// The equality tier the form's rewrites keep, or `None` for the literal form.
    pub fn tier(self) -> Option<Tier> {
        match self {
            ImportForm::Literal => None,
            ImportForm::Package => Some(Tier::Package),
            ImportForm::Identity => Some(Tier::Identity),
            ImportForm::Applied => Some(Tier::Applied),
        }
    }
}

/// The normalisations an import runs when asked (`docs/design/import-restructuring.md`,
/// 「어느 등급에도 속하지 않는 정규화」): each changes the deck on purpose, is off by default
/// and is counted rather than proved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Normalisations {
    /// `--drop-proofing`: `dirty`, `smtClean`, `err` and `lang` taken out of run properties.
    pub proofing: bool,
    /// `--theme-colours` (R11b): a hex color equal to a slot of the part's theme as that slot.
    pub theme_colours: bool,
    /// `--merge-cards`: a text box drawn exactly over the shape before it merged into it.
    pub merge_cards: bool,
    /// `--drop-names <pattern>`: the shape names these whole-name globs match taken out.
    pub names: Vec<String>,
}

/// How `typeslides import` reads a PPTX.
#[derive(Clone)]
pub struct ImportOptions {
    pub form: ImportForm,
    /// How shapes are keyed (R4).
    pub keys: KeyRules,
    pub normalise: Normalisations,
    /// The share of the basic form's printed size a library call's residue stays under.
    pub residue_ratio: f64,
    /// How many times a prop value repeats in the deck before it becomes a shared constant
    /// (R12).
    pub repeat: usize,
    /// How many times an element form repeats in the deck before it becomes a component of
    /// the deck's own (R12).
    pub form_repeat: usize,
    /// `--template`: the theme, masters and slide layouts only, no slides.
    pub template: bool,
    /// The app font set the deck-wide verdict builds with; `None` measures by estimate.
    pub fonts: Option<Arc<AppFonts>>,
    /// What reading the package may inflate.
    pub limits: ReadLimits,
    /// What opens a package encrypted with a password; without a password such a package is
    /// refused as encrypted.
    pub unlocking: Unlocking,
    /// The language (a BCP 47 tag) the deck declares for its text when the package declares
    /// none, as a presentation made from it declares the language it is made in; `None` keeps
    /// the package's declaration as read.
    pub language: Option<String>,
}

/// The residue threshold's default (「잔여 처리」).
pub const RESIDUE_RATIO: f64 = 0.5;

/// R12's repeat threshold's default for prop values: a value used twice is written once,
/// which writes fewer module bytes over the corpus than waiting for a third use.
pub const REPEAT: usize = 2;

/// R12's repeat threshold's default for element forms.
pub const FORM_REPEAT: usize = 3;

impl Default for ImportOptions {
    fn default() -> Self {
        ImportOptions {
            form: ImportForm::Identity,
            keys: KeyRules::default(),
            normalise: Normalisations::default(),
            residue_ratio: RESIDUE_RATIO,
            repeat: REPEAT,
            form_repeat: FORM_REPEAT,
            template: false,
            fonts: None,
            limits: ReadLimits::default(),
            unlocking: Unlocking::default(),
            language: None,
        }
    }
}

/// A PPTX read back into a deck folder: its files as a [`Files`] map, or, for a package read
/// with its binary parts left where it lives ([`import_pptx_deferred`]), as [`Sources`].
#[derive(Debug, Clone, PartialEq)]
pub struct Imported<F = Files> {
    /// The TSX sources (`deck.tsx`, `masters/`, `slides/`) and every file the deck's parts
    /// refer to, by deck path.
    pub files: F,
    /// What reading the package found and kept as read (invalid XML, required values the
    /// package lacks) or put right (a section list that leaves out a slide), one line each with
    /// the part it was found in.
    pub findings: Vec<String>,
    /// What in the package the deck has no place for.
    pub dropped: Vec<String>,
    /// What the deck leaves out on purpose: a digital signature, which writing the deck
    /// would invalidate.
    pub warnings: Vec<String>,
    /// What the deck holds that no component could carry.
    pub problems: Vec<String>,
    /// What the package holds that an authored deck could not state, with the codes the
    /// registry gives it ([`package_diagnostics_with`]).
    pub diagnostics: Vec<Diagnostic>,
    /// What the restructurer did, rewrite by rewrite; empty for the literal form.
    pub report: ImportReport,
    /// Each slide's identifier in the package's slide list, by the slide's key
    /// ([`typeslides_pptx::Disassembled::slide_ids`]): what a locator names a package's
    /// slide by.
    pub slide_ids: BTreeMap<String, u32>,
}

/// Reads a PPTX into the deck folder that writes it: the deck it is written from, as the
/// TSX of the components that build that deck, beside the files its parts refer to. Every
/// shape has a key, and the references that name a shape by its number name it by its key.
pub fn import_pptx(bytes: &[u8]) -> Result<Imported, DocError> {
    import_pptx_with(bytes, &KeyRules::default())
}

/// As [`import_pptx`], with the shape keys given as `rules` decide.
pub fn import_pptx_with(bytes: &[u8], rules: &KeyRules) -> Result<Imported, DocError> {
    import_pptx_with_options(
        bytes,
        &ImportOptions {
            form: ImportForm::Literal,
            keys: rules.clone(),
            ..ImportOptions::default()
        },
    )
}

/// Reads a PPTX into a deck folder in the form `options` asks for. The restructured forms
/// are judged against the literal form, the normalisations asked for applied, at the form's
/// tier; what the judgment refuses goes back to the literal form element by element.
pub fn import_pptx_with_options(
    bytes: &[u8],
    options: &ImportOptions,
) -> Result<Imported, DocError> {
    let (mut imported, _) = import_tree(bytes, options)?;
    pin_newest(&mut imported.files);
    Ok(imported)
}

/// As [`import_pptx_with_options`], for the package at `origin` read with its binary parts
/// left there ([`typeslides_pptx::read_deferred`]): the deck's pictures, media and other
/// binary files are named in the sources' store unread and inflated from the package when
/// they are first loaded, each within `options.limits.loaded_part_bytes` and all held within
/// `options.limits.loaded_bytes`. A restructured form reads every file once to judge its
/// rewrites.
pub fn import_pptx_deferred(
    origin: PackageOrigin,
    options: &ImportOptions,
) -> Result<Imported<Sources>, DocError> {
    let deferred =
        typeslides_pptx::read_deferred_unlocked(origin, &options.limits, &options.unlocking)
            .map_err(|e| DocError::from(DeckError::Read(e)))?;
    let back = typeslides_pptx::disassemble_deferred(&deferred)
        .map_err(|e| DocError::from(DeckError::Disassemble(e)))?;
    let diagnostics = package_diagnostics_deferred(&deferred, &options.limits);
    // A viewer reads no import report: the metrics stay unmeasured.
    let (mut imported, _) = import_read(&deferred.package, back, diagnostics, options, false)?;
    imported
        .files
        .insert(typeslides_registry::pins::CONFIG, pin_text().into_bytes())
        .map_err(read_again)?;
    let held = usize::try_from(options.limits.loaded_bytes).unwrap_or(usize::MAX);
    imported.files.files().set_load_limit(Some(held));
    Ok(imported)
}

/// Reads a PPTX that came back from PowerPoint after `now` was exported, as
/// [`import_pptx_with_options`] does (`docs/design/deck-inputs.md`, 「돌아온 PPTX의 대응」): a
/// slide whose `p14:creationId` is the one `now`'s slide of a key was written with takes that
/// key, a master and a slide layout take the key the one at their place in `now` has, and an
/// element whose `a16:creationId` is the one of an element of `now` with a key takes that
/// key; the others take their keys by the import's rules.
pub fn import_against(
    bytes: &[u8],
    now: &Built,
    options: &ImportOptions,
) -> Result<Imported, DocError> {
    let package = typeslides_pptx::read_unlocked(bytes, &options.limits, &options.unlocking)
        .map_err(|e| DocError::from(DeckError::Read(e)))?;
    let mut back = typeslides_pptx::disassemble(&package)
        .map_err(|e| DocError::from(DeckError::Disassemble(e)))?;
    returned::rename_slides(&mut back.deck, now);
    returned::rename_layouts(&mut back.deck, now);
    let mut options = options.clone();
    options.keys.creation_keys = crate::same::creation_keys(now);
    let diagnostics = package_diagnostics_with(&package, &options.limits);
    let (imported, _) = import_read(&package, back, diagnostics, &options, true)?;
    let files = imported.files.to_files().map_err(read_again)?;
    Ok(imported.with_files(files))
}

/// The deck config an imported deck starts with: it pins the newest versions of the library,
/// which the imported components are raised against.
fn pin_text() -> String {
    format!(
        "{{\n  \"library\": {}\n}}\n",
        Registry::shared()
            .newest_pins()
            .to_json()
            .replace('\n', "\n  ")
    )
}

/// `files` with the deck config of [`pin_text`].
pub(crate) fn pin_newest(files: &mut Files) {
    files.insert(
        typeslides_registry::pins::CONFIG.to_string(),
        pin_text().into_bytes(),
    );
}

/// [`import_pptx_with_options`], with the deck tree the sources are printed from.
fn import_tree(bytes: &[u8], options: &ImportOptions) -> Result<(Imported, Node), DocError> {
    let package = typeslides_pptx::read_unlocked(bytes, &options.limits, &options.unlocking)
        .map_err(|e| DocError::from(DeckError::Read(e)))?;
    let back = typeslides_pptx::disassemble(&package)
        .map_err(|e| DocError::from(DeckError::Disassemble(e)))?;
    let diagnostics = package_diagnostics_with(&package, &options.limits);
    let (imported, root) = import_read(&package, back, diagnostics, options, true)?;
    let files = imported.files.to_files().map_err(read_again)?;
    Ok((imported.with_files(files), root))
}

impl<F> Imported<F> {
    /// What was imported, its files held as `files`.
    fn with_files<G>(self, files: G) -> Imported<G> {
        Imported {
            files,
            findings: self.findings,
            dropped: self.dropped,
            warnings: self.warnings,
            problems: self.problems,
            diagnostics: self.diagnostics,
            report: self.report,
            slide_ids: self.slide_ids,
        }
    }
}

/// A file of the package that could not be inflated again from it.
fn read_again(e: AssetError) -> DocError {
    DocError::from(DeckError::Read(PptxError::Zip(e.to_string())))
}

/// The deck folder of the package `package` read and disassembled into `back`, with the
/// diagnostics its parts carry, in the form `options` asks for; its files in the store of
/// `back`'s deck, the files the deck names shared with it, not copied.
///
/// `measure` computes the report's metrics ([`ImportMetrics`]), which walk every slide's tree
/// and printed module; without it they stay at their default.
fn import_read(
    package: &Package,
    mut back: Disassembled,
    diagnostics: Vec<Diagnostic>,
    options: &ImportOptions,
    measure: bool,
) -> Result<(Imported<Sources>, Node), DocError> {
    verdict::start_counting();
    if let Some(tag) = &options.language {
        declare_language(&mut back.deck, tag);
    }
    // A name nobody gave (the writer gives it back) is no name of the source.
    unname_deck_defaults(&mut back.deck);
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let nodes = registry.deck_nodes_with(&back.deck, &options.keys);
    let mut sources = Sources::from_assets(back.deck.assets.clone(), nodes.files);
    let mut root = nodes.root;
    if options.template {
        root = template(&root);
    }
    // A restructured form's rewrites are judged by building the deck from every file.
    let files = match options.form.tier() {
        None => Files::new(),
        Some(_) => sources.to_files().map_err(read_again)?,
    };
    let (root, shared, report) = match options.form.tier() {
        None => (root, Shared::default(), ImportReport::default()),
        Some(tier) => {
            let mut report = ImportReport::default();
            let baseline = normalise::normalise(
                &registry,
                &root,
                &back.deck,
                &options.normalise,
                &mut report,
            );
            // A sketched placeholder whose path its inherited geometry makes awaits that path,
            // which R2 folds; the literal deck below states every path.
            let awaiting =
                sketched_placeholders::await_inherited_paths(&registry, &baseline, &back.deck);
            let restructured =
                restructure::Restructurer::new(&registry, &awaiting, &files, &tier, options)
                    .run(&awaiting, &mut report);
            // The literal deck is built once for every proof that compares with it.
            let literal = verdict::build_tree(&baseline, &Shared::default(), &files, options);
            // R10 reads the literal deck's model, which tells what each value is inherited
            // from; the verdict below proves it at tier C with the other rewrites.
            let restructured = match (tier == Tier::Applied, &literal) {
                (true, Ok(base)) => inherited::omit(&registry, restructured, base, &mut report),
                _ => restructured,
            };
            // R12 runs on the restructured tree: the repeated element forms become the deck's
            // own components, then the repeated prop values its constants.
            let (restructured, components) =
                forms::share(&restructured, options.form_repeat, &mut report);
            let (restructured, mut styles) =
                styles::share(&restructured, options.repeat, &mut report);
            let restructured =
                styles::share_inner(&restructured, options.repeat, &mut styles, &mut report);
            let shared = Shared { styles, components };
            let settled = verdict::settle(
                &baseline,
                restructured,
                &shared,
                literal.as_ref(),
                &verdict::Judge {
                    files: &files,
                    tier: &tier,
                    options,
                },
                &mut report,
            );
            let verdict::Settled { root, built } = settled;
            // What the `Box`es are proved against: the build of the tree the verdict kept.
            let verified = built.as_ref().or(literal.as_ref().ok());
            let shared = Shared {
                styles: styles::used(&root, &shared.styles),
                components: forms::used(&root, &shared.components),
            };
            // R13 runs on the settled tree; P2 builds it with the fonts and by estimate.
            let root = if options.template {
                root
            } else {
                match verified {
                    Some(base) => {
                        boxes::place(root, &shared, base, &files, &tier, options, &mut report)
                    }
                    None => root,
                }
            };
            (root, shared, report)
        }
    };
    let printed = match options.form {
        ImportForm::Literal => typeslides_author::print_deck(&root),
        _ => print_marked(&registry, &root, &shared, &files, options),
    };
    let mut unmarked = Vec::new();
    for (path, source) in printed {
        if !typecore_registry::profile::is_marked(&source) {
            unmarked.push(path.clone());
        }
        sources.replace(&path, source.into_bytes());
    }
    let mut report = report;
    report.builds = verdict::builds_counted();
    report.unmarked = unmarked;
    if measure {
        (report.metrics, report.places) = ImportMetrics::placed(&root, &sources, &shared.styles);
    }
    let mut findings: Vec<String> = package
        .findings
        .iter()
        .map(|f| format!("{}: {}", f.part, f.message))
        .collect();
    findings.extend(back.findings);
    findings.extend(dangling_references(&back.deck));
    findings.extend(missing_custom_shows(&back.deck));
    let imported = Imported {
        files: sources,
        findings,
        dropped: back.dropped,
        warnings: back.warnings,
        problems: nodes.problems,
        diagnostics,
        report,
        slide_ids: back.slide_ids,
    };
    Ok((imported, root))
}

/// The restructured tree's sources, the import marker left out of every module without
/// residue (`docs/design/import-restructuring.md`, 「가져온 모듈의 표시」). A module the authored
/// profile still refuses (a lint rule the residue check does not see) keeps its marker: the
/// deck is built once with the marks, and every module an error lies in is marked again. The strict
/// form keeps every marker: the build gives the elements of an unmarked module identifiers, which
/// the package read does not hold.
fn print_marked(
    registry: &Registry,
    root: &Node,
    shared: &Shared,
    files: &Files,
    options: &ImportOptions,
) -> BTreeMap<String, String> {
    let all_marked = || {
        typeslides_author::print_deck_composed(
            root,
            &|_| true,
            &shared.styles,
            true,
            &shared.components,
        )
    };
    if options.form == ImportForm::Package {
        return all_marked();
    }
    let mut forced: BTreeSet<String> = BTreeSet::new();
    loop {
        let marked = |module: &Node| {
            registry.keeps_residue(module)
                || typeslides_author::module_file(module).is_none_or(|f| forced.contains(&f))
        };
        let shared_marked = forced.contains(typeslides_author::STYLES)
            || forced.contains(typeslides_author::AUTHORED);
        let printed = typeslides_author::print_deck_composed(
            root,
            &marked,
            &shared.styles,
            shared_marked,
            &shared.components,
        );
        let unmarked: BTreeSet<String> = printed
            .iter()
            .filter(|(_, s)| !typecore_registry::profile::is_marked(s))
            .map(|(p, _)| p.clone())
            .collect();
        if unmarked.is_empty() {
            return printed;
        }
        let mut all = files.clone();
        for (path, source) in &printed {
            all.insert(path.clone(), source.clone().into_bytes());
        }
        let refused: BTreeSet<String> = match verdict::build_files(&all, options) {
            Ok(_) => return printed,
            Err(DocError::Model(found)) => found
                .iter()
                .filter(|d| d.is_error())
                .filter_map(|d| Some(d.source.as_ref()?.file.clone()))
                .filter(|f| unmarked.contains(f))
                .collect(),
            Err(_) => BTreeSet::new(),
        };
        if refused.is_empty() || refused.is_subset(&forced) {
            // An error no unmarked module holds: every module keeps its marker.
            return all_marked();
        }
        forced.extend(refused);
    }
}

/// A deck tree as its template deck (`docs/design/import-restructuring.md`, 「템플릿
/// 가져오기」): the presentation, its theme, masters and slide layouts, without the slides
/// and what only the slides hold (sections, custom shows, the notes master's pages).
fn template(root: &Node) -> Node {
    let mut out = root.clone();
    out.children.retain(|c| match c {
        typecore_registry::Child::Node(n) => !TEMPLATE_DROPS.contains(&n.component.as_str()),
        typecore_registry::Child::Text(_) => false,
    });
    for prop in TEMPLATE_DROPPED_PROPS {
        out.props.remove(*prop);
    }
    out
}

/// The children of a `Presentation` a template deck leaves out.
const TEMPLATE_DROPS: &[&str] = &["Slide", "Section", "CustomShow"];

/// The props of a `Presentation` that name slides, which a template deck leaves out: the
/// custom shows as an import reads them.
const TEMPLATE_DROPPED_PROPS: &[&str] = &["custShowLst"];

/// The shape references of a deck's masters, slide layouts and slides that name no shape
/// of their part, one line each, kept as read.
fn dangling_references(deck: &Deck) -> Vec<String> {
    let mut parts: Vec<(String, String)> = Vec::new();
    for m in &deck.masters {
        parts.push((
            format!("master {}", m.key),
            typecore_ooxml::write_fragment(&m.master, "p:sldMaster"),
        ));
        for l in &m.layouts {
            parts.push((
                format!("layout {}", l.key),
                typecore_ooxml::write_fragment(&l.layout, "p:sldLayout"),
            ));
        }
    }
    for s in &deck.slides {
        parts.push((
            format!("slide {}", s.key),
            typecore_ooxml::write_fragment(&s.slide, "p:sld"),
        ));
    }
    parts
        .iter()
        .flat_map(|(part, xml)| {
            typeslides_model::references::dangling(xml)
                .into_iter()
                .map(move |d| {
                    format!(
                        "{part}: {}@{} {} names no shape of the part",
                        d.element, d.attribute, d.id
                    )
                })
        })
        .collect()
}
