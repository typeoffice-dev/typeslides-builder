//! Ink: the strokes of a content part (`p:contentPart`), drawn into its
//! frame (SlideGlance 1's `ink.rs`).
//!
//! The rules are the ones PowerPoint's export shows
//! (`testing/corpus/decks/first-product/ink.pptx`, and SlideGlance 1's
//! `review-ink` use case):
//!
//! - **Placement.** The box around every point of the part's traces is
//!   stretched onto the frame, each axis on its own; an axis along which the
//!   points do not spread sits at the frame's near edge. The pen's size is
//!   not stretched with it (review-ink slide 1: the circle's points fill its
//!   frame exactly, and the highlighter, whose points lie on one line, is
//!   drawn along the frame's top edge).
//! - **Frame.** The frame's rotation turns the strokes; its `flipH` and
//!   `flipV` do not (probe slide 3).
//! - **Tip.** An `ellipse` tip is a round pen, never an ellipse. Its diameter is the brush's
//!   width where the stroke carries pressure (an `F` channel) or the part holds a highlighter
//!   (`maskPen`) stroke, and the larger of the brush's width and height otherwise
//!   (`testing/powerpoint-probes/ink-brushes`, `tipaxes`, `tipaxes-hl`, `tipaxes-t` and
//!   `tipaxes-f`: lines of a 0.1 by 0.5 cm and a 0.5 by 0.1 cm ellipse tip drew 0.5 cm wide
//!   alone or with a transparent pen beside them, 0.1 and 0.5 cm beside a highlighter, and
//!   0.175 and 0.875 cm at full pressure). A `rectangle` tip is an axis-aligned rectangle of
//!   the brush's width and height swept along the stroke (probe slide 4).
//! - **Curve.** A brush with `fitToCurve` is drawn along the chain of cubic Bezier segments
//!   PowerPoint fits to the stroke's points ([`curve`]), not along the polyline through them
//!   (`ink-brushes`, `fit` and `fit2`).
//! - **Group.** The pen keeps its size in a scaled group (probe slide 10).
//! - **Transparency** is the brush's `transparency` over 255, applied to the
//!   stroke as a whole, so a stroke crossing itself is no darker where it
//!   does (probe slide 5): each trace is one path painted once.
//! - **Highlighter** (`rasterOp` `maskPen`) is drawn at half opacity rather
//!   than multiplied (probe slide 6), and so is every other stroke of a part
//!   holding one, whatever their order; a stroke's own transparency still
//!   applies below that (`testing/powerpoint-probes/ink-brushes`: a black pen
//!   beside a highlighter drew at alpha 128, beside a pen of transparency 200
//!   at 255).
//! - **Ink effects.** The pencil draws at the share of a plain stroke's coverage its texture
//!   leaves; PowerPoint 16.114 for Mac draws the other effects (galaxy, gold and the rest) as
//!   plain strokes in the brush's colour and drops them when it saves, and so are they drawn
//!   here (`testing/powerpoint-probes/ink-brushes`).
//! - **Pressure** scales the tip by `0.25 + 1.5 p` for the `F` channel's
//!   fraction `p` of its range, unless the brush has `ignorePressure` (probe
//!   slide 7).
//!
//! PowerPoint draws a content part written as `p14:contentPart`, or related
//! by the `inkXml` relationship type (`RelKind::InkXml`), as nothing
//! (`testing/corpus/decks/first-product/ink-p14-element.pptx`, and
//! `testing/powerpoint-probes/ink-relationship`: the same part drew 1785
//! pixels related as custom XML and none related by `inkXml`); neither is
//! drawn here.

use std::collections::{BTreeMap, HashSet};

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    DrawError, Fill, FillRule, Group, Item, LineCap, LineJoin, NodeKey, Paint, PathBuilder,
    PathItem, Point, Stroke,
};
use typecore_model::ink::{
    InkBrush, InkEffect, InkPoint, InkRasterOp, InkTip, InkTrace, TimedTrace, read_inkml,
    read_timed_inkml,
};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_ooxml::value::Emu;
use typeslides_model::deck::{Deck, INK_ACTION_RELATIONSHIP};
use typeslides_model::schema::p;

use crate::slide::walker::Walker;
use crate::slide::{Place, Renderer, SlidePart};
use typecore_render::error::RenderError;
use typecore_render::transform::Frame;

mod curve;

/// EMU per pixel at 96 dpi.
const EMU_PER_PX: f64 = 9525.0;

/// The most points one ink element draws. A part holding more is drawn from
/// every k-th point (the first and last of each trace always) with k the
/// smallest stride that fits. Forty thousand points across a frame is finer
/// than its pixels.
pub(crate) const MAX_RENDERED_POINTS: usize = 40_000;

/// The most traces one ink element draws; later ones are left out. A page
/// of handwriting is a few hundred.
pub(crate) const MAX_RENDERED_TRACES: usize = 20_000;

/// The widest a pen's tip is drawn, in pixels: the widest slide PowerPoint
/// makes (56 in at 96 dpi).
const MAX_TIP_PX: f64 = 5_376.0;

/// The InkML text one slide may read, whatever number of content parts name
/// however large a file: every part may name the same one.
pub(crate) const SLIDE_INK_BYTES: usize = 64 * 1024 * 1024;

/// The trace points one slide may read, 32 bytes a point: sixteen megabytes
/// at most, released when the part is drawn.
pub const SLIDE_INK_POINTS: usize = 500_000;

/// The samples of fitted curves ([`curve`]) one slide may draw in all, whatever number of parts
/// and traces hold them: each part draws within [`MAX_RENDERED_POINTS`] of what is left.
pub(crate) const SLIDE_INK_SAMPLES: usize = 4 * MAX_RENDERED_POINTS;

/// What the ink of one slide may still cost to read and to draw.
#[derive(Clone, Copy, Debug)]
pub struct InkBudget {
    pub(crate) bytes: usize,
    pub(crate) points: usize,
    /// The samples of fitted curves the slide's parts may still draw.
    pub(crate) samples: usize,
}

impl InkBudget {
    /// What the ink of a whole slide may cost.
    pub const FULL: Self = Self {
        bytes: SLIDE_INK_BYTES,
        points: SLIDE_INK_POINTS,
        samples: SLIDE_INK_SAMPLES,
    };

    /// Whether nothing more is read: the slide's text or its points are used up.
    #[must_use]
    pub fn is_spent(&self) -> bool {
        self.bytes == 0 || self.points == 0
    }

    /// The strokes of the InkML file `bytes`, read within what is left and
    /// taken off it: the text read and the points kept.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Vec<InkTrace> {
        self.read_with(bytes, read_inkml, |trace| trace)
    }

    /// The strokes of the InkML file `bytes` with the times of their points
    /// ([`read_timed_inkml`]), read within what is left and taken off it.
    pub fn read_timed(&mut self, bytes: &[u8]) -> Vec<(usize, TimedTrace)> {
        self.read_with(bytes, read_timed_inkml, |(_, timed)| &timed.trace)
    }

    fn read_with<T>(
        &mut self,
        bytes: &[u8],
        read: fn(&[u8], usize) -> Vec<T>,
        trace: fn(&T) -> &InkTrace,
    ) -> Vec<T> {
        if self.is_spent() {
            return Vec::new();
        }
        let text = &bytes[..bytes.len().min(self.bytes)];
        let traces = read(text, self.points);
        self.bytes -= text.len();
        self.points = self
            .points
            .saturating_sub(traces.iter().map(|t| trace(t).points.len()).sum());
        traces
    }
}

/// How far past a trace's box a canvas's box reaches for it, in EMU: 3.3 pt and 0.68 of its
/// pen's width, fitted to PowerPoint 16.114's canvases holding one ink alone, whose strokes
/// landed as though the box reached that far past the ink on each side for pens of 0.05,
/// 0.2 and 0.5 cm, frames of 140 to 560 pt and points spanning 4 to 16 cm, within 1.5 px
/// (TypeCORE's `testing/powerpoint-probes/undrawn-parts`, `canvas-ink-alone`).
const CANVAS_MARGIN_EMU: f64 = 3.3 * 12_700.0;
const CANVAS_MARGIN_PER_PEN: f64 = 0.68;

/// The box around points, in the units they are stated in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Extent {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl Extent {
    /// The box around `points`; `None` for no point.
    fn of<'p>(points: impl IntoIterator<Item = &'p InkPoint>) -> Option<Self> {
        points
            .into_iter()
            .map(|p| Self {
                min_x: p.x,
                min_y: p.y,
                max_x: p.x,
                max_y: p.y,
            })
            .reduce(Self::joined)
    }

    /// The box around both.
    fn joined(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

/// What a canvas's box needs of one trace: the box around its points and how far past them the
/// canvas's reaches for its pen, in EMU.
#[derive(Clone, Copy, Debug)]
struct TraceBox {
    points: Extent,
    margin: f64,
}

/// The ink the locked canvases of one slide count in their boxes: every InkML file read
/// once, by its path, within one [`InkBudget`] for the slide's canvases together. A part naming
/// a file read before looks at the box of each of its traces again, each taken off the budget
/// as a point is.
///
/// Memory: a box for each trace of the files the canvases name, at most [`SLIDE_INK_POINTS`]
/// in all, released with the slide's frame drawings.
pub(crate) struct CanvasInk {
    pub(crate) budget: InkBudget,
    read: BTreeMap<String, Vec<TraceBox>>,
    /// The files read so far.
    pub(crate) parses: usize,
}

impl Default for CanvasInk {
    fn default() -> Self {
        Self {
            budget: InkBudget::FULL,
            read: BTreeMap::new(),
            parses: 0,
        }
    }
}

impl CanvasInk {
    /// The box, left, top, right and bottom, a locked canvas counts for an ink content part
    /// that draws the file at `path` in the frame `x`, `y`, `w` by `h` EMU: each trace's points
    /// as the part draws them in its frame, grown by [`CANVAS_MARGIN_EMU`] and
    /// [`CANVAS_MARGIN_PER_PEN`] of its pen's width. The file is read from what `load` gives the
    /// first time its path is asked for. `None` for a file with no point, and once the slide's
    /// canvases have looked at all the budget holds.
    pub(crate) fn part_box<B: AsRef<[u8]>>(
        &mut self,
        path: &str,
        load: impl FnOnce() -> Option<B>,
        frame: (f64, f64, f64, f64),
    ) -> Option<(f64, f64, f64, f64)> {
        if let Some(traces) = self.read.get(path) {
            self.budget.points = self.budget.points.checked_sub(traces.len())?;
            return canvas_box(traces, frame);
        }
        if self.budget.is_spent() {
            return None;
        }
        self.parses += 1;
        let traces = load()
            .map(|bytes| self.budget.read(bytes.as_ref()))
            .unwrap_or_default();
        let boxes: Vec<TraceBox> = traces
            .iter()
            .filter_map(|trace| {
                Some(TraceBox {
                    points: Extent::of(&trace.points)?,
                    margin: CANVAS_MARGIN_EMU + CANVAS_MARGIN_PER_PEN * trace.brush.width.max(0.0),
                })
            })
            .collect();
        let found = canvas_box(&boxes, frame);
        self.read.insert(path.to_owned(), boxes);
        found
    }
}

/// The box, left, top, right and bottom, around `traces` drawn in the frame `x`, `y`, `w` by
/// `h` EMU, each grown by its margin; `None` for no trace.
fn canvas_box(
    traces: &[TraceBox],
    (x, y, w, h): (f64, f64, f64, f64),
) -> Option<(f64, f64, f64, f64)> {
    let all = traces.iter().map(|t| t.points).reduce(Extent::joined)?;
    // The map lays the points onto a frame `w` by `h`, here in EMU.
    let map = Mapping::over(all, w, h);
    let found = traces
        .iter()
        .map(|t| {
            let near = map.placed(t.points.min_x, t.points.min_y);
            let far = map.placed(t.points.max_x, t.points.max_y);
            // A frame of a negative size turns the points' box around.
            Extent {
                min_x: x + near.0.min(far.0) - t.margin,
                min_y: y + near.1.min(far.1) - t.margin,
                max_x: x + near.0.max(far.0) + t.margin,
                max_y: y + near.1.max(far.1) + t.margin,
            }
        })
        .reduce(Extent::joined)?;
    let found = (found.min_x, found.min_y, found.max_x, found.max_y);
    [found.0, found.1, found.2, found.3]
        .iter()
        .all(|side| side.is_finite())
        .then_some(found)
}

/// The content part `part_el` of `part`, drawn; `None` for a hidden one,
/// one with no frame, or one whose file holds no stroke.
pub(crate) fn draw<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    part_el: &'a p::ContentPart,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let c_nv_pr = part_el
        .nv_content_part_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_pr.as_deref());
    if c_nv_pr.and_then(|c| c.hidden).unwrap_or(false) {
        return Ok(None);
    }
    let Some(xfrm) = part_el.xfrm.as_deref() else {
        return Ok(None);
    };
    let Some(bytes) = part_el
        .r_id
        .as_deref()
        .and_then(|id| part.rels.iter().find(|rel| rel.id == id))
        // A recording's strokes (an ink action file) are drawn whole as the content part's
        // ink (playback.md 「녹음한 잉크」).
        .filter(|rel| rel.kind == RelKind::Ink || rel.kind == INK_ACTION_RELATIONSHIP)
        .and_then(|rel| match &rel.target {
            // Nothing is loaded that will not be read.
            RelTarget::Asset(path) if !walker.ink.get().is_spent() => r.resources.file(path),
            _ => None,
        })
    else {
        return Ok(None);
    };
    let mut budget = walker.ink.get();
    let traces = budget.read(&bytes);
    // The flips are not applied to ink.
    let frame = Frame {
        flip_h: false,
        flip_v: false,
        ..Frame::of(xfrm)
    };
    let items = strokes_within(
        &traces,
        frame.w,
        frame.h,
        place.stroke_scale,
        &mut budget.samples,
    );
    walker.ink.set(budget);
    let Some(items) = items? else {
        return Ok(None);
    };
    let mut group = Group::new(items);
    group.transform = frame.affine();
    group.key = Some(NodeKey::new(key)?);
    Ok(Some(Item::Group(group)))
}

/// The strokes of `traces` in a `w` by `h` frame; `None` for traces holding no point.
/// `correction` is the inverse of the enclosing groups' scale: the pen keeps its size in a scaled
/// group.
///
/// The curves of fitted traces are drawn within `samples` (the slide's budget left, taken from
/// as they are drawn) and [`MAX_RENDERED_POINTS`] for the part: the points every trace is drawn
/// from are thinned to the part's budget first, then each fitted trace draws at most its share of
/// the samples, in proportion to the points it keeps.
pub(crate) fn strokes_within(
    traces: &[InkTrace],
    w: f64,
    h: f64,
    correction: f64,
    samples: &mut usize,
) -> Result<Option<Vec<Item>>, DrawError> {
    let Some(rule) = PartRule::of(traces, (w, h), correction, *samples) else {
        return Ok(None);
    };
    let items = rule.whole(traces, samples)?;
    Ok(Some(items.into_iter().flatten().collect()))
}

/// How a part draws each of its strokes, read off all of them: where the points land in the
/// frame, how they are thinned and faded, and the samples its fitted curves share.
#[derive(Clone, Debug, PartialEq)]
struct PartRule {
    map: Mapping,
    correction: f64,
    stride: usize,
    /// A part holding a highlighter stroke is drawn at half opacity as a whole: every stroke in
    /// it, the highlighter's and the pen's alike.
    highlighted: bool,
    samples: usize,
    /// The points the part's fitted strokes keep, in proportion to which they share the samples.
    fitted: usize,
}

impl PartRule {
    /// The rule of the part of `traces` in a `w` by `h` frame, its fitted curves drawn within
    /// `samples`; `None` for traces holding no point.
    fn of(
        traces: &[InkTrace],
        (w, h): (f64, f64),
        correction: f64,
        samples: usize,
    ) -> Option<Self> {
        let map = Mapping::of(traces, w, h)?;
        let traces = &traces[..traces.len().min(MAX_RENDERED_TRACES)];
        let total: usize = traces.iter().map(|t| t.points.len()).sum();
        let stride = total.div_ceil(MAX_RENDERED_POINTS).max(1);
        Some(Self {
            map,
            correction: if correction.is_finite() && correction > 0.0 {
                correction
            } else {
                1.0
            },
            stride,
            highlighted: traces
                .iter()
                .any(|t| t.brush.raster_op == InkRasterOp::MaskPen),
            samples: MAX_RENDERED_POINTS.min(samples),
            fitted: traces
                .iter()
                .filter(|t| t.brush.fit_to_curve)
                .map(|t| kept_points(t.points.len(), stride))
                .sum(),
        })
    }

    /// The strokes of `traces`, which the rule was read off, in their order: the samples of
    /// their fitted curves taken from `samples`. `None` in the place of one with no point or
    /// with a pen of no size.
    fn whole(
        &self,
        traces: &[InkTrace],
        samples: &mut usize,
    ) -> Result<Vec<Option<Item>>, DrawError> {
        traces
            .iter()
            .take(MAX_RENDERED_TRACES)
            .map(|trace| {
                let mut used = 0;
                let item = self.item(&trace.brush, &trace.points, &mut used)?;
                *samples = samples.saturating_sub(used);
                Ok(item)
            })
            .collect()
    }

    /// The stroke of `brush` through `points`; the samples of its fitted curve are added to
    /// `used`. `None` for no point and for a pen with no size.
    fn item(
        &self,
        brush: &InkBrush,
        points: &[InkPoint],
        used: &mut usize,
    ) -> Result<Option<Item>, DrawError> {
        let share =
            (self.samples * kept_points(points.len(), self.stride)).div_ceil(self.fitted.max(1));
        trace_item(
            (brush, points),
            &self.map,
            self.correction,
            (self.stride, self.highlighted),
            (share, used),
        )
    }
}

/// The strokes of a content part in the slide's own shape tree, each drawn up to a point of its
/// own: a stroke under way stands, thinned and faded, where the finished one stands in the whole
/// part (playback.md 「녹음한 잉크」).
///
/// Memory: the strokes' points, which whoever reads them bounds ([`InkBudget`]). The samples of
/// their fitted curves are bounded by the same budget: a stroke draws at most the share it had
/// of them when the part was made, however often it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PartStrokes {
    strokes: Vec<InkTrace>,
    rule: PartRule,
}

impl PartStrokes {
    /// The strokes `traces` of the content part `part`, their fitted curves drawn within the
    /// samples `budget` has left; `None` for a part with no frame and for traces holding no
    /// point.
    #[must_use]
    pub fn new(part: &p::ContentPart, traces: Vec<InkTrace>, budget: &InkBudget) -> Option<Self> {
        let frame = Frame::of(part.xfrm.as_deref()?);
        let rule = PartRule::of(&traces, (frame.w, frame.h), 1.0, budget.samples)?;
        Some(Self {
            strokes: traces,
            rule,
        })
    }

    /// How many points each stroke has, in the order the part draws them.
    pub fn points(&self) -> impl Iterator<Item = usize> + '_ {
        self.strokes
            .iter()
            .take(MAX_RENDERED_TRACES)
            .map(|t| t.points.len())
    }

    /// Every stroke drawn whole, in the order the part draws them, in the frame's pixels: the
    /// samples of their fitted curves taken off `budget`. `None` in the place of one with a pen
    /// of no size.
    ///
    /// # Errors
    ///
    /// [`DrawError`] when an outline a stroke makes is refused.
    pub fn whole(&self, budget: &mut InkBudget) -> Result<Vec<Option<Item>>, DrawError> {
        self.rule.whole(&self.strokes, &mut budget.samples)
    }

    /// The stroke at `index` drawn up to its first `points` points, in the frame's pixels;
    /// `None` for no point and for a pen with no size.
    ///
    /// # Errors
    ///
    /// [`DrawError`] when an outline the stroke makes is refused.
    pub fn drawn(&self, index: usize, points: usize) -> Result<Option<Item>, DrawError> {
        let Some(stroke) = self.strokes.get(index) else {
            return Ok(None);
        };
        let points = &stroke.points[..points.min(stroke.points.len())];
        self.rule.item(&stroke.brush, points, &mut 0)
    }
}

/// How many of `n` points a stride keeps: every `stride`-th and the last.
fn kept_points(n: usize, stride: usize) -> usize {
    match n {
        0 => 0,
        _ => (n - 1) / stride + 1 + usize::from(!(n - 1).is_multiple_of(stride)),
    }
}

/// One content part of a slide's own shape tree, its strokes placed on the slide.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedInk {
    /// The deck path of the InkML file the part names.
    pub asset: String,
    /// The part's place among the shape tree's children.
    pub index: usize,
    /// The part's traces, their points where the part draws them on the slide, in EMU; the
    /// brushes as the file states them.
    pub traces: Vec<InkTrace>,
}

/// The content parts of the slide at `index` of `deck` that stand in its own shape tree,
/// shown and turned by no rotation, each with its strokes placed as [`draw`] places them: the
/// box around their points stretched onto the part's frame. A part in a group, hidden or
/// turned is left out, and so is one whose file holds no point. The slide's InkML is read
/// within one slide's budget, as for drawing it.
pub fn slide_inks(deck: &Deck, index: usize) -> Vec<PlacedInk> {
    let Some(slide) = deck.slides.get(index) else {
        return Vec::new();
    };
    let Some(tree) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return Vec::new();
    };
    let mut budget = InkBudget::FULL;
    let mut out = Vec::new();
    for (i, child) in tree.choice.iter().enumerate() {
        let p::GroupShapeChoiceChoice::ContentPart(part) = child else {
            continue;
        };
        if budget.is_spent() {
            break;
        }
        let hidden = part
            .nv_content_part_pr
            .as_deref()
            .and_then(|nv| nv.c_nv_pr.as_deref())
            .and_then(|c| c.hidden)
            .unwrap_or(false);
        let Some(xfrm) = part.xfrm.as_deref() else {
            continue;
        };
        if hidden || xfrm.rot.is_some_and(|r| r.0 != 0) {
            continue;
        }
        let Some(asset) = part
            .r_id
            .as_deref()
            .and_then(|id| slide.rels.iter().find(|rel| rel.id == id))
            .filter(|rel| rel.kind == RelKind::Ink)
            .and_then(|rel| match &rel.target {
                RelTarget::Asset(path) => Some(path.clone()),
                _ => None,
            })
        else {
            continue;
        };
        let Ok(bytes) = deck.assets.load(&asset) else {
            continue;
        };
        let traces = budget.read(&bytes);
        let off = xfrm.off.as_deref();
        let ext = xfrm.ext.as_deref();
        let emu = |v: Option<Emu>| v.map_or(0.0, |e| e.0 as f64);
        let (x, y) = (emu(off.and_then(|o| o.x)), emu(off.and_then(|o| o.y)));
        let (w, h) = (emu(ext.and_then(|e| e.cx)), emu(ext.and_then(|e| e.cy)));
        let Some(map) = Mapping::of(&traces, w, h) else {
            continue;
        };
        let traces = traces
            .into_iter()
            .map(|t| InkTrace {
                points: t
                    .points
                    .iter()
                    .map(|p| {
                        let (px, py) = map.at(p);
                        InkPoint {
                            x: x + px,
                            y: y + py,
                            pressure: p.pressure,
                        }
                    })
                    .collect(),
                at: t.at,
                brush: t.brush,
            })
            .collect();
        out.push(PlacedInk {
            asset,
            index: i,
            traces,
        });
    }
    out
}

/// The deck path of the InkML file every ink content part of the slide at `index` of `deck`
/// names, in the order its shape tree holds them: the parts inside groups, hidden ones and
/// turned ones included, each once. A part that names no ink file is left out. What a
/// deletion of the slide's ink takes out; nothing is read but the slide's own tree.
#[must_use]
pub fn slide_ink_assets(deck: &Deck, index: usize) -> Vec<String> {
    let Some(slide) = deck.slides.get(index) else {
        return Vec::new();
    };
    let Some(tree) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    ink_assets_in(&tree.choice, &slide.rels, &mut HashSet::new(), &mut out);
    out
}

/// [`slide_ink_assets`] of the shape tree children `children`, whose relationships are `rels`,
/// added to `out` in tree order but for those `seen` before.
fn ink_assets_in<'r>(
    children: &[p::GroupShapeChoiceChoice],
    rels: &'r [Relationship],
    seen: &mut HashSet<&'r str>,
    out: &mut Vec<String>,
) {
    for child in children {
        match child {
            p::GroupShapeChoiceChoice::GrpSp(g) => ink_assets_in(&g.choice, rels, seen, out),
            p::GroupShapeChoiceChoice::ContentPart(part) => {
                let asset = part
                    .r_id
                    .as_deref()
                    .and_then(|id| rels.iter().find(|rel| rel.id == id))
                    .filter(|rel| rel.kind == RelKind::Ink)
                    .and_then(|rel| match &rel.target {
                        RelTarget::Asset(path) => Some(path.as_str()),
                        _ => None,
                    });
                out.extend(asset.filter(|a| seen.insert(a)).map(str::to_owned));
            }
            _ => {}
        }
    }
}

/// From a point in EMU to the frame's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mapping {
    min_x: f64,
    min_y: f64,
    scale_x: f64,
    scale_y: f64,
}

impl Mapping {
    /// The map stretching the box around every point of `traces` onto a `w`
    /// by `h` frame; `None` for no point.
    fn of(traces: &[InkTrace], w: f64, h: f64) -> Option<Self> {
        let points = Extent::of(traces.iter().flat_map(|t| &t.points))?;
        Some(Self::over(points, w, h))
    }

    /// The map stretching the box `points` onto a `w` by `h` frame.
    fn over(points: Extent, w: f64, h: f64) -> Self {
        let scale = |span: f64, size: f64| {
            let scale = size / span;
            if span > 0.0 && span.is_finite() && scale.is_finite() {
                scale
            } else {
                0.0
            }
        };
        Self {
            min_x: points.min_x,
            min_y: points.min_y,
            scale_x: scale(points.max_x - points.min_x, w),
            scale_y: scale(points.max_y - points.min_y, h),
        }
    }

    fn at(&self, p: &InkPoint) -> (f64, f64) {
        self.placed(p.x, p.y)
    }

    fn placed(&self, x: f64, y: f64) -> (f64, f64) {
        let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
        (
            finite((x - self.min_x) * self.scale_x),
            finite((y - self.min_y) * self.scale_y),
        )
    }
}

/// How much of a plain stroke's coverage PowerPoint 16.114's pencil texture leaves, as one
/// alpha over the stroke: the pencil's speckled stroke summed 0.279 of the alpha of the same
/// stroke drawn plain (`testing/powerpoint-probes/ink-brushes`, the part's own picture). The
/// specks themselves are not drawn: their size, count and intensity follow the nib size,
/// pressure and tilt, but their grain is a random stamp of a texture that cannot be
/// reproduced bit for bit.
const PENCIL_COVERAGE: f64 = 0.279;

/// The tip's scale at a pressure fraction.
pub(crate) fn pressure_scale(pressure: f64) -> f64 {
    if pressure.is_nan() {
        return 1.0;
    }
    0.25 + 1.5 * pressure.clamp(0.0, 1.0)
}

/// How much the tip of `brush` is scaled at a point of `pressure`.
fn tip_scale(brush: &InkBrush, pressure: Option<f64>) -> f64 {
    if brush.ignore_pressure {
        return 1.0;
    }
    pressure.map_or(1.0, pressure_scale)
}

/// The points a `fitToCurve` stroke of `brush` through `points` is drawn along: the curve fitted
/// to the points `stride` keeps, as at most `share` samples with the tip scale at each. A stroke
/// the fit leaves alone (fewer than two distinct points, or no share) keeps the points. The
/// samples drawn are added to `used`.
fn fitted_points(
    (brush, points): (&InkBrush, &[InkPoint]),
    map: &Mapping,
    correction: f64,
    stride: usize,
    (share, used): (usize, &mut usize),
) -> Vec<((f64, f64), f64)> {
    let last = points.len().saturating_sub(1);
    let raw: Vec<(f64, f64, Option<f64>)> = points
        .iter()
        .enumerate()
        .filter(|(index, _)| index % stride == 0 || *index == last)
        .map(|(_, p)| {
            let (x, y) = map.at(p);
            (x, y, p.pressure)
        })
        .collect();
    let fit = if share == 0 {
        None
    } else {
        curve::fit(&raw, curve::FIT_DENSITY / correction, share)
    };
    let Some(curve::Fit { samples, .. }) = fit else {
        return raw
            .iter()
            .map(|&(x, y, p)| ((x, y), tip_scale(brush, p)))
            .collect();
    };
    *used += samples.len();
    samples
        .iter()
        .map(|s| ((s.x, s.y), tip_scale(brush, s.pressure)))
        .collect()
}

/// One stroke of `brush` through `points`, in frame pixels: a stroked line for a round pen of
/// one size, else the shape its tip sweeps, filled.
fn trace_item(
    (brush, points): (&InkBrush, &[InkPoint]),
    map: &Mapping,
    correction: f64,
    (stride, highlighted): (usize, bool),
    fit: (usize, &mut usize),
) -> Result<Option<Item>, DrawError> {
    let [red, green, blue] = brush.color;
    let mut opacity = 1.0 - f64::from(brush.transparency) / 255.0;
    if highlighted {
        opacity = opacity.min(0.5);
    }
    if brush.effect == Some(InkEffect::Pencil) {
        opacity *= PENCIL_COVERAGE;
    }
    let color = ResolvedColor::new(Rgb::new(red, green, blue), opacity.clamp(0.0, 1.0));
    let has_pressure = points.iter().any(|p| p.pressure.is_some());
    // A round tip is a circle: of the width where the builder reads a pressure or draws a
    // highlighter part, else of the larger side.
    let round_side = if highlighted || has_pressure {
        brush.width
    } else {
        brush.width.max(brush.height)
    };
    let tip_w = (((if brush.tip == InkTip::Ellipse {
        round_side
    } else {
        brush.width
    }) / EMU_PER_PX)
        .max(0.0)
        * correction)
        .min(MAX_TIP_PX);
    let tip_h = match brush.tip {
        InkTip::Ellipse => tip_w,
        InkTip::Rectangle => ((brush.height / EMU_PER_PX).max(0.0) * correction).min(MAX_TIP_PX),
    };
    if !(tip_w > 0.0 && tip_h > 0.0) {
        return Ok(None);
    }
    let points: Vec<((f64, f64), f64)> = if brush.fit_to_curve {
        fitted_points((brush, points), map, correction, stride, fit)
    } else {
        let last = points.len().saturating_sub(1);
        points
            .iter()
            .enumerate()
            .filter(|(index, _)| index % stride == 0 || *index == last)
            .map(|(_, p)| (map.at(p), tip_scale(brush, p.pressure)))
            .collect()
    };
    let Some(&((x0, y0), _)) = points.first() else {
        return Ok(None);
    };
    let uniform = points.iter().all(|(_, s)| (*s - 1.0).abs() < 1e-9);
    if brush.tip == InkTip::Ellipse && uniform {
        let mut b = PathBuilder::new();
        b.move_to(x0, y0);
        if points.len() == 1 {
            // A single sample is a dot: a zero-length segment with round caps
            // draws the tip.
            b.line_to(x0, y0);
        }
        for &((x, y), _) in &points[1..] {
            b.line_to(x, y);
        }
        let mut stroke = Stroke::new(Paint::Solid(color), tip_w)?;
        stroke.cap = LineCap::Round;
        stroke.join = LineJoin::Round;
        return Ok(Some(Item::Path(PathItem::stroked(b.finish()?, stroke))));
    }
    let mut b = PathBuilder::new();
    for (index, &((px, py), scale)) in points.iter().enumerate() {
        let half = (tip_w * scale / 2.0, tip_h * scale / 2.0);
        tip_path(&mut b, brush.tip, (px, py), half);
        if let Some(&((nx, ny), next_scale)) = points.get(index + 1) {
            sweep_path(
                &mut b,
                brush.tip,
                (px, py, half.0, half.1),
                (nx, ny, tip_w * next_scale / 2.0, tip_h * next_scale / 2.0),
            );
        }
    }
    let Ok(path) = b.finish() else {
        return Ok(None);
    };
    Ok(Some(Item::Path(PathItem::filled(
        path,
        Fill {
            paint: Paint::Solid(color),
            rule: FillRule::NonZero,
        },
    ))))
}

/// The tip at one point, centred on `centre`: an ellipse or a rectangle with
/// `half` axes, wound with a negative shoelace area in the y-down frame.
fn tip_path(b: &mut PathBuilder, tip: InkTip, (cx, cy): (f64, f64), (hw, hh): (f64, f64)) {
    if !(hw > 0.0 && hh > 0.0) {
        return;
    }
    match tip {
        InkTip::Ellipse => {
            b.move_to(cx - hw, cy)
                .arc_to((hw, hh), 0.0, true, false, Point::new(cx + hw, cy))
                .arc_to((hw, hh), 0.0, true, false, Point::new(cx - hw, cy))
                .close();
        }
        InkTip::Rectangle => {
            b.move_to(cx - hw, cy - hh)
                .line_to(cx - hw, cy + hh)
                .line_to(cx + hw, cy + hh)
                .line_to(cx + hw, cy - hh)
                .close();
        }
    }
}

/// A pen at one point: its centre and the half-axes of its tip.
type Pen = (f64, f64, f64, f64);

/// The quadrilateral joining the tip at two consecutive points along the
/// sides the stroke sweeps: with the two tips, the swept shape.
fn sweep_path(b: &mut PathBuilder, tip: InkTip, from: Pen, to: Pen) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx.abs() < 1e-12 && dy.abs() < 1e-12 {
        return;
    }
    // The tip's support points on either side of the direction of travel.
    let side = |pen: Pen, sign: f64| -> (f64, f64) {
        let (cx, cy, hw, hh) = pen;
        let (nx, ny) = (-dy * sign, dx * sign);
        match tip {
            InkTip::Ellipse => {
                let len = (hw * hw * nx * nx + hh * hh * ny * ny).sqrt();
                if len > 0.0 && len.is_finite() {
                    (cx + hw * hw * nx / len, cy + hh * hh * ny / len)
                } else {
                    (cx, cy)
                }
            }
            InkTip::Rectangle => (cx + hw * nx.signum(), cy + hh * ny.signum()),
        }
    };
    let quad = [
        side(from, 1.0),
        side(to, 1.0),
        side(to, -1.0),
        side(from, -1.0),
    ];
    // Every piece is wound the same way (negative shoelace area in the
    // y-down frame, as the tips are), so under `nonzero` they union.
    let area: f64 = (0..4)
        .map(|i| {
            let (this, next) = (quad[i], quad[(i + 1) % 4]);
            this.0 * next.1 - next.0 * this.1
        })
        .sum();
    let [first, second, third, fourth] = if area > 0.0 {
        [quad[3], quad[2], quad[1], quad[0]]
    } else {
        quad
    };
    if [first, second, third, fourth]
        .iter()
        .any(|(x, y)| !x.is_finite() || !y.is_finite())
    {
        return;
    }
    b.move_to(first.0, first.1)
        .line_to(second.0, second.1)
        .line_to(third.0, third.1)
        .line_to(fourth.0, fourth.1)
        .close();
}

#[cfg(test)]
mod tests;
