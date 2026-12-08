//! What the layout report reads of each slide (`docs/design/agent-authoring.md`, layout
//! report, structure fingerprint, when a render is needed): every element of its shape
//! tree, the ones placed by `frame` and the placeholders at their inherited frame included,
//! with its text measured at its final frame, the overlaps the review does not excuse, and
//! the reasons an element needs a picture to be judged.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_font::{AppFonts, FontSubstitution};
use typecore_registry::Code;
use typecore_registry::sites::ShapeSite;
use typeslides_registry::plan::PlanFile;

use super::access::Checks;
use super::capacity::Autofit;
use super::findings;
use super::inventory::{self, CHART_URI, CHARTEX_URI, DIAGRAM_URI, Item, Kind, Slide};
use super::kept;
use super::layout::{Excuse, overlapping, past_edges};
use super::rhythm::{CallNames, Composition, Fingerprint, fingerprint_of};
use super::visual::behind;
use crate::DeckModel;
use crate::config::{DeckConfig, deck_config};
use crate::plan::read_plan;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;

/// The characters of an element's text the report quotes.
pub const EXCERPT_CHARS: usize = 40;

/// What kind of shape-tree element an element is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    Shape,
    Picture,
    /// A graphic frame: a chart, a table, a diagram, an object.
    Frame,
    Connector,
    Group,
    /// Content of the tree the review reads nothing of (alternate content, a content part).
    Other,
}

/// Why an element needs a picture to be judged: what the numbers cannot settle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderReason {
    /// A chart or an extended chart.
    Chart,
    /// A SmartArt diagram.
    Smartart,
    /// A cropped picture, or one carrying effects.
    PictureEffect,
    /// A rotated or flipped element.
    Transform,
    /// A warning the author kept: an overlap between members of one `Box group` or with an
    /// element marked as background, or an element at which a finding of the deck config's
    /// `review.kept` was found.
    KeptWarning,
    /// Text over a gradient, a picture or a pattern, whose contrast cannot be computed.
    BackgroundNotSolid,
}

/// A rectangle on the slide, in EMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmuBox {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl From<inventory::Rect> for EmuBox {
    fn from(r: inventory::Rect) -> Self {
        EmuBox {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    }
}

/// A face an element's text names, and the face it was measured in where another answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontUse {
    pub requested: String,
    pub substitute: Option<String>,
}

/// An element's text, measured at its final frame.
#[derive(Debug, Clone, PartialEq)]
pub struct TextRecord {
    /// The text rectangle: the frame less the insets and the geometry's text rectangle.
    pub rect: EmuBox,
    /// The text's first [`EXCERPT_CHARS`] characters, runs of white space one space, the
    /// paragraphs set apart by ` ¶ `, `…` after a text cut short.
    pub excerpt: String,
    pub lines: usize,
    /// The lines the box holds whole.
    pub capacity: usize,
    /// How far the text runs past the bottom of its frame, in EMU.
    pub overflow: i64,
    /// The largest size a run states itself, in points; `None` where every size is
    /// inherited.
    pub authored_size: Option<f64>,
    /// The largest applied size, in points, before autofit.
    pub applied_size: f64,
    /// Where the largest applied size was stated, where no run states its size: the part
    /// of the inheritance chain, as "slide layout `title-content`'s placeholder".
    pub size_from: Option<String>,
    /// The largest size drawn, in points: the applied size at the autofit scale the deck
    /// records.
    pub autofit_size: f64,
    /// The largest size at which the text fits, in points, where it does not fit.
    pub fitting_size: Option<f64>,
    /// How the text fits its box.
    pub autofit: Autofit,
    pub fonts: Vec<FontUse>,
    /// The lines each paragraph takes, in order: one more than the steps between its
    /// baselines. A paragraph breaks into lines alone, so it takes as many in any box of the
    /// same width and paragraph properties.
    pub paragraph_lines: Vec<usize>,
}

/// One element of a slide's shape tree.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementRecord {
    /// Its place in the shape tree: indices into `p:spTree`'s children, then a group's.
    pub location: Vec<usize>,
    /// Where it was written; `None` for an element no source states.
    pub site: Option<ShapeSite>,
    pub kind: ElementKind,
    /// Its final frame on the slide.
    pub frame: Option<EmuBox>,
    /// Whether a `Box` or item props placed it; otherwise its `frame` or its placeholder did.
    pub laid_out: bool,
    /// `(type, idx)` of a placeholder.
    pub placeholder: Option<(String, Option<i64>)>,
    /// Whether it states its own frame rather than taking its placeholder's.
    pub own_frame: bool,
    pub text: Option<TextRecord>,
    /// The slide edges its frame reaches past, each with how far, in EMU.
    pub off_slide: Vec<(&'static str, i64)>,
    pub render_reasons: Vec<RenderReason>,
}

/// Two elements whose frames overlap where the review does not excuse it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlapRecord {
    /// The two elements, by their index in the slide's elements, the lower first.
    pub first: usize,
    pub second: usize,
    /// The width and height they share, in EMU.
    pub width: i64,
    pub height: i64,
}

/// One slide as the layout report reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideRecord {
    pub index: usize,
    pub key: String,
    pub layout: String,
    /// The slide's size, in EMU.
    pub size: (i64, i64),
    /// Every element, in drawing order.
    pub elements: Vec<ElementRecord>,
    pub overlaps: Vec<OverlapRecord>,
    pub fingerprint: Fingerprint,
}

impl SlideRecord {
    /// How many of its elements carry a render reason.
    pub fn to_render(&self) -> usize {
        self.elements
            .iter()
            .filter(|e| !e.render_reasons.is_empty())
            .count()
    }
}

/// A run of consecutive slides of one structure fingerprint.
#[derive(Debug, Clone, PartialEq)]
pub struct FingerprintRun {
    pub first: String,
    pub last: String,
    pub slides: usize,
    pub hash: u64,
    /// The run's slides' compositions, summed.
    pub composition: Composition,
}

fn kind(k: Kind) -> ElementKind {
    match k {
        Kind::Shape => ElementKind::Shape,
        Kind::Picture => ElementKind::Picture,
        Kind::Frame => ElementKind::Frame,
        Kind::Connector => ElementKind::Connector,
        Kind::Group => ElementKind::Group,
        Kind::Other => ElementKind::Other,
    }
}

/// The separator between two paragraphs in an excerpt.
const EXCERPT_PARAGRAPH_SEPARATOR: &str = " ¶ ";

/// The text's first characters, white space collapsed, its non-empty paragraphs set apart
/// by [`EXCERPT_PARAGRAPH_SEPARATOR`] and a line break read as a space.
fn excerpt(runs: &[inventory::Run]) -> String {
    let mut paragraphs: Vec<(usize, String)> = Vec::new();
    for run in runs {
        match paragraphs.last_mut() {
            Some((index, text)) if *index == run.paragraph => {
                if run.break_before {
                    text.push(' ');
                }
                text.push_str(&run.text);
            }
            _ => paragraphs.push((run.paragraph, run.text.clone())),
        }
    }
    let collapsed = paragraphs
        .iter()
        .map(|(_, text)| text.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(EXCERPT_PARAGRAPH_SEPARATOR);
    let mut chars = collapsed.chars();
    let head: String = chars.by_ref().take(EXCERPT_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn text_record(item: &Item<'_>, model: &DeckModel) -> Option<TextRecord> {
    let text = item.text.as_ref().filter(|t| t.visible())?;
    let visible: Vec<_> = text
        .runs
        .iter()
        .filter(|r| !r.text.trim().is_empty())
        .collect();
    let scale = text.font_scale.max(f64::EPSILON);
    let largest = |f: &dyn Fn(&super::inventory::Run) -> f64| {
        visible.iter().map(|r| f(r)).fold(0.0, f64::max)
    };
    let round = |pt: f64| (pt * 100.0).round() / 100.0;
    // Each paragraph steps between its baselines one time fewer than it has lines.
    let paragraphs = text.lines.saturating_sub(text.pitches.len());
    let paragraph_lines = (0..paragraphs)
        .map(|p| 1 + text.pitches.iter().filter(|(of, _, _)| *of == p).count())
        .collect();
    Some(TextRecord {
        paragraph_lines,
        rect: text.rect.into(),
        excerpt: excerpt(&text.runs),
        lines: text.lines,
        capacity: text.capacity,
        overflow: text.overflow,
        authored_size: visible
            .iter()
            .filter_map(|r| r.stated)
            .max()
            .map(|s| s as f64 / 100.0),
        applied_size: round(largest(&|r| r.size / scale)),
        size_from: visible
            .iter()
            .all(|r| r.stated.is_none())
            .then(|| {
                visible
                    .iter()
                    .copied()
                    .reduce(|a, b| if b.size > a.size { b } else { a })
                    .and_then(|r| r.size_from.clone())
            })
            .flatten(),
        autofit_size: round(largest(&|r| r.size)),
        fitting_size: text.fitting_size,
        autofit: text.autofit,
        fonts: text
            .fonts
            .iter()
            .map(|requested| FontUse {
                requested: requested.clone(),
                substitute: model
                    .layout
                    .substitutions
                    .iter()
                    .find(|s| &s.requested == requested)
                    .and_then(|s| s.used.clone()),
            })
            .collect(),
    })
}

fn reasons(slide: &Slide<'_>, at: usize, kept: bool) -> Vec<RenderReason> {
    let item = &slide.items[at];
    let mut out = Vec::new();
    match item.graphic {
        Some(CHART_URI | CHARTEX_URI) => out.push(RenderReason::Chart),
        Some(DIAGRAM_URI) => out.push(RenderReason::Smartart),
        _ => {}
    }
    if item.picture_effect {
        out.push(RenderReason::PictureEffect);
    }
    if item.rotated || item.flipped {
        out.push(RenderReason::Transform);
    }
    if kept {
        out.push(RenderReason::KeptWarning);
    }
    if let Some(text) = item.text.as_ref().filter(|t| t.visible())
        && behind(slide, at, text.rect).is_none()
    {
        out.push(RenderReason::BackgroundNotSolid);
    }
    out
}

/// `slide`'s record; `config_kept` are the items of `slide` that a finding the deck config
/// keeps concerns.
/// What every slide's record reads of the deck, made once per reading of it: the components
/// its library calls name and where each slide key first stands.
struct DeckRead<'b> {
    model: &'b DeckModel,
    names: CallNames<'b>,
    first: HashMap<&'b str, usize>,
}

impl<'b> DeckRead<'b> {
    fn of(built: &'b Built) -> Self {
        let mut first = HashMap::new();
        for (index, slide) in DeckModel::of(built).deck.slides.iter().enumerate() {
            first.entry(slide.key.as_str()).or_insert(index);
        }
        DeckRead {
            model: DeckModel::of(built),
            names: CallNames::of(built),
            first,
        }
    }
}

fn record(slide: &Slide<'_>, deck: &DeckRead<'_>, config_kept: &BTreeSet<usize>) -> SlideRecord {
    let pairs = overlapping(slide);
    let kept: BTreeSet<usize> = pairs
        .iter()
        .filter(|p| matches!(p.excused, Some(Excuse::Grouped | Excuse::Background)))
        .flat_map(|p| [p.first, p.second])
        .chain(config_kept.iter().copied())
        .collect();
    let elements = slide
        .items
        .iter()
        .enumerate()
        .map(|(at, item)| ElementRecord {
            location: item.location.clone(),
            site: item.site.cloned(),
            kind: kind(item.kind),
            frame: item.frame.map(EmuBox::from),
            laid_out: slide.laid_out.contains(&item.location),
            placeholder: item.placeholder.clone(),
            own_frame: item.own_frame,
            text: text_record(item, deck.model),
            off_slide: past_edges(slide, item),
            render_reasons: reasons(slide, at, kept.contains(&at)),
        })
        .collect();
    SlideRecord {
        index: deck.first.get(slide.key).copied().unwrap_or_default(),
        key: slide.key.to_string(),
        layout: slide.layout.to_string(),
        size: slide.size,
        elements,
        overlaps: pairs
            .iter()
            .filter(|p| p.excused.is_none())
            .map(|p| OverlapRecord {
                first: p.first,
                second: p.second,
                width: p.width,
                height: p.height,
            })
            .collect(),
        fingerprint: fingerprint_of(slide, &deck.names),
    }
}

/// Every slide of `built`, the deck built from `files` and laid out with `fonts`, as the
/// layout report reads it. An element at which a finding of the deck config's `review.kept`
/// was found carries [`RenderReason::KeptWarning`].
pub fn slide_records(
    built: &Built,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> Vec<SlideRecord> {
    slide_records_with(built, files, fonts, &mut DocumentFaces::default())
}

/// [`slide_records`] taking the deck's own faces (the fonts under `fonts/` and the embedded
/// ones) from `folder` where their content is unchanged: a caller that built `built`
/// through a [`Memo`](crate::Memo) hands it the faces that build parsed
/// ([`Memo::deck_faces`](crate::Memo::deck_faces)).
pub fn slide_records_with(
    built: &Built,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
) -> Vec<SlideRecord> {
    // A config that does not read is reported by the build, a plan by `check_plan`.
    let config = deck_config(files).unwrap_or_default();
    if config.review.kept.is_empty() {
        let deck = DeckRead::of(built);
        return inventory::slides(built, files, fonts, folder)
            .iter()
            .map(|s| record(s, &deck, &BTreeSet::new()))
            .collect();
    }
    let plan = read_plan(files).ok().flatten();
    // The rows a substituted family breaks its text by matter only to a kept `font-substituted`.
    let rows = config
        .review
        .kept
        .iter()
        .any(|k| k.code == Code::FontSubstituted);
    let (slides, asked) = inventory::read(
        built,
        files,
        fonts,
        rows,
        folder,
        None,
        &Checks::new(plan.as_ref(), &config),
        None,
    );
    records(&slides, &asked, built, &config, plan.as_ref())
}

/// The records of `slides`, read from `built`: what each slide's measuring asked for
/// (`asked`), `config` and `plan` give the findings whose elements carry
/// [`RenderReason::KeptWarning`] when `config` keeps them.
pub(super) fn records(
    slides: &[Slide<'_>],
    asked: &[Vec<FontSubstitution>],
    built: &Built,
    config: &DeckConfig,
    plan: Option<&PlanFile>,
) -> Vec<SlideRecord> {
    let deck = DeckRead::of(built);
    if config.review.kept.is_empty() {
        return slides
            .iter()
            .map(|s| record(s, &deck, &BTreeSet::new()))
            .collect();
    }
    let found = findings(slides, asked, built, config, plan);
    let kept = kept::elements(slides, &found, config);
    slides
        .iter()
        .enumerate()
        .map(|(s, slide)| {
            let at: BTreeSet<usize> = kept
                .range((s, 0)..(s + 1, 0))
                .map(|&(_, item)| item)
                .collect();
            record(slide, &deck, &at)
        })
        .collect()
}

/// The runs of two or more consecutive slides that share one structure fingerprint.
pub fn fingerprint_runs(slides: &[SlideRecord]) -> Vec<FingerprintRun> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < slides.len() {
        let hash = slides[start].fingerprint.hash;
        let mut end = start + 1;
        while end < slides.len() && slides[end].fingerprint.hash == hash {
            end += 1;
        }
        if end - start >= 2 {
            let mut composition = Composition::default();
            for s in &slides[start..end] {
                composition.add(&s.fingerprint.composition);
            }
            out.push(FingerprintRun {
                first: slides[start].key.clone(),
                last: slides[end - 1].key.clone(),
                slides: end - start,
                hash,
                composition,
            });
        }
        start = end;
    }
    out
}
