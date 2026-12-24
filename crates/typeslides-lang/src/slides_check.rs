//! `validate` and `typeslides check`: every diagnostic one build of a deck gives, in one list, and
//! every diagnostic a PPTX package holds as read. The deck's part of the shared check
//! ([`SlidesChecks`]): the measured texts, the review, the glossary review, the plan and the
//! placeholders' measures, and the layout report and the deck context it answers beside the
//! report.

use std::any::Any;
use std::collections::BTreeSet;
use std::mem;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_doc::LocalBoxFuture;
use typecore_doc::PartMemo;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typecore_model::assets::DocumentFiles;
use typeslides_doc::{
    DeckModel, Inventory, InventoryCache, LowContrast, MeasureCache, PlanMemo, ReviewMemo,
    StyleInUse, TermReview, VariantSelection, build_selected, check_plan, evaluate_variant,
    package_diagnostics, placeholder_measures_with, review_of,
};
use typeslides_registry::Registry;
// The shared check's types are named as the deck's own wrappers of them are.
use typecore_lang::{
    Analyser as CoreAnalyser, Analysis as CoreAnalysis, Checked as CoreChecked,
    Checker as CoreChecker,
};
use typecore_lang::{
    Answers, CheckOf, CheckReport, CheckSource, Outcome, ProductAnswer, ProductCheck,
    ProductChecks, QueryError, Reuse, Run, Wants, finish,
};
use typecore_registry::glossary::GlossaryFile;
use typecore_registry::steps::Pace;
use typecore_registry::{Diagnostic, ElementPath, Measured, Node};

use crate::ast::SLIDES_LANG;
use crate::deck_designs::{deck_designs, designs_diagnostics};
use crate::describe::describe_deck_counted;
use crate::{DeckContext, LayoutReport, describe_deck_with, layout_report_of};

/// What the checks of a deck keep between runs: the measures of the masters' and layouts'
/// placeholders ([`MeasureCache`]), which no edit to a slide changes, each slide's measured
/// texts ([`InventoryCache`]) and its review ([`ReviewMemo`]), which an edit changes for the
/// slides it changes, each slide's glossary reading and title.
#[derive(Default)]
pub struct SlidesChecks {
    measures: MeasureCache,
    inventory: InventoryCache,
    /// Each slide's review findings and what the deck-wide review codes read of it.
    review: ReviewMemo,
    /// The texts and spellings of each slide, read against the glossary.
    terms: TermReview,
    /// Each slide's texts as read for fitting them to their boxes
    /// ([`Inventory::read_slides_cached`]), which leave out what the review reads.
    fitting: InventoryCache,
    /// The plan file's reading and each slide's title.
    plan: PlanMemo,
}

impl ProductChecks for SlidesChecks {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn clear(&mut self) {
        self.measures.clear();
        self.inventory.clear();
        self.fitting.clear();
        self.review.clear();
    }

    fn measured(&self) -> u64 {
        self.inventory.measured()
    }
}

impl CheckSource for SlidesChecks {
    fn begin<'a>(
        &'a mut self,
        of: CheckOf<'a>,
        folder: &'a mut DocumentFaces,
    ) -> LocalBoxFuture<'a, Box<dyn ProductCheck + 'a>> {
        Box::pin(async move {
            let SlidesChecks {
                measures,
                inventory: texts,
                review,
                terms,
                plan,
                ..
            } = self;
            // The layout report and the deck context read every slide, in one step; the
            // review alone reads the slides an edit wrote again, at the check's pace.
            let (inventory, found) = if of.wants.layout || of.wants.context {
                let inventory = Inventory::read_cached(of.built, of.files, of.fonts, folder, texts);
                let found = review.review_of(&inventory, of.files, of.fonts);
                (Some(inventory), found)
            } else {
                let found = review
                    .review_stepping(of.built, of.files, of.fonts, folder, texts, of.pace)
                    .await;
                (None, found)
            };
            let check: Box<dyn ProductCheck + 'a> = Box::new(SlidesCheck {
                of,
                folder,
                inventory,
                review: found,
                terms,
                plan: Some(plan),
                measures: Some(measures),
            });
            check
        })
    }
}

/// The state of one check of a deck that keeps nothing for the next: the texts a caller keeps,
/// where it keeps them.
#[derive(Default)]
struct SlidesOnce<'t> {
    texts: Option<&'t mut InventoryCache>,
    terms: TermReview,
}

impl<'t> SlidesOnce<'t> {
    fn new(texts: Option<&'t mut InventoryCache>) -> Self {
        SlidesOnce {
            texts,
            terms: TermReview::default(),
        }
    }
}

impl CheckSource for SlidesOnce<'_> {
    fn begin<'a>(
        &'a mut self,
        of: CheckOf<'a>,
        folder: &'a mut DocumentFaces,
    ) -> LocalBoxFuture<'a, Box<dyn ProductCheck + 'a>> {
        // A check that keeps nothing reads every slide in one step.
        Box::pin(async move {
            let inventory = match self.texts.as_deref_mut() {
                Some(texts) => Inventory::read_cached(of.built, of.files, of.fonts, folder, texts),
                None => Inventory::read_with(of.built, of.files, of.fonts, folder),
            };
            let found = review_of(&inventory).into_iter().map(Arc::new).collect();
            let check: Box<dyn ProductCheck + 'a> = Box::new(SlidesCheck {
                of,
                folder,
                inventory: Some(inventory),
                review: found,
                terms: &mut self.terms,
                plan: None,
                measures: None,
            });
            check
        })
    }
}

/// One check of a built deck.
struct SlidesCheck<'a> {
    of: CheckOf<'a>,
    folder: &'a mut DocumentFaces,
    /// Every slide read, where the answers asked for one.
    inventory: Option<Inventory<'a>>,
    review: Vec<Arc<Diagnostic>>,
    terms: &'a mut TermReview,
    /// The plan kept between checks, where the check keeps it.
    plan: Option<&'a mut PlanMemo>,
    /// The placeholders' measures kept between checks, where the check keeps them.
    measures: Option<&'a mut MeasureCache>,
}

impl ProductCheck for SlidesCheck<'_> {
    fn measured(&self) -> Measured {
        if self.of.fonts.is_some() && !DeckModel::of(self.of.built).layout.estimated {
            Measured::Faces
        } else {
            Measured::Estimate
        }
    }

    fn review(&mut self) -> Vec<Arc<Diagnostic>> {
        mem::take(&mut self.review)
    }

    fn terms<'b>(
        &'b mut self,
        glossary: Option<&'b GlossaryFile>,
    ) -> LocalBoxFuture<'b, Vec<Arc<Diagnostic>>> {
        Box::pin(self.terms.review_stepping(self.of.built, glossary))
    }

    fn terms_pending(&self) -> bool {
        self.terms.pending()
    }

    fn plan(&mut self) -> Vec<Arc<Diagnostic>> {
        match &mut self.plan {
            Some(plan) => plan.check_shared(self.of.files, self.of.built),
            None => check_plan(self.of.files, self.of.built)
                .diagnostics
                .into_iter()
                .map(Arc::new)
                .collect(),
        }
    }

    fn answers(self: Box<Self>) -> Answers {
        let SlidesCheck {
            of,
            folder,
            inventory,
            measures,
            ..
        } = *self;
        let CheckOf {
            files,
            tree,
            built,
            fonts,
            wants,
            ..
        } = of;
        let layout = inventory
            .as_ref()
            .filter(|_| wants.layout)
            .map(|inventory| answer(layout_report_of(built, tree, inventory)));
        let context = inventory
            .as_ref()
            .filter(|_| wants.context)
            .map(|inventory| {
                // The measure cache keeps what each slide writes, so only the slides the
                // build did not share with the last are written to count scheme colours.
                let context = match measures {
                    Some(cache) => {
                        let measures = cache.measures(built, files, fonts, folder);
                        describe_deck_counted(
                            built,
                            tree,
                            files,
                            inventory,
                            &measures,
                            cache.scheme_uses(),
                        )
                    }
                    None => {
                        let measures = placeholder_measures_with(built, files, fonts, folder);
                        describe_deck_with(built, tree, files, inventory, &measures)
                    }
                };
                answer(context)
            });
        Answers { layout, context }
    }
}

fn answer<T: ProductAnswer>(value: T) -> Box<dyn ProductAnswer> {
    Box::new(value)
}

/// The deck's answer `answer` as its own type.
pub(crate) fn typed<T: 'static>(answer: Option<Box<dyn ProductAnswer>>) -> Option<T> {
    answer.map(|a| {
        *a.into_any()
            .downcast::<T>()
            .expect("the deck's checks answer the deck's types")
    })
}

/// One run over a deck's files with the answers [`Wants`] asked for, all computed from one
/// reading of the built deck's slides ([`Inventory`]): the review, the layout report and the
/// deck context each measure every text of the deck, so reading it once is what keeps an
/// analysis at the cost of one of them.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub run: Run,
    /// The layout report, when asked for and the deck built.
    pub layout: Option<LayoutReport>,
    /// The deck context, when asked for and the deck built.
    pub context: Option<DeckContext>,
}

impl From<CoreAnalysis> for Analysis {
    fn from(analysis: CoreAnalysis) -> Self {
        Analysis {
            run: analysis.run,
            layout: typed(analysis.layout),
            context: typed(analysis.context),
        }
    }
}

/// What a check of one build found ([`Checker::check`]): the report, and the layout report and
/// the deck context when they were asked for and the deck built.
#[derive(Debug, Clone)]
pub struct Checked {
    pub report: CheckReport,
    pub layout: Option<LayoutReport>,
    pub context: Option<DeckContext>,
}

impl From<CoreChecked> for Checked {
    fn from(checked: CoreChecked) -> Self {
        Checked {
            report: checked.report,
            layout: typed(checked.layout),
            context: typed(checked.context),
        }
    }
}

/// Evaluates and builds the deck whose entry module is `entry`, measuring text in `fonts`
/// (the app font set), or by estimate where none is given.
pub fn run(files: &Files, entry: &str, fonts: Option<&Arc<AppFonts>>) -> Run {
    analyse(files, entry, fonts, Wants::default()).run
}

/// [`run`] in a document variant selection (`typeslides check --variant`).
pub fn run_variant(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    selection: &VariantSelection,
) -> Run {
    analyse_variant(files, entry, fonts, Wants::default(), selection).run
}

/// [`run_variant`] taking each text measured before from `texts`, and keeping the texts it
/// measures in it: a run in a new process hands it the measurements an earlier run kept
/// ([`InventoryCache::read_stored`]).
pub fn run_variant_with(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    selection: &VariantSelection,
    texts: &mut InventoryCache,
) -> Run {
    analyse_variant_in(
        files,
        entry,
        fonts,
        Wants::default(),
        selection,
        Some(texts),
    )
    .run
}

/// [`run`] with the answers `wants` asks for.
pub fn analyse(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
) -> Analysis {
    analyse_variant(files, entry, fonts, wants, &VariantSelection::default())
}

/// [`analyse_variant`] taking each text measured before from `texts`, and keeping the texts
/// it measures in it ([`run_variant_with`]).
pub fn analyse_with(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
    selection: &VariantSelection,
    texts: &mut InventoryCache,
) -> Analysis {
    analyse_variant_in(files, entry, fonts, wants, selection, Some(texts))
}

/// [`analyse`] in a document variant selection: the tree is the one the selection evaluates
/// to, positions in the sources as written.
pub fn analyse_variant(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
    selection: &VariantSelection,
) -> Analysis {
    analyse_variant_in(files, entry, fonts, wants, selection, None)
}

/// [`analyse_variant`] taking the texts measured before from `texts` where given.
fn analyse_variant_in(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
    selection: &VariantSelection,
    texts: Option<&mut InventoryCache>,
) -> Analysis {
    let outcome = evaluate_variant(files, entry, selection).map(|evaluated| {
        let built = build_selected(&evaluated, files, fonts);
        (evaluated.evaluated.root, built)
    });
    let mut once = SlidesOnce::new(texts);
    finish(
        &SLIDES_LANG,
        files,
        outcome,
        fonts,
        wants,
        Reuse::Once(&mut once),
        None,
    )
    .into()
}

/// The report of a deck that did not build for `outcome`'s error.
fn not_built(
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    outcome: Result<(Node, Result<Built, DocError>), DocError>,
) -> QueryError {
    QueryError::NotBuilt {
        check: Box::new(
            finish(
                &SLIDES_LANG,
                files,
                outcome,
                fonts,
                Wants::default(),
                Reuse::Once(&mut SlidesOnce::new(None)),
                None,
            )
            .run
            .report,
        ),
    }
}

/// The layout report of the slides of the deck keyed `keys` ([`LayoutReport::of_slides`]):
/// the deck is evaluated and built whole, so its slide numbers, links, sections and numbering
/// are the ones a whole build gives, and only the named slides' texts are measured where the
/// deck config keeps no review finding ([`Inventory::read_slides`]). The review is not run.
pub fn layout_of_slides(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    keys: &[String],
) -> Result<LayoutReport, QueryError> {
    layout_of_slides_in(files, entry, fonts, keys, None)
}

/// [`layout_of_slides`] taking each text measured before from `texts`, and keeping the texts
/// it measures in it beside the ones of the slides it does not read.
pub fn layout_of_slides_with(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    keys: &[String],
    texts: &mut InventoryCache,
) -> Result<LayoutReport, QueryError> {
    layout_of_slides_in(files, entry, fonts, keys, Some(texts))
}

fn layout_of_slides_in(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    keys: &[String],
    texts: Option<&mut InventoryCache>,
) -> Result<LayoutReport, QueryError> {
    let evaluated = evaluate_variant(files, entry, &VariantSelection::default())
        .map_err(|e| not_built(files, fonts, Err(e)))?;
    let tree = &evaluated.evaluated.root;
    let built = match build_selected(&evaluated, files, fonts) {
        Ok(built) => built,
        Err(e) => return Err(not_built(files, fonts, Ok((tree.clone(), Err(e))))),
    };
    let only = slide_indices(&built, keys);
    let mut folder = DocumentFaces::default();
    let inventory = match texts {
        Some(texts) => Inventory::read_slides_kept(&built, files, fonts, &mut folder, texts, &only),
        None => Inventory::read_slides(&built, files, fonts, &mut folder, &only),
    };
    layout_report_of(&built, tree, &inventory).of_slides(keys)
}

/// The layout report of the slides keyed `keys` ([`LayoutReport::of_slides`]) of `built`, the
/// deck built from `files` and evaluated to `tree`: only those slides' texts are measured
/// where the deck config keeps no review finding.
///
/// # Errors
///
/// A key no slide has.
pub fn layout_of_built_slides(
    built: &Built,
    tree: &Node,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    keys: &[String],
) -> Result<LayoutReport, QueryError> {
    let only = slide_indices(built, keys);
    let mut folder = DocumentFaces::default();
    let inventory = Inventory::read_slides(built, files, fonts, &mut folder, &only);
    layout_report_of(built, tree, &inventory).of_slides(keys)
}

/// The indices of the slides of `built` keyed one of `keys`.
fn slide_indices(built: &Built, keys: &[String]) -> BTreeSet<usize> {
    DeckModel::of(built)
        .deck
        .slides
        .iter()
        .enumerate()
        .filter(|(_, s)| keys.contains(&s.key))
        .map(|(index, _)| index)
        .collect()
}

/// What the analyses of one deck keep between runs: the memoized build, the measures of the
/// masters' and layouts' placeholders ([`MeasureCache`]), which no edit to a slide changes,
/// each slide's measured texts ([`InventoryCache`]) and its review ([`ReviewMemo`]), which an
/// edit changes for the slides it changes.
pub struct Analyser(CoreAnalyser);

impl Default for Analyser {
    fn default() -> Self {
        Analyser(CoreAnalyser::new(&SLIDES_LANG))
    }
}

impl Analyser {
    /// What the deck's checks keep.
    fn kept(&self) -> &SlidesChecks {
        self.0
            .caches()
            .product()
            .expect("a deck's analyser keeps the deck's checks")
    }

    /// [`analyse`], reusing what the last run computed; `changed` names the files changed
    /// since it (`Memo::build`).
    pub fn analyse(
        &mut self,
        changed: &Changed,
        files: &Files,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        wants: Wants,
    ) -> Analysis {
        self.0.analyse(changed, files, entry, fonts, wants).into()
    }

    /// [`analyse`](Self::analyse) in a document variant selection; a selection other than the
    /// last run's measures the placeholders again, which a size option moves.
    pub fn analyse_variant(
        &mut self,
        changed: &Changed,
        files: &Files,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        wants: Wants,
        selection: &VariantSelection,
    ) -> Analysis {
        self.0
            .analyse_variant(changed, files, entry, fonts, wants, selection)
            .into()
    }

    /// The layout report of the slides keyed `keys` of the deck built from `files`, as
    /// [`layout_of_slides`] gives it, reusing what the last run computed: the build is
    /// memoized and a slide whose texts were measured before is taken from the cache. Only
    /// those slides are read, the review is not run and no text is measured again by the
    /// extracted table's rows of the substituted families, so the report's texts carry their
    /// own lines and boxes only; a key no slide has is left out. Where no slide has one of
    /// `keys`, the deck is built, nothing is read and there is no report. The tree the deck
    /// evaluated to is [`Analyser::tree`].
    pub fn layout_of_slides(
        &mut self,
        changed: &Changed,
        files: &Files,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        keys: &[String],
    ) -> Result<Option<LayoutReport>, QueryError> {
        let selection = VariantSelection::default();
        self.0.prepare(changed, &selection);
        let built = self
            .0
            .parts_mut()
            .0
            .build_variant(files, entry, fonts, changed, &selection);
        // A build that failed after the evaluation leaves its tree in the memo.
        let tree = self.0.kept_tree(&built);
        let built = match built {
            Ok(built) => built,
            Err(e) => {
                return Err(not_built(
                    files,
                    fonts,
                    match tree {
                        Some(tree) => Ok((tree, Err(e))),
                        None => Err(e),
                    },
                ));
            }
        };
        let tree = match tree {
            Some(tree) => tree,
            None => {
                evaluate_variant(files, entry, &selection)
                    .map_err(|e| not_built(files, fonts, Err(e)))?
                    .evaluated
                    .root
            }
        };
        let only = slide_indices(&built, keys);
        if only.is_empty() {
            return Ok(None);
        }
        let deck_model = DeckModel::of(&built);
        let present: Vec<String> = keys
            .iter()
            .filter(|k| deck_model.deck.slides.iter().any(|s| &s.key == *k))
            .cloned()
            .collect();
        let (memo, caches) = self.0.parts_mut();
        let kept = caches
            .product_mut::<SlidesChecks>()
            .expect("a deck's analyser keeps the deck's checks");
        let inventory = Inventory::read_slides_cached(
            &built,
            files,
            fonts,
            memo.document_faces(),
            &mut kept.fitting,
            &only,
        );
        layout_report_of(&built, &tree, &inventory)
            .of_slides(&present)
            .map(Some)
    }

    /// The tree the last build evaluated to.
    pub fn tree(&self) -> Option<&Node> {
        self.0.tree()
    }

    /// The faces of the deck's fonts the memoized build parsed, for a drawing of the build it
    /// returned to take rather than parse again
    /// ([`text_resolver_with`](typeslides_doc::text_resolver_with)).
    pub fn deck_faces(&mut self) -> &mut DocumentFaces {
        self.0.document_faces()
    }

    /// The work the memoized build has done.
    pub fn work(&self) -> Work {
        self.0.work()
    }

    /// What the product's step of the memoized build keeps, read as its own type `T`
    /// (`Memo::part_memo`).
    pub fn part_memo<T: PartMemo>(&self) -> Option<&T> {
        self.0.part_memo()
    }

    /// How many times the placeholders were measured rather than taken from the cache.
    pub fn measured(&self) -> u64 {
        self.kept().measures.measured()
    }

    /// Slides the deck context wrote to read what they hold (Hangul, scheme colours), so far:
    /// those the build did not share with the deck read before.
    pub fn slides_written(&self) -> u64 {
        self.kept().measures.slides_read()
    }

    /// The texts the analyses measured, for a caller handing them measurements an earlier
    /// run kept ([`InventoryCache::read_stored`]) or keeping them for a later one
    /// ([`InventoryCache::stored_bytes`]).
    pub fn texts(&mut self) -> &mut InventoryCache {
        &mut self
            .0
            .parts_mut()
            .1
            .product_mut::<SlidesChecks>()
            .expect("a deck's analyser keeps the deck's checks")
            .inventory
    }

    /// How many slides' texts were measured rather than taken from the cache.
    pub fn slides_measured(&self) -> u64 {
        self.kept().inventory.measured()
    }

    /// How many slides' texts were read for the glossary rather than taken from the last run.
    pub fn term_slides_read(&self) -> u64 {
        self.kept().terms.slides_read()
    }

    /// How many slides' reviews were made rather than taken from the last run.
    pub fn slides_reviewed(&self) -> u64 {
        self.kept().review.read()
    }

    /// How many times a slide was held against the glossary's terms again: the slides read,
    /// and the slides that have a term a change of the glossary made.
    pub fn term_slides_reviewed(&self) -> u64 {
        self.kept().terms.slides_reviewed()
    }
}

/// What a [`Checker`] holds between checks ([`Checker::held`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckerHeld {
    pub reviews: usize,
    pub judged: usize,
    pub titles: usize,
    pub fixes: usize,
    pub fix_files: usize,
}

/// The checks of a deck an owner builds itself (the editor's session, whose memo is its one
/// build): what an [`Analyser`] keeps beside its memo, so each check reads again only the
/// slides an edit changed, the same report an analysis of the same files gives. What a check
/// keeps of a slide is kept by the slide's hash; the files that are not modules and changed
/// since the last check are told apart by a digest of each (`check_kept`).
///
/// Bound: the caches of an [`Analyser`] (each slide's measured texts, review, glossary reading
/// and title, the placeholders' measures, the plan's reading, the fixes of the last check's
/// diagnostics with the files they are at), the faces under the deck's `fonts/`, and a digest
/// of each file that is not a module; every cache is dropped by a change it can move.
pub struct Checker(CoreChecker);

impl Default for Checker {
    fn default() -> Self {
        Checker(CoreChecker::new(&SLIDES_LANG))
    }
}

impl Checker {
    /// What the deck's checks keep.
    fn kept(&self) -> &SlidesChecks {
        self.0
            .caches()
            .product()
            .expect("a deck's checker keeps the deck's checks")
    }

    /// The check of the deck the owner built from `files` in `selection` ([`analyse`]'s
    /// report), `outcome` the build or why the files did not build. Reads again the slides
    /// whose content changed since the last check, and the fixes of the files that changed;
    /// digests the files that are not modules to tell which of them changed.
    pub fn check(
        &mut self,
        files: &Files,
        selection: &VariantSelection,
        outcome: Outcome<'_>,
        fonts: Option<&Arc<AppFonts>>,
        wants: Wants,
    ) -> Checked {
        self.0.check(files, selection, outcome, fonts, wants).into()
    }

    /// [`check`](Self::check) run in steps, `pace` slides read between two yields
    /// (`typecore_registry::steps`): the same check, whatever the pace. The slides are read
    /// and reviewed run by run, then the review's codes are judged, the glossary is read and
    /// its findings placed, each yielding between slides; the fixes, the plan and the digests
    /// of the files are one step each. A code that compares the slides is judged in one step.
    ///
    /// A caller may stop at any yield and let the check go: the slides read until then are
    /// kept, so the next check, of this build or of a later one, reads only the rest.
    pub async fn check_stepping(
        &mut self,
        files: &Files,
        selection: &VariantSelection,
        outcome: Outcome<'_>,
        fonts: Option<&Arc<AppFonts>>,
        wants: Wants,
        pace: Pace,
    ) -> Checked {
        self.0
            .check_stepping(files, selection, outcome, fonts, wants, pace)
            .await
            .into()
    }

    /// The layout report of the slides keyed `keys` ([`LayoutReport::of_slides`]) of the build
    /// last checked: `built`, made from `files` and evaluated to `tree`. Reads those slides
    /// alone where the deck config keeps no review finding, each text the check measured taken
    /// from it.
    ///
    /// # Errors
    ///
    /// A key no slide has.
    pub fn layout_of_slides(
        &mut self,
        built: &Built,
        tree: &Node,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        keys: &[String],
    ) -> Result<LayoutReport, QueryError> {
        let only = slide_indices(built, keys);
        let (caches, folder) = self.0.parts_mut();
        let texts = &mut caches
            .product_mut::<SlidesChecks>()
            .expect("a deck's checker keeps the deck's checks")
            .inventory;
        let inventory = Inventory::read_slides_kept(built, files, fonts, folder, texts, &only);
        layout_report_of(built, tree, &inventory).of_slides(keys)
    }

    /// What the slides of the last check use that a deck policy names; no slide is read.
    pub fn style_in_use(&self) -> StyleInUse {
        self.kept().review.style_in_use()
    }

    /// The text `finding` of the last check of `built`, a finding of low contrast on the slide at
    /// `slide` (on none for a pair of theme colors), is about; no slide is read.
    pub fn low_contrast(
        &self,
        built: &Built,
        slide: Option<usize>,
        finding: &Diagnostic,
    ) -> Option<LowContrast> {
        self.kept().review.low_contrast(built, slide, finding)
    }

    /// The elements of the slide at `slide` that are not written where they read, of the last
    /// check of `built`; no slide is read.
    pub fn out_of_order(&self, built: &Built, slide: usize) -> Vec<ElementPath> {
        self.kept().review.out_of_order(built, slide)
    }

    /// How many slides' reviews were made rather than taken from the last check.
    pub fn slides_reviewed(&self) -> u64 {
        self.kept().review.read()
    }

    /// How many slides' texts were measured rather than taken from the cache.
    pub fn slides_measured(&self) -> u64 {
        self.kept().inventory.measured()
    }

    /// How many slides' texts were read for the glossary rather than taken from the last
    /// check.
    pub fn term_slides_read(&self) -> u64 {
        self.kept().terms.slides_read()
    }

    /// How many library calls were indexed or let go rather than taken from the last check.
    pub fn calls_indexed(&self) -> u64 {
        self.kept().inventory.calls_indexed()
    }

    /// How many slides' titles were read for the plan rather than taken from the last check.
    pub fn plan_slides_titled(&self) -> u64 {
        self.kept().plan.titled()
    }

    /// How many codes that compare the slides were judged rather than taken from the last
    /// check.
    pub fn deck_codes_judged(&self) -> u64 {
        self.kept().review.judgings()
    }

    /// How many diagnostics had their fixes made rather than taken from the last check.
    pub fn fixes_made(&self) -> u64 {
        self.0.caches().fixes().made()
    }

    /// How many diagnostics were compared with the last check's to find their fixes rather
    /// than found by pointer.
    pub fn fixes_compared(&self) -> u64 {
        self.0.caches().fixes().compared()
    }

    /// How many of the build's own diagnostics were copied rather than shared from the last
    /// check.
    pub fn build_diagnostics_copied(&self) -> u64 {
        self.0.caches().built().copied()
    }

    /// How many findings of the review, the glossary and the plan were placed rather than
    /// handed on as the last check placed them.
    pub fn findings_placed(&self) -> u64 {
        let kept = self.kept();
        kept.review.findings_placed() + kept.terms.findings_placed() + kept.plan.findings_made()
    }

    /// What the checker holds between checks, for a test that the retained counts stay flat:
    /// the slides' reviews, the findings kept of the codes that compare the slides, the
    /// slides' titles, and the diagnostics whose fixes are kept with the files they are at.
    pub fn held(&self) -> CheckerHeld {
        let (fixes, fix_files) = self.0.caches().fixes().held();
        let kept = self.kept();
        CheckerHeld {
            reviews: kept.review.held(),
            judged: kept.review.judged_held(),
            titles: kept.plan.held(),
            fixes,
            fix_files,
        }
    }

    /// How many files were digested to tell which changed: the files that are not modules,
    /// at each check.
    pub fn files_digested(&self) -> u64 {
        self.0.files_digested()
    }
}

/// Every diagnostic of the deck whose entry module is `entry`.
pub fn check(files: &Files, entry: &str, fonts: Option<&Arc<AppFonts>>) -> CheckReport {
    let run = run(files, entry, fonts);
    validated(files, fonts, run)
}

/// The report of `run`, with the conformance checks of every design of the deck's
/// `components/` (`docs/design/component-model.md`, conformance checks), as `validate`
/// reports it.
pub fn validated(files: &Files, fonts: Option<&Arc<AppFonts>>, run: Run) -> CheckReport {
    let registry = Registry::shared();
    let designs = deck_designs(registry, files);
    let more = designs_diagnostics(registry, files, run.tree.as_ref(), fonts, &designs);
    run.report.with(more)
}

/// Every diagnostic of the PPTX package `bytes` as read
/// ([`typeslides_doc::package_diagnostics`]): values outside their simple types and chart
/// formulas outside their workbooks. Nothing is laid out, so the report is measured by
/// estimate; a package that cannot be read is the report's failure.
pub fn check_package(bytes: &[u8]) -> CheckReport {
    match typeslides_pptx::read(bytes) {
        Ok(package) => CheckReport::new(package_diagnostics(&package), Measured::Estimate, None),
        Err(e) => CheckReport::new(
            Vec::<Diagnostic>::new(),
            Measured::Estimate,
            Some(e.to_string()),
        ),
    }
}
