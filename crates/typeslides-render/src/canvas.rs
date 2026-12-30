//! A graphic frame showing a locked canvas (`lc:lockedCanvas`) draws the canvas's shapes:
//! DrawingML shapes in a group whose elements mirror the presentation ones.
//!
//! PowerPoint draws a locked canvas as a picture of it: it draws the box around the canvas's
//! own elements at their own size, with [`MARGIN_EMU`] more on its right and bottom, as a
//! 300 dpi picture, and stretches that picture over the frame, whatever the canvas group's
//! transform states. Everything in the canvas scales with the frame, its text included: a
//! 216 by 108 pt canvas drawn across a 432 by 216 pt frame shows its 24 pt text at 48 pt. Its
//! saved PDF holds one image per canvas, 904 by 454 px for that canvas whatever the frame
//! (`testing/powerpoint-probes/locked-canvas`; `frames-and-pictures`, `frame-locked-canvas*`).
//! So each element becomes the presentation element it mirrors, inside a group whose child
//! space and own box are that box at its size, and the drawn group is stretched over the
//! frame. The box is the elements' unturned frames; a turned element was not measured. The
//! renderer draws the stretched elements as vectors, not through a 300 dpi raster.
//!
//! A text shape in the shape's rectangle (`a:useSpRect`) enlarges that box past the shape by its
//! text's region: the text as laid out in the shape's rectangle (alignment, anchor and insets
//! applied), grown by [`PAD_LEFT`] and [`PAD_RIGHT`] of its size left and right, [`PAD_TOP`]
//! above its first line and [`PAD_BOTTOM`] below its last, where the region passes the box of
//! the elements. A 24 pt left aligned text with insets 0 passes the shape's left by 62 px at
//! 300 dpi, with `lIns` 7.2 pt by 33 px, with 14.4 pt by 4 px and with 28.8 pt by none
//! (`testing/powerpoint-probes/canvas-text-box`, whose readings the tests compare). The words
//! are laid out when the canvas is drawn, since the box of the elements alone is found before
//! any text is laid out; only the canvases holding such a shape lay out anything extra.
//!
//! An ink content part (`a14:contentPart`) draws its strokes in its frame and counts in that
//! box by its strokes, each trace's points grown by 3.3 pt and 0.68 of its pen's width
//! ([`ink::CanvasInk::part_box`]): PowerPoint 16.114 drew a canvas's ink and moved its rectangle by it,
//! the box reaching past the ink's frame by that much (`testing/powerpoint-probes/
//! undrawn-parts`, `same-gvml-ink`, `canvas-box`, `canvas-ink-alone`). That growth was read
//! with the picture's margin in it, so on the right and at the bottom the ink counts the growth
//! less the margin, which the box then gains once.
//!
//! The elements become presentation elements through `typeslides_model::canvas`, which
//! also gives a text shape on a rectangle of its own (`a:txSp` with `a:xfrm`) a shape of its
//! own on that rectangle.

use std::cell::RefCell;

use typecore_draw::{Affine, Item};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::{a, a14};
use typecore_ooxml::value::Emu;
use typecore_text::drawn::DrawnBody;
use typeslides_model::element::presentation;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_text::applied::shape_text_body;

use crate::frame_shapes::FrameShapes;
use crate::ink;
use crate::slide::walker::Walker;
use crate::slide::{Place, Renderer, SlidePart};
use crate::units::PX_PER_PT;
use typecore_render::error::RenderError;
use typecore_render::frame_content::frame_group;
use typecore_render::resources::DrawingResources;
use typecore_render::shape::has_text;
use typecore_render::text;
use typecore_render::transform::Frame;
use typecore_render::units::{EMU_PER_PX, emu_px};

/// What PowerPoint's picture of a canvas holds past the box of its elements on the right and
/// at the bottom: 4 px at 300 dpi (`testing/powerpoint-probes/locked-canvas`, 900 by 450 px of
/// elements in a 904 by 454 px picture).
pub(crate) const MARGIN_EMU: i64 = 4 * 914_400 / 300;

/// How far past its text's lines a canvas text shape's region reaches, as shares of the
/// text's size (its largest run's, in px): measured at 300 dpi in 24 pt Calibri and Arial
/// (62 px left, 58 right, 33 above the first line, 54 below the last; 58 below in Times New
/// Roman, Courier New and Aptos), and in 8 to 40 pt Calibri on the left and above, fitted to
/// those readings to within a few px.
const PAD_LEFT: f64 = 0.62;
const PAD_RIGHT: f64 = 0.58;
const PAD_TOP: f64 = 0.31;
const PAD_BOTTOM: f64 = 0.56;

/// A line's height over its size, below its baseline and above, taken for the share under it.
const LINE_RATIO: f64 = 1.2;

/// The canvas `frame` shows, where it shows one and states its size, as presentation shapes
/// in the frame's own EMU space; their pictures are found through `rels`, the frame's part's.
pub(crate) fn canvas_of<'d>(
    resources: &dyn DrawingResources<'_>,
    rels: &'d [Relationship],
    frame: &p::GraphicalObjectFrame,
    ink: &mut ink::CanvasInk,
) -> Option<FrameShapes<'d>> {
    let canvas = canvas(frame)?;
    frame.xfrm.as_deref()?.ext.as_deref()?;
    let children = typeslides_model::canvas::elements(canvas);
    let ink = RefCell::new(ink);
    let ink_box = |part: &a14::GvmlContentPart| {
        let xfrm = part.xfrm.as_deref()?;
        let off = xfrm.off.as_deref();
        let ext = xfrm.ext.as_deref();
        let frame = (
            off.and_then(|o| o.x).map_or(0, |v| v.0) as f64,
            off.and_then(|o| o.y).map_or(0, |v| v.0) as f64,
            ext.and_then(|e| e.cx).map_or(0, |v| v.0) as f64,
            ext.and_then(|e| e.cy).map_or(0, |v| v.0) as f64,
        );
        let path = part
            .r_id
            .as_deref()
            .and_then(|id| rels.iter().find(|rel| rel.id == id))
            .filter(|rel| rel.kind == RelKind::Ink)
            .and_then(|rel| match &rel.target {
                RelTarget::Asset(path) => Some(path.as_str()),
                _ => None,
            })?;
        let load = || resources.file(path);
        let (l, t, r, b) = ink.borrow_mut().part_box(path, load, frame)?;
        // The growth measured on the right and at the bottom holds the picture's margin, which
        // the box gains once whatever element reaches furthest.
        Some((
            l.round() as i64,
            t.round() as i64,
            r.round() as i64 - MARGIN_EMU,
            b.round() as i64 - MARGIN_EMU,
        ))
    };
    let (x0, y0, x1, y1) = bounds(&canvas.choice, &ink_box)?;
    let point = |x: i64, y: i64| {
        Some(Box::new(a::Point2D {
            x: Some(Emu(x)),
            y: Some(Emu(y)),
            ..a::Point2D::default()
        }))
    };
    let size = |cx: i64, cy: i64| {
        Some(Box::new(a::PositiveSize2D {
            cx: Some(Emu(cx)),
            cy: Some(Emu(cy)),
            ..a::PositiveSize2D::default()
        }))
    };
    let group = p::GroupShape {
        nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
            c_nv_pr: canvas
                .nv_grp_sp_pr
                .as_deref()
                .and_then(|n| n.c_nv_pr.clone()),
            nv_pr: Some(Box::default()),
            ..p::GroupShapeNonVisual::default()
        })),
        grp_sp_pr: Some(Box::new(a::GroupShapeProperties {
            xfrm: Some(Box::new(a::GroupTransform2D {
                off: point(0, 0),
                ext: size(x1 - x0 + MARGIN_EMU, y1 - y0 + MARGIN_EMU),
                ch_off: point(x0, y0),
                ch_ext: size(x1 - x0 + MARGIN_EMU, y1 - y0 + MARGIN_EMU),
                ..a::GroupTransform2D::default()
            })),
            ..a::GroupShapeProperties::default()
        })),
        choice: children,
        ..p::GroupShape::default()
    };
    Some(FrameShapes {
        tree: p::GroupShape {
            choice: vec![p::GroupShapeChoiceChoice::GrpSp(Box::new(group))],
            ..p::GroupShape::default()
        },
        rels,
        chart: None,
        whole: None,
    })
}

/// A graphic frame showing a locked canvas, drawn: `None` where the frame shows none, which
/// the caller handles; `Some(None)` where it shows one that draws nothing.
pub(crate) fn draw<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    frame: &'a p::GraphicalObjectFrame,
    key: &str,
) -> Result<Option<Option<Item>>, RenderError> {
    let shown = frame;
    if canvas(frame).is_none() {
        return Ok(None);
    }
    // A canvas with no element of any size has no shapes and draws nothing.
    let view = presentation::frame_view(frame);
    let Some(shapes) = walker.frames.and_then(|all| all.of(&view)) else {
        return Ok(Some(None));
    };
    let shapes = match shapes {
        Ok((shapes, _)) => shapes,
        Err(past) => {
            r.not_drawn(key, past)?;
            return Ok(Some(None));
        }
    };
    let Some(xfrm) = part.scope.transform(Placed::Frame(frame)) else {
        return Ok(Some(None));
    };
    let frame = Frame::of(xfrm.value);
    let Some((w, h)) = picture_size(shapes) else {
        return Ok(Some(None));
    };
    // The canvas drawn at its own size, its box grown by the regions of its texts, then
    // stretched over the frame as its picture is.
    let grown = text_growth(r, part, shown, shapes)?;
    let stretch = grown.map_or_else(
        || Affine::scale(frame.w / w, frame.h / h),
        |g| g.stretch((frame.w, frame.h)),
    );
    Ok(Some(
        frame_group(r, part, place, &view, frame, stretch, key)?.flatten(),
    ))
}

/// The box of a canvas's picture once its texts' regions are counted: its size in px, and
/// where the elements' own box starts in it.
struct Grown {
    /// The picture's size, margin included.
    size: (f64, f64),
    /// How far the box of the elements' own origin lies from the picture's, in px.
    shift: (f64, f64),
}

impl Grown {
    /// The map from the canvas's space (the elements' own box at its origin) onto a frame
    /// `frame` px across, the picture stretched over it.
    fn stretch(&self, frame: (f64, f64)) -> Affine {
        Affine::scale(frame.0 / self.size.0, frame.1 / self.size.1)
            .then(Affine::translate(self.shift.0, self.shift.1))
    }
}

/// The box of the picture of the canvas `frame` shows, where the regions of its texts in their
/// shapes' rectangles pass the box of its elements; `None` where they do not, or there is no
/// such text or none is drawn.
fn text_growth<'a>(
    r: &Renderer<'a>,
    part: &SlidePart<'a>,
    frame: &p::GraphicalObjectFrame,
    shapes: &'a FrameShapes<'a>,
) -> Result<Option<Grown>, RenderError> {
    let Some(canvas) = canvas(frame) else {
        return Ok(None);
    };
    let indices = typeslides_model::canvas::rect_text_indices(canvas);
    let Some(p::GroupShapeChoiceChoice::GrpSp(group)) = shapes.tree.choice.first() else {
        return Ok(None);
    };
    let Some(xfrm) = group.grp_sp_pr.as_deref().and_then(|g| g.xfrm.as_deref()) else {
        return Ok(None);
    };
    let px = |v: Option<Emu>| v.map_or(0.0, |v| v.0 as f64 / EMU_PER_PX);
    let (origin_x, origin_y) = xfrm
        .ch_off
        .as_deref()
        .map_or((0.0, 0.0), |o| (px(o.x), px(o.y)));
    let (width, height) = xfrm
        .ext
        .as_deref()
        .map_or((0.0, 0.0), |e| (px(e.cx), px(e.cy)));
    let margin = MARGIN_EMU as f64 / EMU_PER_PX;
    let base = (
        origin_x,
        origin_y,
        origin_x + width - margin,
        origin_y + height - margin,
    );
    let mut region = base;
    let scope = part.scope.clone().in_frame();
    for index in indices {
        let Some(p::GroupShapeChoiceChoice::Sp(shape)) = group.choice.get(index) else {
            continue;
        };
        let (Some(off), Some(ext)) = frame_of(shape.sp_pr.as_deref()) else {
            continue;
        };
        let (x, y) = (px(off.x), px(off.y));
        let (w, h) = (px(ext.cx), px(ext.cy));
        let Some(drawn) = shape_laid_out(r, &scope, shape, (w, h))? else {
            continue;
        };
        let Some((l, t, rr, b)) = text_region(&drawn) else {
            continue;
        };
        region = (
            region.0.min(x + l),
            region.1.min(y + t),
            region.2.max(x + rr),
            region.3.max(y + b),
        );
    }
    if region == base {
        return Ok(None);
    }
    Ok(Some(Grown {
        size: (region.2 - region.0 + margin, region.3 - region.1 + margin),
        shift: (origin_x - region.0, origin_y - region.1),
    }))
}

/// The region a laid-out text takes in a canvas's picture, in px in its shape's box: its lines
/// grown by [`PAD_LEFT`] and the others of its largest size; `None` for no line.
fn text_region(drawn: &DrawnBody) -> Option<Bounds2> {
    let (first, last) = (drawn.lines.first()?, drawn.lines.last()?);
    let em = drawn
        .lines
        .iter()
        .map(|l| l.size_pt * PX_PER_PT)
        .fold(0.0, f64::max);
    let left = drawn
        .lines
        .iter()
        .map(|l| l.words.0)
        .fold(f64::MAX, f64::min);
    let right = drawn
        .lines
        .iter()
        .map(|l| l.words.1)
        .fold(f64::MIN, f64::max);
    let first_top = first.baseline - first.size_pt * PX_PER_PT * first.ascender_ratio;
    let last_bottom = last.baseline + last.size_pt * PX_PER_PT * (LINE_RATIO - last.ascender_ratio);
    Some((
        left - PAD_LEFT * em,
        first_top - PAD_TOP * em,
        right + PAD_RIGHT * em,
        last_bottom + PAD_BOTTOM * em,
    ))
}

/// A box as its left, top, right and bottom, px.
type Bounds2 = (f64, f64, f64, f64);

/// The size in px of the picture PowerPoint makes of the canvas `shapes` holds: the box of
/// its elements and the margin, as [`canvas_of`] states it on the canvas group.
fn picture_size(shapes: &FrameShapes<'_>) -> Option<(f64, f64)> {
    let Some(p::GroupShapeChoiceChoice::GrpSp(group)) = shapes.tree.choice.first() else {
        return None;
    };
    let ext = group
        .grp_sp_pr
        .as_deref()?
        .xfrm
        .as_deref()?
        .ext
        .as_deref()?;
    let (w, h) = (emu_px(ext.cx), emu_px(ext.cy));
    (w > 0.0 && h > 0.0).then_some((w, h))
}

/// The locked canvas `frame` shows.
fn canvas(frame: &p::GraphicalObjectFrame) -> Option<&a::GvmlGroupShape> {
    frame
        .graphic
        .as_deref()
        .and_then(|g| g.graphic_data.as_deref())
        .into_iter()
        .flat_map(|d| &d.content)
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::LockedCanvas(canvas) => Some(&**canvas),
            _ => None,
        })
}

/// The box around the unturned frames of `elements`, in EMU, as its left, top, right and
/// bottom; `None` when no element states a frame with an area.
fn bounds(
    elements: &[a::GvmlGroupShapeChoiceChoice],
    ink_box: &dyn Fn(&a14::GvmlContentPart) -> Option<Bounds>,
) -> Option<Bounds> {
    let mut found: Option<(i64, i64, i64, i64)> = None;
    let mut grow = |(x, y, right, bottom): (i64, i64, i64, i64)| {
        found = Some(match found {
            None => (x, y, right, bottom),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(right), y1.max(bottom)),
        });
    };
    for element in elements {
        let (off, ext) = match element {
            a::GvmlGroupShapeChoiceChoice::Sp(s) => {
                if let Some(text) = origin_text_box(s) {
                    grow(text);
                }
                frame_of(s.sp_pr.as_deref())
            }
            a::GvmlGroupShapeChoiceChoice::Pic(pic) => frame_of(pic.sp_pr.as_deref()),
            a::GvmlGroupShapeChoiceChoice::CxnSp(c) => frame_of(c.sp_pr.as_deref()),
            a::GvmlGroupShapeChoiceChoice::GraphicFrame(f) => f
                .xfrm
                .as_deref()
                .map_or((None, None), |x| (x.off.as_deref(), x.ext.as_deref())),
            a::GvmlGroupShapeChoiceChoice::GrpSp(g) => g
                .grp_sp_pr
                .as_deref()
                .and_then(|p| p.xfrm.as_deref())
                .map_or((None, None), |x| (x.off.as_deref(), x.ext.as_deref())),
            a::GvmlGroupShapeChoiceChoice::TxSp(t) => match &t.choice {
                Some(a::GvmlTextShapeChoiceChoice::Xfrm(x)) => (x.off.as_deref(), x.ext.as_deref()),
                _ => (None, None),
            },
            a::GvmlGroupShapeChoiceChoice::ContentPart(c) => {
                if let Some(b) = ink_box(c) {
                    grow(b);
                }
                continue;
            }
        };
        let (Some(off), Some(ext)) = (off, ext) else {
            continue;
        };
        let x = off.x.map_or(0, |v| v.0);
        let y = off.y.map_or(0, |v| v.0);
        let right = x.saturating_add(ext.cx.map_or(0, |v| v.0));
        let bottom = y.saturating_add(ext.cy.map_or(0, |v| v.0));
        grow((x, y, right, bottom));
    }
    found.filter(|(x0, y0, x1, y1)| x1 > x0 && y1 > y0)
}

/// A box as its left, top, right and bottom, EMU.
type Bounds = (i64, i64, i64, i64);

/// The box of the text a shape's text shape lays at the canvas's origin when it states a
/// rectangle of its own ([`typeslides_model::canvas`]): its insets around the origin, the
/// text's own extent past them not counted.
fn origin_text_box(s: &a::GvmlShape) -> Option<Bounds> {
    let t = s.tx_sp.as_deref()?;
    let Some(a::GvmlTextShapeChoiceChoice::Xfrm(_)) = &t.choice else {
        return None;
    };
    let body_pr = t.tx_body.as_deref()?.body_pr.as_deref();
    let inset = |e: Option<Emu>, default: i64| e.map_or(default, |e| e.0);
    let (left, top, right, bottom) = (
        inset(body_pr.and_then(|b| b.l_ins), 91_440),
        inset(body_pr.and_then(|b| b.t_ins), 45_720),
        inset(body_pr.and_then(|b| b.r_ins), 91_440),
        inset(body_pr.and_then(|b| b.b_ins), 45_720),
    );
    Some((-left, -top, right, bottom))
}

/// The offset and extent of a shape's `a:xfrm`.
fn frame_of(
    sp_pr: Option<&a::ShapeProperties>,
) -> (Option<&a::Point2D>, Option<&a::PositiveSize2D>) {
    sp_pr
        .and_then(|s| s.xfrm.as_deref())
        .map_or((None, None), |x| (x.off.as_deref(), x.ext.as_deref()))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_box;

/// The words of `shape` laid out in a box `width` by `height` px at the sizes they state
/// ([`text::laid_out`]); `None` for a shape with no words drawn and a renderer without fonts.
fn shape_laid_out<'a>(
    r: &Renderer<'a>,
    scope: &Scope<'a>,
    shape: &'a p::Shape,
    size: (f64, f64),
) -> Result<Option<DrawnBody>, RenderError> {
    if r.text.is_none() || !has_text(shape.tx_body.as_deref()) {
        return Ok(None);
    }
    let Some(body) = shape_text_body(scope, shape)? else {
        return Ok(None);
    };
    Ok(text::laid_out(r, body, &scope.theme(), size))
}
