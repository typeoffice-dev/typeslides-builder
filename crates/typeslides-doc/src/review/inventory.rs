//! What the review checks read of each slide: every shape-tree element in drawing order with
//! its frame on the slide, its fill, its text measured at its frame and its runs' applied
//! values, each beside where it was written.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use typeslides_registry::sound::unseen_sounds;

use sha2::{Digest, Sha256};
use typecore_color::Rgb;
use typecore_doc::Built;
use typecore_font::{
    AppFonts, FontReport, FontSubstitution, HeuristicTextMeasurer, InstalledRecord, Kinsoku,
    ScriptFontContext, extracted_face, keep_row, shared_font_mapping,
};
use typecore_layout::Laid;
use typecore_model::element::{ElementView, NonVisual};
use typecore_model::resolve::Source;
use typecore_model::resolve::group_fill;
use typecore_model::resolve::{Fill, Palette, Themed};
use typecore_model::schema::a;
use typecore_ooxml::Value;
use typecore_registry::layout::{PartPlan, PlanKey, PlanNode};
use typecore_registry::sites::ShapeSite;
use typecore_registry::steps::yield_now;
use typecore_text::applied::script_fonts;
use typecore_text::body::{MeasureContext, TextFlow};
use typecore_text::{BlockAnchor, EquationFace, PlacedLine};
use typeslides_model::element::presentation;
use typeslides_model::resolve::{Background, Placed, Scope};
use typeslides_model::schema::p;
use typeslides_registry::kinds::SLIDE;
use typeslides_text::applied::deck_kinsoku;

use crate::layout::text_leaf::{TextLeaf, leaf_of, measure_lines};
use crate::layout::{
    EMU_PER_PX, Faces, equation_face_source, measurer, reporting_resolver, slide_size,
};
use crate::{DeckModel, DocumentFiles, computed_frames, laid_slide};
use typecore_doc::DocumentFaces;

use super::access::{self, Checks};
use super::cache::{InventoryCache, TextCache, TextKey};
use super::calls::{CallIndex, SlideCalls};
use super::capacity::Autofit;
pub(super) use super::geometry::Rect;
use super::geometry::{Mapping, xfrm_rect};
use super::named;
use super::parallel::{in_order, workers_for};
pub(super) use super::runs::{Paint, Run};
use super::runs::{paint_of, runs};

/// A point in px.
const PT_PER_PX: f64 = 0.75;

/// The graphic data URIs of what a graphic frame shows.
pub(super) const CHART_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
pub(super) const CHARTEX_URI: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
pub(super) const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
pub(super) const DIAGRAM_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Shape,
    Picture,
    Frame,
    Connector,
    Group,
    Other,
}

/// A shape's text, measured at its frame.
#[derive(Debug, Clone)]
pub(super) struct Text {
    /// The text rectangle: the frame less the insets and the geometry's text rectangle.
    pub rect: Rect,
    pub lines: usize,
    /// The lines the box holds whole: those that end within its height less its insets,
    /// counted from the first line's top, to a pixel.
    pub capacity: usize,
    /// How far the text runs past the bottom of its frame, in EMU.
    pub overflow: i64,
    /// The font scale the deck records (`normAutofit`), 1 for none.
    pub font_scale: f64,
    /// How the text fits its box.
    pub autofit: Autofit,
    /// Where the text takes more lines than its box holds: the largest size of its largest
    /// run, in tenths of a point found by halving with the measurer, at which every line
    /// ends within the box. `None` where the text fits.
    pub fitting_size: Option<f64>,
    /// The typefaces its runs name, theme references resolved, in first-use order.
    pub fonts: Vec<String>,
    /// Each step from one baseline to the next within a paragraph: the paragraph, the
    /// step and the paragraph's largest drawn size, both in points.
    pub pitches: Vec<(usize, f64, f64)>,
    pub runs: Vec<Run>,
    /// Where its lines are held in the box, for lines that stand one under another; `None` for
    /// words that run down, whose lines stand side by side.
    pub anchor: Option<BlockAnchor>,
    /// The substituted families whose rows in the extracted table break the text at other
    /// places than the faces that draw it do, both measured unkerned, each with the lines
    /// the family's row gives and the lines the faces give.
    pub named_lines: Vec<(String, usize, usize)>,
    /// What its measurement read ([`TextKey`]).
    pub key: TextKey,
}

impl Text {
    /// Whether the text draws anything but spaces.
    pub fn visible(&self) -> bool {
        self.runs.iter().any(|r| !r.text.trim().is_empty())
    }
}

/// One shape-tree element of a slide.
#[derive(Debug, Clone)]
pub(super) struct Item<'d> {
    pub location: Vec<usize>,
    pub site: Option<&'d ShapeSite>,
    pub kind: Kind,
    /// The frame on the slide; `None` for an element that states none.
    pub frame: Option<Rect>,
    /// The element's own turn, clockwise, in 60,000ths of a degree; 0 for one not turned.
    pub turn: i64,
    /// Whether the element is flipped across either axis.
    pub flipped: bool,
    /// A shape's preset geometry (`rect`, `roundRect`).
    pub preset: Option<String>,
    /// A graphic frame's graphic data URI: what it shows.
    pub graphic: Option<&'d str>,
    /// Whether a picture is cropped or carries effects.
    pub picture_effect: bool,
    pub fill: Paint,
    /// `(type, idx)` of a placeholder.
    pub placeholder: Option<(String, Option<i64>)>,
    /// Whether the element states its own frame rather than inheriting its placeholder's.
    pub own_frame: bool,
    /// The frame its placeholder inherits from its layout or master, when it has one.
    pub inherited_frame: Option<Rect>,
    pub text: Option<Text>,
    /// Whether its author marked it as background ([`marked_background`]).
    pub background: bool,
    /// Whether its drawing properties carry alt text (`descr`, not blank).
    pub has_descr: bool,
    /// For a table graphic frame, what the accessibility diagnostics read of it.
    pub table: Option<access::TableFacts>,
    /// Whether it is the picture of a sound the show hides, the slide's narration among them:
    /// drawn in the editing view only, never content to describe.
    pub unseen: bool,
}

impl Item<'_> {
    /// Whether the element has text that draws something.
    pub fn has_text(&self) -> bool {
        self.text.as_ref().is_some_and(Text::visible)
    }

    /// The location of the group the element is in, empty for the slide's own tree.
    pub fn parent(&self) -> &[usize] {
        &self.location[..self.location.len() - 1]
    }
}

/// One slide's elements and what surrounds them.
#[derive(Debug, Clone)]
pub(super) struct Slide<'d> {
    /// Its index among the deck's slides.
    pub index: usize,
    pub key: &'d str,
    pub layout: &'d str,
    pub size: (i64, i64),
    pub background: Paint,
    /// Every element, in drawing order.
    pub items: Vec<Item<'d>>,
    /// The locations the layout placed: by a `Box`, by item props or by a connector's route.
    pub laid_out: BTreeSet<Vec<usize>>,
    /// The slide's layout tree, when anything on it is laid out.
    pub plan: Option<&'d PlanNode>,
    /// The slide's layout plan and that plan laid out, both filed under the plan's keys.
    pub laid: Option<(&'d PartPlan, &'d Laid<PlanKey>)>,
    /// The library calls at the sources its elements stand at.
    pub calls: SlideCalls,
    /// The accessibility and composition checks of the slide ([`access::check`]).
    pub checked: access::Checked,
    /// What measuring its texts asked of the faces installed on the machine and was
    /// answered: a review kept for it stands while an installed font change touches none of
    /// these names.
    pub installed: InstalledRecord,
}

/// What the deck's text is measured in: the faces its layout measured it with, and the
/// report of which step answered each family the measuring asked for.
pub(super) struct Measure {
    pub faces: Faces,
    report: Arc<FontReport>,
}

impl Measure {
    /// The faces `built`'s layout measured with, the deck's own faces taken from `folder`
    /// where their content is unchanged.
    pub(super) fn new(
        built: &Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
    ) -> Measure {
        let report = Arc::new(FontReport::default());
        let deck_model = DeckModel::of(built);
        let faces = fonts
            .and_then(|app| reporting_resolver(&deck_model.deck, files, app, &report, folder).ok())
            .map_or(Faces::Estimate, |resolver| Faces::App {
                resolver,
                mapping: shared_font_mapping(),
            });
        Measure { faces, report }
    }
}

/// Every slide of `built`, read for the review checks, the fonts under `fonts/` and the
/// embedded faces taken from `folder` where their content is unchanged.
pub(super) fn slides<'d>(
    built: &'d Built,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
) -> Vec<Slide<'d>> {
    let measure = Measure::new(built, files, fonts, folder);
    read_slides(
        built,
        &measure,
        None,
        &mut TextCache::default(),
        &CallIndex::of(built),
        &Checks::default(),
        None,
        false,
        &mut || Measure::new(built, files, fonts, folder),
    )
    .0
}

/// The families the text of the slides that asked `asked` named that another face answered,
/// in slide order, then the layout's, each once.
pub(super) fn substituted(asked: &[Vec<FontSubstitution>], built: &Built) -> Vec<FontSubstitution> {
    let mut substitutions: Vec<FontSubstitution> = Vec::new();
    let measured = asked.iter().flatten().filter(|s| s.step.is_substitution());
    let deck_model = DeckModel::of(built);
    for s in measured.chain(&deck_model.layout.substitutions) {
        if !substitutions.contains(s) {
            substitutions.push(s.clone());
        }
    }
    substitutions
}

/// The slides of `built` among `only` (every slide where none), read for the review checks,
/// each with the answers its measuring asked for, which name the families its text named that
/// another face answered. With `rows`, the texts of each slide whose measuring asked for a
/// substituted family the extracted table holds a row for are measured again by that row, and
/// hold the lines it gives where they differ (`font-substituted` reads them); without, that
/// second reading is left out. With `cache`, a slide measured before is taken from it
/// ([`InventoryCache`]). The deck's own faces are taken from `folder` where their content is
/// unchanged.
#[allow(clippy::too_many_arguments)]
pub(super) fn read<'d>(
    built: &'d Built,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    rows: bool,
    folder: &mut DocumentFaces,
    cache: Option<&mut InventoryCache>,
    checks: &Checks,
    only: Option<&BTreeSet<usize>>,
) -> (Vec<Slide<'d>>, Vec<Vec<FontSubstitution>>) {
    let Some(cache) = cache else {
        // Without a cache, a text two slides hold alike is still measured once.
        let measure = Measure::new(built, files, fonts, folder);
        let mut texts = TextCache::default();
        texts.begin();
        return read_with_texts(
            built,
            &measure,
            None,
            &mut texts,
            &CallIndex::of(built),
            checks,
            only,
            (rows, false),
            &mut || Measure::new(built, files, fonts, folder),
        );
    };
    let runs = Runs::begin(built, files, fonts, folder, cache);
    let read = runs.slides(built, files, fonts, folder, cache, checks, only, rows);
    runs.end(cache, only.is_some());
    read
}

/// A reading of slides of one build made in one run or in several, what it measures kept in
/// an [`InventoryCache`]: what every run reads beside its slides (the faces, the cache taken
/// to the build, the library calls) is made once, when the reading begins.
///
/// Between two runs the cache holds everything the runs before measured, so a reading let go
/// after any run loses nothing; only the texts no slide holds any more wait for the next
/// reading that ends.
pub(super) struct Runs {
    measure: Measure,
    /// The slides whose missing texts [`Runs::measure_stepping`] measured last: their run
    /// gathers none.
    measured: Option<BTreeSet<usize>>,
}

impl Runs {
    /// Begins a reading of slides of `built`, the deck's own faces taken from `folder` where
    /// their content is unchanged.
    pub(super) fn begin(
        built: &Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: &mut InventoryCache,
    ) -> Runs {
        let measure = Measure::new(built, files, fonts, folder);
        cache.prepare(built, files, fonts);
        cache.texts.begin();
        // The deck's library calls, taken forward from the last reading.
        cache.calls.take(built);
        Runs {
            measure,
            measured: None,
        }
    }

    /// Measures the texts the slides among `only` hold that the cache lacks, a text a step,
    /// so that the run of the same slides ([`Runs::slides`]) finds each measured: what an owner
    /// with a frame to give back asks for before the run, since one slide's texts can take
    /// longer than a frame gives. Each text's measurement depends on the text alone, so the run
    /// reads what it would have measured itself.
    ///
    /// Each text is kept in the cache as it is measured: a reading let go between two keeps
    /// the ones measured.
    pub(super) async fn measure_stepping(
        &mut self,
        built: &Built,
        cache: &mut InventoryCache,
        checks: &Checks,
        only: &BTreeSet<usize>,
    ) {
        let kinsoku = deck_kinsoku(&DeckModel::of(built).deck.presentation);
        let jobs = {
            let sites = sites_of(built, Some(only));
            let mut texts = std::mem::take(&mut cache.texts);
            let jobs = gather(
                built,
                &self.measure,
                Some(&*cache),
                &mut texts,
                &sites,
                Some(only),
                checks.fitting,
            );
            cache.texts = texts;
            jobs
        };
        for job in &jobs.list {
            let (text, rows, installed) = measured(&self.measure, job, &kinsoku);
            cache.texts.insert(job.key, text, rows, installed);
            yield_now().await;
        }
        self.measured = Some(only.clone());
    }

    /// One run: the slides among `only` (every slide where none) read as [`read`] reads them.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn slides<'d>(
        &self,
        built: &'d Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: &mut InventoryCache,
        checks: &Checks,
        only: Option<&BTreeSet<usize>>,
        rows: bool,
    ) -> (Vec<Slide<'d>>, Vec<Vec<FontSubstitution>>) {
        // The texts and the calls are held apart from the slides for the run and put back
        // when it ends.
        let mut texts = std::mem::take(&mut cache.texts);
        let calls = std::mem::take(&mut cache.calls);
        let gathered = only.is_some() && only == self.measured.as_ref();
        let read = read_with_texts(
            built,
            &self.measure,
            Some(cache),
            &mut texts,
            &calls,
            checks,
            only,
            (rows, gathered),
            &mut || Measure::new(built, files, fonts, folder),
        );
        cache.texts = texts;
        cache.calls = calls;
        read
    }

    /// Ends the reading: the texts it did not ask for and no slide kept holds are let go
    /// ([`InventoryCache::keep_texts`]), `partial` where the reading read some of the slides.
    pub(super) fn end(self, cache: &mut InventoryCache, partial: bool) {
        let texts = std::mem::take(&mut cache.texts);
        cache.keep_texts(texts, partial);
    }
}

/// [`read`] with the texts measured before in `texts`, the ones missing measured side by
/// side with the measures `workers` makes; `gathered` says that the texts the slides lacked
/// were measured before the call, so none is gathered.
#[allow(clippy::too_many_arguments)]
fn read_with_texts<'d>(
    built: &'d Built,
    measure: &Measure,
    mut cache: Option<&mut InventoryCache>,
    texts: &mut TextCache,
    calls: &CallIndex,
    checks: &Checks,
    only: Option<&BTreeSet<usize>>,
    (rows, gathered): (bool, bool),
    workers: &mut dyn FnMut() -> Measure,
) -> (Vec<Slide<'d>>, Vec<Vec<FontSubstitution>>) {
    let (mut slides, asked) = read_slides(
        built,
        measure,
        cache.as_deref_mut(),
        texts,
        calls,
        checks,
        only,
        gathered,
        workers,
    );
    if !rows {
        return (slides, asked);
    }
    // The families of the slides read: a slide's texts name a substituted family only where
    // its own measuring asked for it, so the families the other slides asked for change none
    // of its lines.
    let substitutions = substituted(&asked, built);
    let families: BTreeSet<&str> = substitutions
        .iter()
        .map(|s| s.requested.as_str())
        .filter(|family| extracted_face(family, 400, false).is_some())
        .collect();
    if families.is_empty() {
        return (slides, asked);
    }
    let families: Vec<&str> = families.into_iter().collect();
    let row_measured = named::read(built, &measure.faces, &mut slides, &asked, &families, texts);
    if let Some(c) = cache {
        c.count_rows(row_measured);
    }
    (slides, asked)
}

/// The slide indices a reading of `only` (every slide where none) reads among `count` slides,
/// in slide order.
fn indices(only: Option<&BTreeSet<usize>>, count: usize) -> impl Iterator<Item = usize> + '_ {
    let all = only.is_none().then_some(0..count);
    only.into_iter()
        .flatten()
        .copied()
        .chain(all.into_iter().flatten())
}

/// Where the elements of the slides among `only` (every slide where none) were written, by
/// slide and location.
fn sites_of<'d>(
    built: &'d Built,
    only: Option<&BTreeSet<usize>>,
) -> BTreeMap<(usize, &'d [usize]), &'d ShapeSite> {
    let mut sites = BTreeMap::new();
    let units = &built.sites.parts.units;
    for s in indices(only, units.len()) {
        for site in units.get(s).into_iter().flat_map(|run| run.iter()) {
            sites.insert((s, site.location.as_slice()), site);
        }
    }
    sites
}

/// The slides of `built` among `only` (every slide where none), their texts measured or taken
/// from `cache`, and for each slide the answers its measuring asked for, in the order they
/// arrived. What a run does is a walk of its own slides: none of the deck's other slides is
/// looked at.
#[allow(clippy::too_many_arguments)]
fn read_slides<'d>(
    built: &'d Built,
    measure: &Measure,
    mut cache: Option<&mut InventoryCache>,
    texts: &mut TextCache,
    calls: &CallIndex,
    checks: &Checks,
    only: Option<&BTreeSet<usize>>,
    gathered: bool,
    workers: &mut dyn FnMut() -> Measure,
) -> (Vec<Slide<'d>>, Vec<Vec<FontSubstitution>>) {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let kinsoku = deck_kinsoku(&deck.presentation);
    let (sw, sh) = slide_size(&deck.presentation);
    let sites = sites_of(built, only);
    // The texts no reading measured, gathered first and measured side by side; the reading
    // below then takes every text from the cache, in slide order.
    if !gathered {
        let jobs = gather(
            built,
            measure,
            cache.as_deref(),
            texts,
            &sites,
            only,
            checks.fitting,
        );
        measure_apart(jobs, texts, &kinsoku, workers);
    }
    let mut out = Vec::new();
    let mut asked = Vec::new();
    for index in indices(only, deck.slides.len()) {
        let Some(slide) = deck.slides.get(index) else {
            continue;
        };
        let Ok(scope) = Scope::slide(deck, index) else {
            continue;
        };
        let Some(tree) = slide
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        else {
            continue;
        };
        let palette = scope.palette().ok();
        let map = scope.color_map().map(|m| m.value);
        let script = script_fonts(&scope.theme());
        // Each text measures with its own context, so the answers it asks for are its own
        // whatever text asked first, and a text kept for another slide brings its answers.
        let equations = EquationFace::new(|| equation_face_source(&measure.faces));
        let fresh = || {
            MeasureContext::new(
                measurer(&measure.faces, &equations, &script),
                kinsoku.clone(),
            )
        };
        let plan = built
            .plan
            .part(built.parts.order(), SLIDE, &slide.key)
            .map(|p| &p.root);
        let laid_out = computed_frames(built, index);
        let background = match scope.background().map(|b| b.value) {
            Some(Background::Properties(props)) => {
                let fill = props.fill_properties.as_ref().map(|f| Themed {
                    value: Fill::from(f),
                    placeholder_color: None,
                });
                paint_of(fill.as_ref(), palette.as_ref(), map, || Paint::Other)
            }
            Some(Background::Themed(t)) => {
                paint_of(Some(&t), palette.as_ref(), map, || Paint::Other)
            }
            None => Paint::Solid {
                rgb: Rgb::new(0xFF, 0xFF, 0xFF),
                alpha: 1.0,
                slot: None,
            },
        };
        let kept = cache.as_deref().and_then(|c| c.get(slide));
        let mut kept_checked = kept.and_then(|k| k.checked.clone());
        let mut walk = Walk {
            scope: &scope,
            palette: palette.as_ref(),
            map,
            fresh: &fresh,
            report: &measure.report,
            script: &script,
            texts: &mut *texts,
            rows: Vec::new(),
            installed: InstalledRecord::default(),
            jobs: None,
            kept: kept.map(|k| &k.texts),
            index,
            sites: &sites,
            items: Vec::new(),
            fitting: checks.fitting,
            unseen: slide
                .slide
                .timing
                .as_deref()
                .map(unseen_sounds)
                .unwrap_or_default(),
        };
        walk.tree(tree, &[], Mapping::IDENTITY, &[]);
        // Taking the rows empties the report, so the next slide records its own asks
        // whatever this one asked.
        walk.take_answers();
        let Walk {
            items,
            rows: walked_rows,
            installed: walked_installed,
            ..
        } = walk;
        let (rows, installed) = match kept {
            Some(k) => (k.rows.clone(), k.installed.clone()),
            None => {
                let rows = walked_rows;
                let installed = walked_installed;
                if let Some(c) = cache.as_deref_mut() {
                    let texts = items
                        .iter()
                        .filter_map(|i| Some((i.location.clone(), i.text.clone()?)))
                        .collect();
                    c.insert(slide, texts, rows.clone(), installed.clone());
                }
                (rows, installed)
            }
        };
        asked.push(rows);
        let slide_calls = calls.slide(
            items
                .iter()
                .filter_map(|i| i.site.and_then(|s| s.site.source.as_ref())),
        );
        let mut read = Slide {
            index,
            key: &slide.key,
            layout: &slide.layout,
            size: (sw as i64, sh as i64),
            background,
            items,
            laid_out,
            plan,
            laid: laid_slide(built, index),
            calls: slide_calls,
            checked: access::Checked::default(),
            installed,
        };
        let inputs = checks.of(&slide.key);
        read.checked = match kept_checked.take_if(|c| c.inputs == inputs) {
            Some(checked) => checked,
            None => {
                let checked = access::check(&read, deck_model, inputs);
                if let Some(c) = cache.as_deref_mut() {
                    c.keep_checked(&slide.key, checked.clone());
                }
                checked
            }
        };
        out.push(read);
    }
    (out, asked)
}

/// The texts the slides read among `only` hold that neither `cache` keeps whole nor `texts`
/// holds: each slide walked as a reading walks it, measuring nothing.
fn gather(
    built: &Built,
    measure: &Measure,
    cache: Option<&InventoryCache>,
    texts: &mut TextCache,
    sites: &BTreeMap<(usize, &[usize]), &ShapeSite>,
    only: Option<&BTreeSet<usize>>,
    fitting: bool,
) -> TextJobs {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let mut jobs = TextJobs::default();
    for index in indices(only, deck.slides.len()) {
        let Some(slide) = deck.slides.get(index) else {
            continue;
        };
        if cache.and_then(|c| c.get(slide)).is_some() {
            continue;
        }
        let Ok(scope) = Scope::slide(deck, index) else {
            continue;
        };
        let Some(tree) = slide
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        else {
            continue;
        };
        let palette = scope.palette().ok();
        let script = script_fonts(&scope.theme());
        let unused = || unreachable_context();
        let mut walk = Walk {
            scope: &scope,
            palette: palette.as_ref(),
            map: scope.color_map().map(|m| m.value),
            fresh: &unused,
            report: &measure.report,
            script: &script,
            texts: &mut *texts,
            rows: Vec::new(),
            installed: InstalledRecord::default(),
            jobs: Some(&mut jobs),
            kept: None,
            index,
            sites,
            items: Vec::new(),
            fitting,
            unseen: slide
                .slide
                .timing
                .as_deref()
                .map(unseen_sounds)
                .unwrap_or_default(),
        };
        walk.tree(tree, &[], Mapping::IDENTITY, &[]);
    }
    jobs
}

/// The context a gathering walk is handed and never asks for.
fn unreachable_context() -> MeasureContext<'static> {
    MeasureContext::new(Box::new(HeuristicTextMeasurer), Kinsoku::default())
}

/// Measures `jobs` side by side, each with a fresh context and a worker's own report so its
/// answers are its own, and keeps each in `texts`. The order the workers finish in changes
/// nothing: each text's measurement and answers depend on the text alone.
fn measure_apart(
    jobs: TextJobs,
    texts: &mut TextCache,
    kinsoku: &Kinsoku,
    workers: &mut dyn FnMut() -> Measure,
) {
    let jobs = jobs.list;
    if jobs.is_empty() {
        return;
    }
    // A worker per few texts at least, so a small deck does not pay for chains it barely uses.
    let measures: Vec<Measure> = (0..workers_for(jobs.len(), 4)).map(|_| workers()).collect();
    let done = in_order(measures, &jobs, |measure, job| {
        measured(measure, job, kinsoku)
    });
    for (job, (text, rows, installed)) in jobs.iter().zip(done) {
        texts.insert(job.key, text, rows, installed);
    }
}

/// The text of `job` measured with a fresh context of `measure`, and the answers its
/// measuring asked for, taken out of the measure's report.
fn measured(
    measure: &Measure,
    job: &TextJob,
    kinsoku: &Kinsoku,
) -> (Text, Vec<FontSubstitution>, InstalledRecord) {
    let equations = EquationFace::new(|| equation_face_source(&measure.faces));
    let mut ctx = MeasureContext::new(
        measurer(&measure.faces, &equations, &job.script),
        kinsoku.clone(),
    );
    let text = measure_text(&job.leaf, job.w, job.h, job.key, job.fitting, &mut ctx);
    (
        text,
        measure.report.take_rows(),
        measure.report.take_installed(),
    )
}

struct Walk<'s, 'd, 'c> {
    scope: &'s Scope<'d>,
    palette: Option<&'s Palette>,
    map: Option<&'d a::ColorMapping>,
    /// A context to measure one text with.
    fresh: &'s dyn Fn() -> MeasureContext<'c>,
    /// Where measuring records the answers it asks for.
    report: &'s FontReport,
    /// The theme's script faces, which a text's measurement reads.
    script: &'s ScriptFontContext,
    /// The texts measured before, on this slide or another.
    texts: &'s mut TextCache,
    /// The answers the slide's texts asked for, in the order they arrived.
    rows: Vec<FontSubstitution>,
    installed: InstalledRecord,
    /// When the walk gathers the texts to measure rather than measuring them.
    jobs: Option<&'s mut TextJobs>,
    /// The slide's texts as measured before, by location, when the cache holds them.
    kept: Option<&'s BTreeMap<Vec<usize>, Text>>,
    index: usize,
    sites: &'s BTreeMap<(usize, &'d [usize]), &'d ShapeSite>,
    items: Vec<Item<'d>>,
    /// An overflowing text's fitting size is not searched for ([`Checks::fitting`]).
    fitting: bool,
    /// The shape identifiers of the pictures of the sounds the show hides.
    unseen: BTreeSet<String>,
}

impl<'d> Walk<'_, 'd, '_> {
    fn tree(
        &mut self,
        group: &'d p::GroupShape,
        at: &[usize],
        mapping: Mapping,
        ancestors: &[&'d p::GroupShape],
    ) {
        let mut ancestors_here = vec![group];
        ancestors_here.extend_from_slice(ancestors);
        for (i, entry) in group.choice.iter().enumerate() {
            let mut location = at.to_vec();
            location.push(i);
            let site = self.sites.get(&(self.index, location.as_slice())).copied();
            let item = match entry {
                p::GroupShapeChoiceChoice::Sp(sp) => {
                    self.shape(sp, location, site, mapping, &ancestors_here)
                }
                p::GroupShapeChoiceChoice::Pic(pic) => self.placed(
                    Placed::Picture(pic),
                    Kind::Picture,
                    location,
                    site,
                    mapping,
                    Paint::Other,
                ),
                p::GroupShapeChoiceChoice::GraphicFrame(f) => self.placed(
                    Placed::Frame(f),
                    Kind::Frame,
                    location,
                    site,
                    mapping,
                    Paint::Other,
                ),
                p::GroupShapeChoiceChoice::CxnSp(c) => self.placed(
                    Placed::Connector(c),
                    Kind::Connector,
                    location,
                    site,
                    mapping,
                    Paint::None,
                ),
                p::GroupShapeChoiceChoice::GrpSp(g) => {
                    let xfrm = g.grp_sp_pr.as_deref().and_then(|p| p.xfrm.as_deref());
                    let frame = xfrm.and_then(|x| {
                        let off = x.off.as_deref()?;
                        let ext = x.ext.as_deref()?;
                        Some(mapping.rect(off.x?.0, off.y?.0, ext.cx?.0, ext.cy?.0))
                    });
                    let item = Item {
                        location: location.clone(),
                        site,
                        kind: Kind::Group,
                        frame,
                        turn: xfrm.and_then(|x| x.rot).map_or(0, |r| r.0),
                        flipped: xfrm.is_some_and(|x| {
                            x.flip_h.unwrap_or(false) || x.flip_v.unwrap_or(false)
                        }),
                        preset: None,
                        graphic: None,
                        picture_effect: false,
                        fill: Paint::None,
                        placeholder: None,
                        own_frame: true,
                        inherited_frame: None,
                        text: None,
                        background: marked_background(
                            g.nv_grp_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                        ),
                        has_descr: has_descr(
                            g.nv_grp_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                        ),
                        table: None,
                        unseen: false,
                    };
                    self.items.push(item);
                    let inner = xfrm.map_or(mapping, |x| mapping.inside(x));
                    self.tree(g, &location, inner, &ancestors_here);
                    continue;
                }
                _ => Item {
                    location,
                    site,
                    kind: Kind::Other,
                    frame: None,
                    turn: 0,
                    flipped: false,
                    preset: None,
                    graphic: None,
                    picture_effect: false,
                    fill: Paint::None,
                    placeholder: None,
                    own_frame: false,
                    inherited_frame: None,
                    text: None,
                    background: false,
                    has_descr: false,
                    table: None,
                    unseen: false,
                },
            };
            let drawing = match entry {
                p::GroupShapeChoiceChoice::Sp(sp) => {
                    sp.nv_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
                }
                p::GroupShapeChoiceChoice::Pic(pic) => {
                    pic.nv_pic_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
                }
                p::GroupShapeChoiceChoice::GraphicFrame(f) => f
                    .nv_graphic_frame_pr
                    .as_deref()
                    .and_then(|n| n.c_nv_pr.as_deref()),
                p::GroupShapeChoiceChoice::CxnSp(c) => {
                    c.nv_cxn_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
                }
                _ => None,
            };
            let item = Item {
                background: marked_background(drawing),
                has_descr: has_descr(drawing),
                ..item
            };
            self.items.push(item);
        }
    }

    fn frame_of(
        &self,
        node: Placed<'d>,
        mapping: Mapping,
    ) -> (Option<Rect>, bool, (i64, bool), Option<Rect>) {
        let applied = self.scope.transform(node);
        let rect = applied
            .as_ref()
            .and_then(|x| xfrm_rect(x.value))
            .map(|(x, y, w, h)| mapping.rect(x, y, w, h));
        let own = applied
            .as_ref()
            .is_some_and(|x| matches!(x.source, Source::Own));
        let turn = applied
            .as_ref()
            .and_then(|x| x.value.rot)
            .map_or(0, |r| r.0);
        let flipped = applied
            .as_ref()
            .is_some_and(|x| x.value.flip_h.unwrap_or(false) || x.value.flip_v.unwrap_or(false));
        // The frame the placeholder would take without a frame of its own.
        let inherited = self
            .scope
            .inherited_transform(node)
            .and_then(|x| xfrm_rect(x.value))
            .map(|(x, y, w, h)| mapping.rect(x, y, w, h));
        (rect, own, (turn, flipped), inherited)
    }

    fn placed(
        &mut self,
        node: Placed<'d>,
        kind: Kind,
        location: Vec<usize>,
        site: Option<&'d ShapeSite>,
        mapping: Mapping,
        fill: Paint,
    ) -> Item<'d> {
        let (frame, own_frame, (turn, flipped), inherited_frame) = self.frame_of(node, mapping);
        Item {
            location,
            site,
            kind,
            frame,
            turn,
            flipped,
            preset: preset_of(node),
            graphic: graphic_of(node),
            picture_effect: picture_effect(node),
            fill,
            placeholder: placeholder_of(node),
            own_frame,
            inherited_frame,
            text: None,
            background: false,
            has_descr: false,
            table: match node {
                Placed::Frame(f) => access::table_facts(f),
                _ => None,
            },
            unseen: match node {
                Placed::Picture(pic) => pic
                    .nv_pic_pr
                    .as_deref()
                    .and_then(|n| n.c_nv_pr.as_deref())
                    .and_then(|c| c.id)
                    .is_some_and(|id| self.unseen.contains(&id.to_string())),
                _ => false,
            },
        }
    }

    fn shape(
        &mut self,
        sp: &'d p::Shape,
        location: Vec<usize>,
        site: Option<&'d ShapeSite>,
        mapping: Mapping,
        ancestors: &[&'d p::GroupShape],
    ) -> Item<'d> {
        let scope = self.scope;
        let (palette, map) = (self.palette, self.map);
        let applied = scope.shape_properties(sp);
        let fill = paint_of(
            applied.fill.as_ref().map(|f| &f.value),
            palette,
            map,
            || {
                let groups: Vec<ElementView<'_>> = ancestors
                    .iter()
                    .map(|g| presentation::group_view(g))
                    .collect();
                let group = group_fill(&groups);
                paint_of(group.as_ref().map(|f| &f.value), palette, map, || {
                    Paint::None
                })
            },
        );
        let mut item = self.placed(
            Placed::Shape(sp),
            Kind::Shape,
            location,
            site,
            mapping,
            fill,
        );
        if let Some(frame) = item.frame {
            item.text = match self.kept {
                Some(kept) => {
                    let text = kept.get(&item.location).cloned();
                    // A slide taken whole still asks for its texts' measurements.
                    if let Some(text) = &text {
                        self.texts.get(&text.key);
                    }
                    text
                }
                None => self.text(sp, frame),
            };
        }
        item
    }

    /// Adds the answers the report recorded since it was last taken to the slide's.
    fn take_answers(&mut self) {
        for row in self.report.take_rows() {
            keep_row(&mut self.rows, row);
        }
        self.installed.extend(&self.report.take_installed());
    }

    /// The text of `sp` in `frame`: the measurement kept for what it reads, placed in
    /// `frame`, or measured now and kept.
    fn text(&mut self, sp: &'d p::Shape, frame: Rect) -> Option<Text> {
        let leaf = leaf_of(self.scope, sp).ok()??;
        let (w, h) = (frame.w as f64, frame.h as f64);
        let key = text_key(&leaf, w, h, self.script);
        if let Some(kept) = self.texts.get(&key) {
            let mut text = kept.text.clone();
            for row in &kept.rows {
                keep_row(&mut self.rows, row.clone());
            }
            self.installed.extend(&kept.installed);
            self.place(&mut text, sp, &leaf, frame);
            return Some(text);
        }
        if let Some(jobs) = self.jobs.as_mut() {
            // Gathering what to measure: the text is measured apart and taken from the cache.
            if jobs.keys.insert(key) {
                jobs.list.push(TextJob {
                    key,
                    leaf,
                    w: frame.w,
                    h: frame.h,
                    script: self.script.clone(),
                    fitting: self.fitting,
                });
            }
            return None;
        }
        // What was recorded before belongs to the slide, not to this text.
        self.take_answers();
        let mut ctx = (self.fresh)();
        let kept = measure_text(&leaf, frame.w, frame.h, key, self.fitting, &mut ctx);
        let rows = self.report.take_rows();
        let installed = self.report.take_installed();
        for row in &rows {
            keep_row(&mut self.rows, row.clone());
        }
        self.installed.extend(&installed);
        let mut text = kept.clone();
        self.place(&mut text, sp, &leaf, frame);
        self.texts.insert(key, kept, rows, installed);
        Some(text)
    }

    /// Places a measured text in the `frame` of `sp`, whose body is `leaf`, with what is read of
    /// the shape rather than measured: its runs and where its lines are held.
    fn place(&self, text: &mut Text, sp: &p::Shape, leaf: &TextLeaf, frame: Rect) {
        text.rect.x += frame.x;
        text.rect.y += frame.y;
        text.runs = runs(self.scope, sp, text.font_scale, self.palette, self.map);
        let request = &leaf.frame.request;
        text.anchor = (request.flow == TextFlow::Across).then_some(request.anchor);
    }
}

/// A text a gathering walk found missing from the cache: what its measurement reads.
pub(super) struct TextJob {
    key: TextKey,
    leaf: TextLeaf,
    w: i64,
    h: i64,
    script: ScriptFontContext,
    /// Its fitting size is not searched for ([`Checks::fitting`]).
    fitting: bool,
}

/// The texts a gathering walk found, each once.
#[derive(Default)]
pub(super) struct TextJobs {
    keys: HashSet<TextKey>,
    list: Vec<TextJob>,
}

/// The text measured from `leaf` in a frame `w` by `h` EMU at the origin with `ctx`, its runs
/// and its anchor left out: they are read from the shape where the text is placed. A text read
/// for `fitting` has no fitting size searched for.
fn measure_text(
    leaf: &TextLeaf,
    w: i64,
    h: i64,
    key: TextKey,
    fitting: bool,
    ctx: &mut MeasureContext<'_>,
) -> Text {
    let frame = Rect { x: 0, y: 0, w, h };
    {
        let (w, h) = (frame.w as f64, frame.h as f64);
        let request = leaf.drawn(Some(w), Some(h), ctx);
        let (size, lines) = measure_lines(ctx, &request, Some(w), Some(h));
        let ins = request.insets;
        let rect = Rect {
            x: frame.x + (ins.left * EMU_PER_PX) as i64,
            y: frame.y + (ins.top * EMU_PER_PX) as i64,
            w: frame.w - ((ins.left + ins.right) * EMU_PER_PX) as i64,
            h: frame.h - ((ins.top + ins.bottom) * EMU_PER_PX) as i64,
        };
        let font_scale = request.font_scale;
        let mut fonts: Vec<String> = Vec::new();
        for run in request.paragraphs.iter().flat_map(|p| &p.runs) {
            let props = &run.properties;
            for face in [&props.font_family, &props.font_family_ea]
                .into_iter()
                .flatten()
            {
                if !face.is_empty() && !fonts.contains(face) {
                    fonts.push(face.clone());
                }
            }
        }
        let largest = |paragraph: usize| -> f64 {
            request
                .paragraphs
                .get(paragraph)
                .map(|p| {
                    p.runs
                        .iter()
                        .map(|r| {
                            r.properties
                                .font_size
                                .map_or(request.default_font_size.0, |s| s.0)
                        })
                        .fold(0.0, f64::max)
                })
                .unwrap_or(request.default_font_size.0)
                * font_scale
        };
        let pitches = lines
            .windows(2)
            .filter(|pair| pair[0].line.paragraph == pair[1].line.paragraph)
            .map(|pair| {
                let p = pair[0].line.paragraph;
                (
                    p,
                    (pair[1].baseline - pair[0].baseline) * PT_PER_PX,
                    largest(p),
                )
            })
            .collect();
        let overflow = if leaf.fit_shape {
            0
        } else {
            (size.height.ceil() as i64 - frame.h).max(0)
        };
        // Lines counted from the first line's top, whatever the anchor puts above it.
        let inner = h / EMU_PER_PX - ins.top - ins.bottom;
        let holds = |placed: &[PlacedLine]| -> usize {
            let first = placed.first().map_or(0.0, |l| l.top);
            placed
                .iter()
                .filter(|l| l.top - first + l.line.height <= inner + 1.0)
                .count()
        };
        let capacity = if leaf.fit_shape {
            lines.len()
        } else {
            holds(&lines)
        };
        let fitting_size = (!fitting && capacity < lines.len()).then(|| {
            // The largest run's size in tenths of a point; halve between the smallest
            // tenth and the size that does not fit.
            let base = request
                .paragraphs
                .iter()
                .flat_map(|p| &p.runs)
                .map(|r| {
                    r.properties
                        .font_size
                        .map_or(request.default_font_size.0, |s| s.0)
                })
                .fold(request.default_font_size.0, f64::max);
            let tenths = (base * font_scale * 10.0).round() as i64;
            let (mut lo, mut hi) = (0_i64, tenths);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                let mut probe = request.clone();
                probe.font_scale = mid as f64 / 10.0 / base;
                let (_, placed) = measure_lines(ctx, &probe, Some(w), Some(h));
                if holds(&placed) >= placed.len() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            lo as f64 / 10.0
        });
        Text {
            rect,
            lines: lines.len(),
            capacity,
            overflow,
            font_scale,
            autofit: if leaf.shrink {
                Autofit::Shrink
            } else if leaf.fit_shape {
                Autofit::Resize
            } else {
                Autofit::None
            },
            fitting_size,
            fonts,
            pitches,
            runs: Vec::new(),
            anchor: None,
            named_lines: Vec::new(),
            key,
        }
    }
}

/// The [`TextKey`] of a text measured from `leaf` in a box `w` by `h` EMU with the theme's
/// script faces `script`: the hash of every value the measurement reads beside the deck's
/// faces, line-break rules and equation face.
pub(super) fn text_key(leaf: &TextLeaf, w: f64, h: f64, script: &ScriptFontContext) -> TextKey {
    let mut hash = Sha256::new();
    hash.update(format!(
        "{leaf:?}\u{1}{}\u{1}{}\u{1}{script:?}",
        w.to_bits(),
        h.to_bits()
    ));
    hash.finalize().into()
}

/// A shape's preset geometry name.
fn preset_of(node: Placed<'_>) -> Option<String> {
    let Placed::Shape(sp) = node else {
        return None;
    };
    match sp.sp_pr.as_deref()?.choice.as_ref()? {
        a::ShapePropertiesChoiceChoice::PrstGeom(g) => g.prst.as_ref().map(Value::format),
        a::ShapePropertiesChoiceChoice::CustGeom(_) => None,
    }
}

/// A graphic frame's graphic data URI.
fn graphic_of(node: Placed<'_>) -> Option<&str> {
    let Placed::Frame(f) = node else {
        return None;
    };
    f.graphic
        .as_deref()?
        .graphic_data
        .as_deref()?
        .uri
        .as_deref()
}

/// Whether a picture is cropped (`a:srcRect` with an edge other than zero) or carries an
/// effect on its picture (`a:blip`'s effects) or on its shape (`a:effectLst`,
/// `a:effectDag`).
fn picture_effect(node: Placed<'_>) -> bool {
    let Placed::Picture(pic) = node else {
        return false;
    };
    let fill = pic.blip_fill.as_deref();
    let cropped = fill.and_then(|f| f.src_rect.as_deref()).is_some_and(|r| {
        [r.l, r.t, r.r, r.b]
            .iter()
            .any(|e| e.is_some_and(|e| e.0 != 0))
    });
    let blip = fill
        .and_then(|f| f.blip.as_deref())
        .is_some_and(|b| !b.choice.is_empty());
    let shape = pic
        .sp_pr
        .as_deref()
        .and_then(|s| s.choice_3.as_ref())
        .is_some_and(|c| match c {
            a::ShapePropertiesChoice3Choice::EffectLst(l) => {
                l.blur.is_some()
                    || l.fill_overlay.is_some()
                    || l.glow.is_some()
                    || l.inner_shdw.is_some()
                    || l.outer_shdw.is_some()
                    || l.prst_shdw.is_some()
                    || l.reflection.is_some()
                    || l.soft_edge.is_some()
            }
            a::ShapePropertiesChoice3Choice::EffectDag(_) => true,
        });
    cropped || blip || shape
}

/// Whether an element's author marked it as background: PowerPoint's 「Mark as decorative」,
/// `adec:decorative val="1"` in its drawing properties' extension list.
fn marked_background(drawing: Option<&a::NonVisualDrawingProps>) -> bool {
    NonVisual::of(drawing).decorative
}

/// Whether an element's drawing properties carry alt text.
fn has_descr(drawing: Option<&a::NonVisualDrawingProps>) -> bool {
    drawing
        .and_then(|d| d.descr.as_deref())
        .is_some_and(|d| !d.trim().is_empty())
}

fn placeholder_of(node: Placed<'_>) -> Option<(String, Option<i64>)> {
    let ph = node.placeholder()?;
    let ty = ph
        .type_
        .as_ref()
        .map_or_else(|| "obj".to_string(), Value::format);
    Some((ty, ph.idx))
}
