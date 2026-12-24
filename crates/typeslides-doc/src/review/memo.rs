//! The review kept between builds (`docs/design/deck-inputs.md`, 「증분 검토」): each slide's
//! findings of the codes one slide decides, and what the codes that compare the slides read
//! of it, kept by the slide's key and hash ([`Built::parts`]), so a review reads again
//! only the slides the build wrote again.
//!
//! A slide's own codes are `layout-overflow`, `layout-off-slide`, `layout-overlap`,
//! `gap-below-limit`, `layout-items-overflow`, `layout-items-shrunk`, `density`, `letter-spacing-cjk`, `line-pitch-tight`, `alignment-drift`, `override-redundant`,
//! `rhythm-breathing-dense` and the accessibility and composition codes. The codes that
//! compare the slides read of each slide its contribution: the lines its texts break into
//! under a substituted family's row (`font-substituted`), its texts' lowest contrasts and
//! their theme slots (`contrast-low`, `contrast-theme-slot`), its stated sizes no text role
//! names (`size-unanchored`), its placeholders' values (`style-divergent`), its structure
//! fingerprint (`repetition-run`) and its title (`slide-title-duplicate`). Each such code is
//! judged from the contributions, which reads no slide; its findings are kept and judged again
//! only when what it reads of a slide written again differs, or the slides, their order, the
//! substitutions, the unread faces or the themes' sites do.
//!
//! Everything a slide's review reads beside the slide is the deck's: the masters with their
//! layouts and themes, the presentation, the app font set, the deck config and the plan file.
//! When one of them changes, every slide is read again.
//!
//! The full review ([`super::review_of`]) is this one from an empty memo, so the two give the
//! same findings in the same order.
//!
//! Each slide's own findings are kept placed and lowered ([`PlacedRuns`]), shared with the
//! review's answer, and placed again only for a slide read again, moved, or whose sites the
//! build wrote again. A code that compares the slides keeps its findings the same way: taken
//! whole, or judged again with each finding the last judging made alike handed on, a finding
//! is placed again only where its slide's sites changed. So a review after an edit of one
//! slide makes the findings of that slide alone and hands every other on by pointer.
//!
//! Bound: one kept review per slide of the last build, released with the slide; one copy of
//! the masters, the presentation, the deck config and the plan file, with their readings; the
//! last judging's findings of the codes that compare the slides and each slide's placed
//! findings, each with the sites it was placed by.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_font::{AppFonts, FontSubstitution, InstalledRecord};
use typecore_model::relationship::Relationship;
use typecore_registry::part::PartId;
use typecore_registry::steps::{Pace, block_on, yield_now};
use typecore_registry::{Code, Diagnostic, ElementPath, Measured, Severity, Site};
use typeslides_model::deck::Master;
use typeslides_model::schema::p;
use typeslides_registry::plan::PlanFile;

use super::access::{self, Title};
use super::found::{Finding, Found, Pass, PlacedBy, PlacedRuns, element_site, place};
use super::inventory::Slide;
use super::layout::{self, Named};
use super::rhythm::{self, Fingerprint};
use super::style::{self, Placeholder, Styled};
use super::visual::{self, Low, LowContrast, Visual};
use super::{Convention, Inventory, InventoryCache, conventions_among, inventory};
use crate::DeckModel;
use crate::config::{CONFIG, DeckConfig, deck_config};
use crate::plan::{PLAN, read_plan};
use typecore_doc::Files;
use typecore_doc::FontsSeen;
use typecore_doc::{DocumentFaces, UnreadFace};
use typecore_registry::part::PartHash;

/// What the review of one slide found of the codes one slide decides, unplaced, by pass, and
/// what the codes that compare the slides read of it.
#[derive(Debug, Clone)]
pub(super) struct SlideReview {
    /// The slide's index in the deck when it was read.
    index: usize,
    /// Which reading of the memo made this review, for telling it from a later one of the same
    /// slide.
    reading: u64,
    key: String,
    layout_id: String,
    layout: Vec<Finding>,
    visual: Vec<Finding>,
    redundant: Vec<Finding>,
    breathing: Vec<Finding>,
    access: Vec<Finding>,
    /// The substitutions its measuring asked for.
    asked: Vec<FontSubstitution>,
    named: Vec<Named>,
    lows: Vec<Low>,
    sizes: Vec<(Vec<usize>, Vec<i64>)>,
    /// Each size its texts state over the one they inherit, with how many elements state it.
    stated: BTreeMap<i64, usize>,
    background: &'static str,
    placeholders: Vec<Placeholder>,
    fingerprint: Fingerprint,
    title: Option<Title>,
    /// Where the elements stand that are not written where they read.
    out_of_order: Vec<Vec<usize>>,
    /// What measuring its texts asked of the faces installed on the machine.
    installed: InstalledRecord,
}

impl SlideReview {
    /// The review of `slide`, read from `built`.
    pub(super) fn of(
        slide: &Slide<'_>,
        model: &DeckModel,
        asked: &[FontSubstitution],
        config: &DeckConfig,
        plan: Option<&PlanFile>,
    ) -> Self {
        let policy = &config.policy;
        let measured = measured(model);
        let pass = |f: &dyn Fn(&mut Found)| {
            let mut out = Found::default();
            f(&mut out);
            out.into_findings()
        };
        let (background, placeholders) = style::placeholders(slide);
        SlideReview {
            index: slide.index,
            reading: 0,
            key: slide.key.to_string(),
            layout_id: slide.layout.to_string(),
            layout: pass(&|out| layout::local(slide, policy, measured, out)),
            visual: pass(&|out| visual::local(slide, policy, out)),
            redundant: pass(&|out| style::local(slide, out)),
            breathing: pass(&|out| rhythm::breathing(slide, policy, plan, out)),
            access: pass(&|out| access::local(slide, out)),
            asked: asked.to_vec(),
            named: layout::named(slide),
            lows: visual::lows(slide, model, policy),
            sizes: visual::sizes(slide, policy),
            stated: visual::stated_sizes(slide),
            background,
            placeholders,
            fingerprint: rhythm::fingerprint_of(slide),
            title: slide.checked.title.clone(),
            out_of_order: slide.checked.out_of_order.clone(),
            installed: slide.installed.clone(),
        }
    }
}

/// What a deck's slides use that a deck policy names (`docs/design/agent-authoring.md`,
/// 「덱 정책」).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleInUse {
    /// Each size in points the texts state over the one they inherit, smallest first, with how
    /// many elements state it.
    pub sizes: Vec<(f64, usize)>,
    /// What most slides give each placeholder of a layout.
    pub conventions: Vec<Convention>,
}

/// What a build's text was measured with.
pub(super) fn measured(model: &DeckModel) -> Measured {
    if model.layout.estimated {
        Measured::Estimate
    } else {
        Measured::Faces
    }
}

/// The codes that compare the slides, in the order [`judge`] gives their findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeckCode {
    Substituted,
    Contrast,
    Unanchored,
    Divergent,
    Repetition,
    Titles,
}

const DECK_CODES: [DeckCode; 6] = [
    DeckCode::Substituted,
    DeckCode::Contrast,
    DeckCode::Unanchored,
    DeckCode::Divergent,
    DeckCode::Repetition,
    DeckCode::Titles,
];

impl DeckCode {
    /// Whether what `code` reads of a slide differs between the reviews `old` and `new`.
    fn moved(self, old: &SlideReview, new: &SlideReview) -> bool {
        old.key != new.key
            || match self {
                DeckCode::Substituted => old.named != new.named || old.asked != new.asked,
                DeckCode::Contrast => {
                    old.layout_id != new.layout_id || {
                        let judged = old.lows.iter().map(Low::judged);
                        !judged.eq(new.lows.iter().map(Low::judged))
                    }
                }
                DeckCode::Unanchored => old.layout_id != new.layout_id || old.sizes != new.sizes,
                DeckCode::Divergent => {
                    old.layout_id != new.layout_id
                        || old.background != new.background
                        || old.placeholders != new.placeholders
                }
                DeckCode::Repetition => old.fingerprint != new.fingerprint,
                DeckCode::Titles => old.title != new.title,
            }
    }
}

/// The findings of every review code over `slides` (the reviews of the deck's slides, in slide
/// order, each with the index the slide has now), placed where `built` wrote what they
/// concern, in the order the passes give them: the layout codes, the visual codes, the style
/// codes, the rhythm codes and the accessibility codes, each code of one slide slide by slide.
pub(super) fn judge(
    slides: &[(usize, &SlideReview)],
    built: &Built,
    config: &DeckConfig,
    plan: Option<&PlanFile>,
    substitutions: &[FontSubstitution],
) -> Vec<Finding> {
    let mut out = Afresh {
        built,
        found: Vec::new(),
    };
    block_on(judge_with(
        slides,
        built,
        config,
        plan,
        substitutions,
        &mut out,
    ));
    out.found
}

/// What a judging of the reviews hands its findings to, in the order the findings come.
trait Judging {
    /// The findings `pass` made of the review `review` of the slide now at `index`.
    fn slide(&mut self, pass: Pass, index: usize, review: &SlideReview, findings: &[Finding]);
    /// The findings of `code`, a code that compares the slides, which `judge` judges.
    fn deck(&mut self, code: DeckCode, judge: &dyn Fn() -> Vec<Finding>);
}

/// A judging that keeps nothing: every finding placed anew.
struct Afresh<'b> {
    built: &'b Built,
    found: Vec<Finding>,
}

impl Judging for Afresh<'_> {
    fn slide(&mut self, _: Pass, index: usize, review: &SlideReview, findings: &[Finding]) {
        let Afresh { built, found } = self;
        let moved: Vec<Finding> = findings
            .iter()
            .map(|f| {
                if review.index == index {
                    f.clone()
                } else {
                    f.clone().moved_to(index)
                }
            })
            .collect();
        found.extend(place(moved, built));
    }

    fn deck(&mut self, _: DeckCode, judge: &dyn Fn() -> Vec<Finding>) {
        let Afresh { built, found } = self;
        found.extend(place(judge(), built));
    }
}

/// Hands `out` the findings `pick` takes of each of `slides` for `pass`: a slide's findings
/// are the ones made when it was read, at the index it has now. Yields after each slide that
/// has any.
async fn each(
    out: &mut dyn Judging,
    slides: &[(usize, &SlideReview)],
    pass: Pass,
    pick: fn(&SlideReview) -> &Vec<Finding>,
) {
    for (index, s) in slides {
        let findings = pick(s);
        if !findings.is_empty() {
            out.slide(pass, *index, s, findings);
            yield_now().await;
        }
    }
}

/// Judges the reviews `slides`, handing each slide's own findings and each code that compares
/// the slides to `out` in the order [`judge`] gives them. Yields after each slide's findings
/// of a pass and after each code that compares the slides; such a code is judged in one step.
async fn judge_with(
    slides: &[(usize, &SlideReview)],
    built: &Built,
    config: &DeckConfig,
    plan: Option<&PlanFile>,
    substitutions: &[FontSubstitution],
    out: &mut dyn Judging,
) {
    let policy = &config.policy;
    let measured = measured(DeckModel::of(built));
    let found = |f: &dyn Fn(&mut Found)| -> Vec<Finding> {
        let mut found = Found::default();
        f(&mut found);
        found.into_findings()
    };
    each(out, slides, Pass::Layout, |s| &s.layout).await;
    out.deck(DeckCode::Substituted, &|| {
        let named: Vec<(usize, &str, &[Named])> = slides
            .iter()
            .map(|(i, s)| (*i, s.key.as_str(), s.named.as_slice()))
            .collect();
        found(&|f| layout::substituted(&named, built, substitutions, measured, f))
    });
    yield_now().await;
    each(out, slides, Pass::Visual, |s| &s.visual).await;
    let visuals = || -> Vec<Visual<'_>> {
        slides
            .iter()
            .map(|(i, s)| Visual {
                index: *i,
                key: &s.key,
                layout: &s.layout_id,
                lows: &s.lows,
                sizes: &s.sizes,
            })
            .collect()
    };
    out.deck(DeckCode::Contrast, &|| {
        found(&|f| visual::contrast(&visuals(), built, f))
    });
    yield_now().await;
    out.deck(DeckCode::Unanchored, &|| {
        found(&|f| visual::unanchored(&visuals(), policy, f))
    });
    yield_now().await;
    out.deck(DeckCode::Divergent, &|| {
        let styled: Vec<Styled<'_>> = slides.iter().map(|(i, s)| styled(*i, s)).collect();
        found(&|f| style::divergent(&styled, f))
    });
    yield_now().await;
    each(out, slides, Pass::Redundant, |s| &s.redundant).await;
    out.deck(DeckCode::Repetition, &|| {
        let prints: Vec<(usize, &str, &Fingerprint)> = slides
            .iter()
            .map(|(i, s)| (*i, s.key.as_str(), &s.fingerprint))
            .collect();
        found(&|f| rhythm::repetition(&prints, policy, plan, f))
    });
    yield_now().await;
    each(out, slides, Pass::Breathing, |s| &s.breathing).await;
    each(out, slides, Pass::Access, |s| &s.access).await;
    out.deck(DeckCode::Titles, &|| {
        found(&|f| {
            access::titles(
                slides
                    .iter()
                    .map(|(i, s)| (*i, s.key.as_str(), s.title.as_ref())),
                f,
            )
        })
    });
}

/// A finding of a code that compares the slides as the last judging made it, placed and
/// lowered, with the sites placing it read.
struct DeckFinding {
    finding: Finding,
    by: Option<PlacedBy>,
    diagnostic: Arc<Diagnostic>,
}

impl DeckFinding {
    /// The finding as placed in `built`: as it was where its slide's sites are unchanged,
    /// placed again (and counted in `placed`) where they changed.
    fn again(self, built: &Built, config: &DeckConfig, placed: &mut PlacedRuns) -> Self {
        if self.by.as_ref().is_none_or(|by| by.holds(built)) {
            return self;
        }
        placed.count(1);
        DeckFinding::of(self.finding, built, config)
    }

    /// `finding` placed where `built` wrote what it concerns and lowered by `config`.
    fn of(finding: Finding, built: &Built, config: &DeckConfig) -> Self {
        let by = PlacedBy::of_finding(built, &finding);
        let placed = place(vec![finding.clone()], built)
            .pop()
            .unwrap_or_else(|| finding.clone());
        DeckFinding {
            finding,
            by,
            diagnostic: Arc::new(lowered(placed, config)),
        }
    }
}

/// A judging of the reviews a [`ReviewMemo`] keeps: each slide's own findings handed on as
/// they were placed and lowered before where the slide stands as it stood, each code that
/// compares the slides taken from the last judging where nothing it reads changed, its
/// findings placed again only where their slide's sites changed.
struct Kept<'m> {
    built: &'m Built,
    config: &'m DeckConfig,
    placed: &'m mut PlacedRuns,
    /// The last judging's findings by code, with whether what the code reads is unchanged
    /// since.
    last: Option<Vec<(DeckCode, bool, Vec<DeckFinding>)>>,
    /// This judging's findings of the codes that compare the slides.
    judged: Vec<(DeckCode, Vec<DeckFinding>)>,
    judgings: u64,
    out: Vec<Arc<Diagnostic>>,
}

impl Judging for Kept<'_> {
    fn slide(&mut self, pass: Pass, index: usize, review: &SlideReview, findings: &[Finding]) {
        let config = self.config;
        let run = self.placed.placed(
            &review.key,
            pass,
            review.reading,
            review.index,
            index,
            self.built,
            findings,
            &|f| lowered(f, config),
        );
        self.out.extend(run.iter().cloned());
    }

    fn deck(&mut self, code: DeckCode, judge: &dyn Fn() -> Vec<Finding>) {
        let (built, config) = (self.built, self.config);
        let taken = self.last.as_mut().and_then(|kept| {
            let at = kept.iter().position(|(c, _, _)| *c == code)?;
            let (_, holds, findings) = kept.swap_remove(at);
            Some((holds, findings))
        });
        let placed = &mut *self.placed;
        let made: Vec<DeckFinding> = match taken {
            Some((true, kept)) => kept
                .into_iter()
                .map(|k| k.again(built, config, placed))
                .collect(),
            last => {
                self.judgings += 1;
                // A finding the last judging made alike is handed on as it was placed.
                let mut last: Vec<Option<DeckFinding>> = last
                    .map(|(_, kept)| kept.into_iter().map(Some).collect())
                    .unwrap_or_default();
                let mut next = 0;
                judge()
                    .into_iter()
                    .map(|f| {
                        let at = (next..last.len())
                            .chain(0..next.min(last.len()))
                            .find(|&i| last[i].as_ref().is_some_and(|k| k.finding == f));
                        match at.and_then(|i| {
                            next = i + 1;
                            last[i].take()
                        }) {
                            Some(k) => k.again(built, config, placed),
                            None => {
                                placed.count(1);
                                DeckFinding::of(f, built, config)
                            }
                        }
                    })
                    .collect()
            }
        };
        self.out
            .extend(made.iter().map(|k| Arc::clone(&k.diagnostic)));
        self.judged.push((code, made));
    }
}

/// What the last review judged of the codes that compare the slides, placed and lowered, with
/// what the judging read beside the slides' reviews.
struct LastJudging {
    /// The keys of the slides judged, in slide order.
    order: Vec<String>,
    substitutions: Vec<FontSubstitution>,
    unread_faces: Vec<UnreadFace>,
    themes: BTreeMap<PartId, Site>,
    findings: Vec<(DeckCode, Vec<DeckFinding>)>,
}

/// A slide's review as `style-divergent` reads it, for the slide now at `index`.
pub(super) fn styled(index: usize, s: &SlideReview) -> Styled<'_> {
    Styled {
        index,
        key: &s.key,
        layout: &s.layout_id,
        background: s.background,
        placeholders: &s.placeholders,
    }
}

/// The families the deck's text named that another face answered: those each slide's
/// measuring asked for, in slide order, then the layout's, each once.
pub(super) fn substitutions(
    slides: &[(usize, &SlideReview)],
    built: &Built,
) -> Vec<FontSubstitution> {
    let mut out: Vec<FontSubstitution> = Vec::new();
    let measured = slides
        .iter()
        .flat_map(|(_, s)| &s.asked)
        .filter(|s| s.step.is_substitution());
    let deck_model = DeckModel::of(built);
    for s in measured.chain(&deck_model.layout.substitutions) {
        if !out.contains(s) {
            out.push(s.clone());
        }
    }
    out
}

/// The findings `config` keeps (`review.kept`) lowered to information, the reason beside
/// their message.
pub(super) fn kept(findings: Vec<Finding>, config: &DeckConfig) -> Vec<Diagnostic> {
    findings.into_iter().map(|f| lowered(f, config)).collect()
}

/// The diagnostic of `finding`, lowered to information where `config` keeps it.
fn lowered(finding: Finding, config: &DeckConfig) -> Diagnostic {
    let mut d = finding.diagnostic;
    if let Some(kept) = config.review.kept.iter().find(|k| k.keeps(&d)) {
        d.severity = Severity::Info;
        d.message = format!("{} (kept: {})", d.message, kept.reason);
    }
    d
}

/// What every slide's review reads beside the slide.
struct DeckInputs {
    masters: Vec<Master>,
    presentation: p::Presentation,
    presentation_rels: Vec<Relationship>,
    fonts: FontsSeen,
    estimated: bool,
    config: Option<Vec<u8>>,
    plan: Option<Vec<u8>>,
    /// The deck config and the plan as `config` and `plan` read, for the reviews of the same
    /// bytes.
    read: Arc<(DeckConfig, Option<PlanFile>)>,
}

impl DeckInputs {
    fn of(built: &Built, files: &Files, fonts: Option<&Arc<AppFonts>>) -> Self {
        let deck_model = DeckModel::of(built);
        DeckInputs {
            masters: deck_model.deck.masters.clone(),
            presentation: deck_model.deck.presentation.clone(),
            presentation_rels: deck_model.deck.presentation_rels.clone(),
            fonts: FontsSeen::of(fonts),
            estimated: deck_model.layout.estimated,
            config: files.get(CONFIG).cloned(),
            plan: files.get(PLAN).cloned(),
            read: Arc::new((
                deck_config(files).unwrap_or_default(),
                read_plan(files).ok().flatten(),
            )),
        }
    }

    /// Whether every input but the faces installed on the machine is the one read.
    fn is(&self, built: &Built, files: &Files, fonts: Option<&Arc<AppFonts>>) -> bool {
        let deck_model = DeckModel::of(built);
        self.fonts.is_set(fonts)
            && self.estimated == deck_model.layout.estimated
            && self.presentation == deck_model.deck.presentation
            && self.presentation_rels == deck_model.deck.presentation_rels
            && self.masters == deck_model.deck.masters
            && self.config.as_ref() == files.get(CONFIG)
            && self.plan.as_ref() == files.get(PLAN)
    }
}

/// The review kept between builds of one deck.
#[derive(Default)]
pub struct ReviewMemo {
    deck: Option<DeckInputs>,
    /// Each slide's review, by its key, with the hash of the slide it read.
    slides: BTreeMap<String, (PartHash, Option<SlideReview>)>,
    read: u64,
    /// The last judging of the codes that compare the slides.
    judged: Option<LastJudging>,
    /// The codes that compare the slides whose reading of a slide changed since the last
    /// judging.
    moved: Vec<DeckCode>,
    /// Codes that compare the slides judged rather than taken from the last review.
    judgings: u64,
    /// Each slide's own findings as placed.
    placed: PlacedRuns,
}

impl ReviewMemo {
    /// The review diagnostics of `built`, the deck built from `files` and laid out with
    /// `fonts` ([`super::review`]), reading only the slides whose hash differs from the one
    /// the memo read, their texts taken from `cache` where it measured them, and the fonts
    /// under `fonts/` from `folder`. Each diagnostic is shared with the memo, so a slide the
    /// build did not write again hands on the diagnostics it made before.
    pub fn review(
        &mut self,
        built: &Built,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: &mut InventoryCache,
    ) -> Vec<Arc<Diagnostic>> {
        block_on(self.review_stepping(built, files, fonts, folder, cache, Pace::Whole))
    }

    /// [`ReviewMemo::review`] run in steps: the slides to read are read `pace` slides a step,
    /// the texts they lack measured a text a step before, and each run's reviews are kept
    /// before the next; then the codes are judged in steps ([`judge_with`]). The diagnostics are the ones [`ReviewMemo::review`] gives, whatever
    /// the pace.
    ///
    /// A caller may let the review go at any yield: the slides read until then are kept by
    /// their hash, so the next review, of this build or of a later one, reads the others; a
    /// review let go while it judges judges every code again.
    pub async fn review_stepping(
        &mut self,
        built: &Built,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
        cache: &mut InventoryCache,
        pace: Pace,
    ) -> Vec<Arc<Diagnostic>> {
        let read = self.prepare(built, files, fonts);
        let (config, plan) = (&read.0, read.1.as_ref());
        let wanted: Vec<usize> = self.wanted(built).into_iter().collect();
        if !wanted.is_empty() {
            let checks = access::Checks::new(plan, config);
            // What every run reads beside its slides is a step of its own.
            let mut runs = inventory::Runs::begin(built, files, fonts, folder, cache);
            yield_now().await;
            for run in pace.runs(&wanted) {
                let only: BTreeSet<usize> = run.iter().copied().collect();
                // An owner that runs every step at once has the run measure its texts side
                // by side; one with a frame to give back measures them a text a step first.
                if pace != Pace::Whole {
                    runs.measure_stepping(built, cache, &checks, &only).await;
                }
                let (slides, asked) = runs.slides(
                    built,
                    files,
                    fonts,
                    folder,
                    cache,
                    &checks,
                    Some(&only),
                    true,
                );
                self.keep(built, &only, &slides, &asked, config, plan);
                drop(slides);
                yield_now().await;
            }
            runs.end(cache, true);
        }
        self.finish(built, config, plan).await
    }

    /// [`ReviewMemo::review`] of a deck read already ([`Inventory`]), its `files` and the app
    /// font set it was laid out with: the reviews of the slides whose hash differs are made
    /// from the reading.
    pub fn review_of(
        &mut self,
        inventory: &Inventory<'_>,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
    ) -> Vec<Arc<Diagnostic>> {
        self.review_read(
            inventory.built,
            files,
            fonts,
            &inventory.slides,
            &inventory.asked,
            &inventory.config,
            inventory.plan.as_ref(),
        )
    }

    /// [`ReviewMemo::review`] of a deck whose every slide is read already, `asked` the
    /// substitutions each of `slides` asked for: the reviews of the slides whose hash differs
    /// are made from them.
    #[allow(clippy::too_many_arguments)]
    fn review_read(
        &mut self,
        built: &Built,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
        slides: &[Slide<'_>],
        asked: &[Vec<FontSubstitution>],
        config: &DeckConfig,
        plan: Option<&PlanFile>,
    ) -> Vec<Arc<Diagnostic>> {
        self.prepare(built, files, fonts);
        let wanted = self.wanted(built);
        if !wanted.is_empty() {
            self.keep(built, &wanted, slides, asked, config, plan);
        }
        block_on(self.finish(built, config, plan))
    }

    /// Forgets every slide when an input every slide's review reads differs from the one the
    /// memo read, and the slides `built` no longer holds; gives the deck config and the plan
    /// as the deck's inputs read them.
    ///
    /// A change of the faces installed on the machine forgets only the slides whose texts
    /// asked for a family it touched; the rest read as they did.
    fn prepare(
        &mut self,
        built: &Built,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
    ) -> Arc<(DeckConfig, Option<PlanFile>)> {
        let same = self.deck.as_mut().is_some_and(|d| {
            if !d.is(built, files, fonts) {
                return false;
            }
            // Compared by pointer first, so a review after an edit walks no index.
            if d.fonts.is(fonts) {
                return true;
            }
            let Some(changed) = d.fonts.installed_changes(fonts) else {
                return false;
            };
            self.slides.retain(|_, (_, review)| {
                review
                    .as_ref()
                    .is_none_or(|r| !r.installed.touches(&changed))
            });
            d.fonts = FontsSeen::of(fonts);
            true
        });
        let deck = match self.deck.take() {
            Some(deck) if same => deck,
            _ => {
                self.slides.clear();
                self.judged = None;
                self.placed.clear();
                DeckInputs::of(built, files, fonts)
            }
        };
        let read = Arc::clone(&deck.read);
        self.deck = Some(deck);
        let deck_model = DeckModel::of(built);
        let keys: BTreeSet<&str> = deck_model
            .deck
            .slides
            .iter()
            .map(|s| s.key.as_str())
            .collect();
        self.slides.retain(|key, _| keys.contains(key.as_str()));
        self.placed.retain(&keys);
        read
    }

    /// The slides of `built`, by index, whose review the memo does not hold for their hash.
    fn wanted(&self, built: &Built) -> BTreeSet<usize> {
        DeckModel::of(built)
            .deck
            .slides
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                self.slides
                    .get(&s.key)
                    .is_none_or(|(hash, _)| built.parts.hash_at(*i) != Some(*hash))
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Keeps the review of each of `wanted` from `slides` (and none for one the reading has
    /// no slide of: a slide without a shape tree).
    fn keep(
        &mut self,
        built: &Built,
        wanted: &BTreeSet<usize>,
        slides: &[Slide<'_>],
        asked: &[Vec<FontSubstitution>],
        config: &DeckConfig,
        plan: Option<&PlanFile>,
    ) {
        let read: BTreeMap<usize, (&Slide<'_>, &[FontSubstitution])> = slides
            .iter()
            .zip(asked)
            .filter(|(s, _)| wanted.contains(&s.index))
            .map(|(s, a)| (s.index, (s, a.as_slice())))
            .collect();
        let deck_model = DeckModel::of(built);
        for &i in wanted {
            let (Some(slide), Some(hash)) = (deck_model.deck.slides.get(i), built.parts.hash_at(i))
            else {
                continue;
            };
            self.read += 1;
            let reading = self.read;
            let review = read.get(&i).map(|(s, a)| SlideReview {
                reading,
                ..SlideReview::of(s, deck_model, a, config, plan)
            });
            let old = self.slides.get(&slide.key).and_then(|(_, r)| r.as_ref());
            for code in DECK_CODES {
                let moved = match (old, &review) {
                    (Some(old), Some(new)) => code.moved(old, new),
                    (None, None) => false,
                    _ => true,
                };
                if moved && !self.moved.contains(&code) {
                    self.moved.push(code);
                }
            }
            self.slides.insert(slide.key.clone(), (hash, review));
        }
    }

    /// Every review code judged over the kept reviews, in slide order. A code that compares
    /// the slides is judged again only where what it reads of a slide changed since the last
    /// judging, or the slides, their order, the substitutions, the unread faces or the themes'
    /// sites did;
    /// otherwise its findings are the last judging's. Yields where [`judge_with`] does; the
    /// last judging is taken when the judging begins and kept again when it ends, so a
    /// judging let go between the two leaves none and the next judges every code.
    async fn finish(
        &mut self,
        built: &Built,
        config: &DeckConfig,
        plan: Option<&PlanFile>,
    ) -> Vec<Arc<Diagnostic>> {
        let slides: Vec<(usize, &SlideReview)> = DeckModel::of(built)
            .deck
            .slides
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, self.slides.get(&s.key)?.1.as_ref()?)))
            .collect();
        let substitutions = substitutions(&slides, built);
        let same_order = |j: &LastJudging| {
            j.order.len() == slides.len()
                && j.order.iter().zip(&slides).all(|(k, (_, s))| *k == s.key)
        };
        let last = self.judged.take();
        let order = match last.as_ref() {
            Some(j) if same_order(j) => None,
            _ => Some(slides.iter().map(|(_, s)| s.key.clone()).collect()),
        };
        let moved = std::mem::take(&mut self.moved);
        let deck_model = DeckModel::of(built);
        let (order, last_findings) = match last {
            Some(j) if order.is_none() => {
                let holds = |code: DeckCode| match code {
                    DeckCode::Substituted => {
                        j.substitutions == substitutions
                            && j.unread_faces == deck_model.layout.unread_faces
                    }
                    DeckCode::Contrast => j.themes == built.sites.themes,
                    _ => true,
                };
                let findings = j
                    .findings
                    .into_iter()
                    .map(|(code, kept)| (code, holds(code) && !moved.contains(&code), kept))
                    .collect::<Vec<_>>();
                (j.order, Some(findings))
            }
            _ => (order.unwrap_or_default(), None),
        };
        let mut kept = Kept {
            built,
            config,
            placed: &mut self.placed,
            last: last_findings,
            judged: Vec::new(),
            judgings: 0,
            out: Vec::new(),
        };
        judge_with(&slides, built, config, plan, &substitutions, &mut kept).await;
        let Kept {
            judged,
            judgings,
            out,
            ..
        } = kept;
        self.judgings += judgings;
        self.judged = Some(LastJudging {
            order,
            substitutions,
            unread_faces: deck_model.layout.unread_faces.clone(),
            themes: built.sites.themes.clone(),
            findings: judged,
        });
        out
    }

    /// How many codes that compare the slides were judged rather than taken from the last
    /// review.
    pub fn judgings(&self) -> u64 {
        self.judgings
    }

    /// The findings kept of the last judging of the codes that compare the slides.
    pub fn judged_held(&self) -> usize {
        self.judged
            .as_ref()
            .map_or(0, |j| j.findings.iter().map(|(_, f)| f.len()).sum())
    }

    /// How many findings were placed rather than handed on as the last review placed them.
    pub fn findings_placed(&self) -> u64 {
        self.placed.findings_placed()
    }

    /// How many slides the reviews read rather than took from the memo.
    pub fn read(&self) -> u64 {
        self.read
    }

    /// What the slides of the last review use that a deck policy names: taken from what the
    /// memo holds of them, so no slide is read.
    pub fn style_in_use(&self) -> StyleInUse {
        let slides: Vec<&SlideReview> = self
            .slides
            .values()
            .filter_map(|(_, review)| review.as_ref())
            .collect();
        let styled: Vec<Styled<'_>> = slides.iter().map(|s| styled(s.index, s)).collect();
        let mut sizes: BTreeMap<i64, usize> = BTreeMap::new();
        for (size, elements) in slides.iter().flat_map(|s| &s.stated) {
            *sizes.entry(*size).or_default() += elements;
        }
        StyleInUse {
            sizes: sizes
                .into_iter()
                .map(|(size, elements)| (size as f64 / 100.0, elements))
                .collect(),
            conventions: conventions_among(&styled),
        }
    }

    /// The text `finding`, a `contrast-low` on the slide at `slide` or a `contrast-theme-slot`
    /// (on no slide) of the last review of `built`, is about: the first in slide order for a pair
    /// of theme slots, which stands behind several. Taken from what the memo holds, so no slide is
    /// read; a finding on a slide looks at that slide alone.
    pub fn low_contrast(
        &self,
        built: &Built,
        slide: Option<usize>,
        finding: &Diagnostic,
    ) -> Option<LowContrast> {
        let slides = &DeckModel::of(built).deck.slides;
        let lows = |index: usize| {
            let review = self.slides.get(&slides.get(index)?.key)?.1.as_ref()?;
            Some(review.lows.iter())
        };
        let about = |index: usize, low: &Low| {
            Some(LowContrast {
                slide: index,
                element: element_site(built, index, &low.location).element?.path,
                words: low.words,
                background: low.background,
                threshold: low.threshold,
            })
        };
        match finding.code {
            Code::ContrastLow => {
                let (index, element) = slide.zip(finding.element.as_ref())?;
                lows(index)?
                    .filter_map(|low| about(index, low))
                    .find(|low| low.element == element.path)
            }
            Code::ContrastThemeSlot => (0..slides.len()).find_map(|index| {
                let low = lows(index)?.find(|low| low.is_of(finding))?;
                about(index, low)
            }),
            _ => None,
        }
    }

    /// The elements of the slide at `slide` whose place in the written order is not the one they
    /// read at (`reading-order`), in the order written. Taken from what the
    /// memo holds of the last review of `built`, so no slide is read.
    pub fn out_of_order(&self, built: &Built, slide: usize) -> Vec<ElementPath> {
        let slides = &DeckModel::of(built).deck.slides;
        let review = slides
            .get(slide)
            .and_then(|s| self.slides.get(&s.key)?.1.as_ref());
        review
            .into_iter()
            .flat_map(|r| &r.out_of_order)
            .filter_map(|at| Some(element_site(built, slide, at).element?.path))
            .collect()
    }

    /// The slides whose review the memo holds.
    pub fn held(&self) -> usize {
        self.slides.len()
    }

    /// Forgets every slide: the next review reads them all.
    pub fn clear(&mut self) {
        self.deck = None;
        self.slides.clear();
        self.judged = None;
        self.moved.clear();
        self.placed.clear();
    }
}
