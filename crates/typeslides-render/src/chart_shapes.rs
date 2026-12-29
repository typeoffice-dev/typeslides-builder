//! The shapes a chart's user shapes part (`c:userShapes`, a chart drawing of `cdr`
//! anchors) draws on the chart's own canvas.
//!
//! `dml-chartDrawing.xsd` declares both anchors. `CT_RelSizeAnchor` is a `from` marker, a
//! `to` marker and one object; `CT_AbsSizeAnchor` is a `from` marker, an `ext` of type
//! `a:CT_PositiveSize2D` and one object. A `CT_Marker` is an `x` and a `y` of type
//! `ST_MarkerCoordinate`, a double from 0.0 to 1.0, so a marker is a pair of fractions of
//! the chart's frame rather than a length.
//!
//! The anchor is therefore what sizes and places the shape: the two markers of a relative
//! anchor give opposite corners as fractions of the frame, so the shape grows with the
//! chart, and an absolute anchor gives one corner as fractions and a size in EMU, so the
//! shape keeps its size while the chart grows. The shape's own `a:xfrm` offset and extent
//! are superseded by that box; its rotation and its flips are not, and survive onto the
//! placed copy.
//!
//! Each anchored shape becomes the presentation shape it mirrors (`cdr:sp` a `p:sp`, an ink
//! `cdr14:contentPart` a `p:contentPart`, and so on) in one group laid over the chart's
//! frame, so the shapes are drawn by the slide's own shape renderers, after the chart's
//! plot, legend and titles.

use typecore_model::parts::{Chart, ChartDrawing};
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_model::schema::{a, cdr, cdr14};
use typecore_ooxml::value::Emu;
use typeslides_model::canvas::presentation_part;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;

use crate::frame_shapes::FrameShapes;
use typecore_render::chart::chart_rel;
use typecore_render::resources::DrawingResources;

/// The chart `frame` shows with its user shapes part, where `rels` names the chart's part and
/// that part has one.
pub(crate) fn user_shapes<'d>(
    resources: &dyn DrawingResources<'d>,
    rels: &[Relationship],
    frame: &p::GraphicalObjectFrame,
) -> Option<(&'d Chart, &'d ChartDrawing)> {
    let id = chart_rel(frame.graphic.as_deref())?;
    let index = rels
        .iter()
        .find(|rel| rel.id == id)
        .and_then(|rel| match rel.target {
            RelTarget::Chart(i) => Some(i),
            _ => None,
        });
    let chart = resources.chart(index?)?;
    Some((chart, chart.user_shapes.as_ref()?))
}

/// The shapes of `drawing` on `chart`, which `frame` shows: one presentation group in the
/// frame's own EMU space, with the drawing part's relationships their pictures are found through.
pub(crate) fn placed_on<'d>(
    chart: &'d Chart,
    drawing: &'d ChartDrawing,
    scope: &Scope<'d>,
    frame: &p::GraphicalObjectFrame,
) -> Option<FrameShapes<'d>> {
    let xfrm = scope.transform(Placed::Frame(frame))?;
    let ext = xfrm.value.ext.as_deref();
    let size = (
        ext.and_then(|e| e.cx).map_or(0, |v| v.0),
        ext.and_then(|e| e.cy).map_or(0, |v| v.0),
    );
    Some(FrameShapes {
        tree: canvas(&drawing.drawing, size),
        rels: &drawing.rels,
        theme_override: chart.theme_override.as_ref(),
    })
}

/// A marker coordinate: a fraction of the frame; one that is not a finite number places
/// nothing and reads as 0.
fn coordinate(value: Option<&str>) -> f64 {
    value
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// A length in EMU rounded from `value`; a value that is not finite reads as 0, and the
/// cast saturates at the type's bounds.
fn emu(value: f64) -> Emu {
    if value.is_finite() {
        Emu(value.round() as i64)
    } else {
        Emu(0)
    }
}

/// The box an anchor states, as an offset and an extent in EMU, against a frame of `size`
/// EMU. A relative anchor whose `to` sits before its `from` on an axis is read as the
/// rectangle between them rather than as a negative extent, which is what an editor that
/// dragged a handle past the opposite corner leaves behind.
fn anchor_box(
    anchor: &cdr::DrawingChoiceChoice,
    (frame_w, frame_h): (i64, i64),
) -> (Emu, Emu, Emu, Emu) {
    let (fw, fh) = (frame_w as f64, frame_h as f64);
    let marker = |m: Option<&cdr::Marker>| {
        (
            coordinate(m.and_then(|m| m.x.as_deref())),
            coordinate(m.and_then(|m| m.y.as_deref())),
        )
    };
    match anchor {
        cdr::DrawingChoiceChoice::RelSizeAnchor(rel) => {
            let from = marker(rel.from.as_deref());
            let to = marker(rel.to.as_deref());
            let (x0, x1) = (from.0 * fw, to.0 * fw);
            let (y0, y1) = (from.1 * fh, to.1 * fh);
            (
                emu(x0.min(x1)),
                emu(y0.min(y1)),
                emu((x1 - x0).abs()),
                emu((y1 - y0).abs()),
            )
        }
        cdr::DrawingChoiceChoice::AbsSizeAnchor(abs) => {
            let from = marker(abs.from.as_deref());
            let ext = abs.ext.as_deref();
            (
                emu(from.0 * fw),
                emu(from.1 * fh),
                ext.and_then(|e| e.cx).unwrap_or(Emu(0)),
                ext.and_then(|e| e.cy).unwrap_or(Emu(0)),
            )
        }
    }
}

/// `xfrm` with its offset and extent replaced by `placed`, its rotation and flips kept.
fn placed_xfrm(
    xfrm: Option<&a::Transform2D>,
    (x, y, cx, cy): (Emu, Emu, Emu, Emu),
) -> a::Transform2D {
    let mut out = xfrm.cloned().unwrap_or_default();
    out.off = Some(Box::new(a::Point2D {
        x: Some(x),
        y: Some(y),
        ..a::Point2D::default()
    }));
    out.ext = Some(Box::new(a::PositiveSize2D {
        cx: Some(cx),
        cy: Some(cy),
        ..a::PositiveSize2D::default()
    }));
    out
}

/// `sp_pr` with its transform placed at `placed`.
fn placed_sp_pr(
    sp_pr: Option<&a::ShapeProperties>,
    placed: (Emu, Emu, Emu, Emu),
) -> a::ShapeProperties {
    let mut out = sp_pr.cloned().unwrap_or_default();
    out.xfrm = Some(Box::new(placed_xfrm(out.xfrm.as_deref(), placed)));
    out
}

/// A `cdr:sp` as the `p:sp` it mirrors.
fn shape(s: &cdr::Shape, sp_pr: a::ShapeProperties) -> p::Shape {
    let nv = s.nv_sp_pr.as_deref();
    p::Shape {
        nv_sp_pr: Some(Box::new(p::ShapeNonVisual {
            c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
            c_nv_sp_pr: nv.and_then(|n| n.c_nv_sp_pr.clone()),
            nv_pr: Some(Box::default()),
            ..p::ShapeNonVisual::default()
        })),
        sp_pr: Some(Box::new(sp_pr)),
        style: s.style.clone(),
        tx_body: s.tx_body.clone(),
        ..p::Shape::default()
    }
}

/// A `cdr:cxnSp` as the `p:cxnSp` it mirrors.
fn connector(c: &cdr::Connector, sp_pr: a::ShapeProperties) -> p::Connector {
    let nv = c.nv_cxn_sp_pr.as_deref();
    p::Connector {
        nv_cxn_sp_pr: Some(Box::new(p::ConnectorNonVisual {
            c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
            c_nv_cxn_sp_pr: nv.and_then(|n| n.c_nv_cxn_sp_pr.clone()),
            nv_pr: Some(Box::default()),
            ..p::ConnectorNonVisual::default()
        })),
        sp_pr: Some(Box::new(sp_pr)),
        style: c.style.clone(),
        ..p::Connector::default()
    }
}

/// A `cdr:pic` as the `p:pic` it mirrors.
fn picture(pic: &cdr::Picture, sp_pr: a::ShapeProperties) -> p::Picture {
    let nv = pic.nv_pic_pr.as_deref();
    p::Picture {
        nv_pic_pr: Some(Box::new(p::PictureNonVisual {
            c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
            c_nv_pic_pr: nv.and_then(|n| n.c_nv_pic_pr.clone()),
            nv_pr: Some(Box::default()),
            ..p::PictureNonVisual::default()
        })),
        blip_fill: pic.blip_fill.clone(),
        sp_pr: Some(Box::new(sp_pr)),
        style: pic.style.clone(),
        ..p::Picture::default()
    }
}

/// A `cdr:graphicFrame` as the `p:graphicFrame` it mirrors.
fn graphic_frame(f: &cdr::GraphicFrame, xfrm: a::Transform2D) -> p::GraphicalObjectFrame {
    let nv = f.nv_graphic_frame_pr.as_deref();
    p::GraphicalObjectFrame {
        nv_graphic_frame_pr: Some(Box::new(p::GraphicalObjectFrameNonVisual {
            c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
            c_nv_graphic_frame_pr: nv.and_then(|n| n.c_nv_graphic_frame_pr.clone()),
            nv_pr: Some(Box::default()),
            ..p::GraphicalObjectFrameNonVisual::default()
        })),
        xfrm: Some(Box::new(xfrm)),
        graphic: f.graphic.clone(),
        ..p::GraphicalObjectFrame::default()
    }
}

/// A `cdr:grpSp` as the `p:grpSp` it mirrors, its children converted in its own child
/// space; `placed` replaces its offset and extent where it is anchored.
fn group(g: &cdr::GroupShape, placed: Option<(Emu, Emu, Emu, Emu)>) -> p::GroupShape {
    let nv = g.nv_grp_sp_pr.as_deref();
    let mut grp_sp_pr = g.grp_sp_pr.as_deref().cloned().unwrap_or_default();
    if let Some((x, y, cx, cy)) = placed {
        let mut xfrm = grp_sp_pr.xfrm.as_deref().cloned().unwrap_or_default();
        xfrm.off = Some(Box::new(a::Point2D {
            x: Some(x),
            y: Some(y),
            ..a::Point2D::default()
        }));
        xfrm.ext = Some(Box::new(a::PositiveSize2D {
            cx: Some(cx),
            cy: Some(cy),
            ..a::PositiveSize2D::default()
        }));
        grp_sp_pr.xfrm = Some(Box::new(xfrm));
    }
    p::GroupShape {
        nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
            c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
            c_nv_grp_sp_pr: nv.and_then(|n| n.c_nv_grp_sp_pr.clone()),
            nv_pr: Some(Box::default()),
            ..p::GroupShapeNonVisual::default()
        })),
        grp_sp_pr: Some(Box::new(grp_sp_pr)),
        choice: g.choice.iter().filter_map(child).collect(),
        ..p::GroupShape::default()
    }
}

/// A `cdr14:contentPart` as the `p:contentPart` it mirrors, in `xfrm`.
fn content_part(c: &cdr14::ContentPart, xfrm: a::Transform2D) -> p::ContentPart {
    let nv = c.nv_content_part_pr.as_deref();
    presentation_part(
        c.r_id.as_ref(),
        nv.and_then(|n| n.c_nv_pr.as_deref()),
        nv.and_then(|n| n.c_nv_content_part_pr.as_deref()),
        Some(&xfrm),
    )
}

/// A group's child as the presentation element it mirrors, in place.
fn child(c: &cdr::GroupShapeChoiceChoice) -> Option<p::GroupShapeChoiceChoice> {
    Some(match c {
        cdr::GroupShapeChoiceChoice::Sp(s) => p::GroupShapeChoiceChoice::Sp(Box::new(shape(
            s,
            s.sp_pr.as_deref().cloned().unwrap_or_default(),
        ))),
        cdr::GroupShapeChoiceChoice::GrpSp(g) => {
            p::GroupShapeChoiceChoice::GrpSp(Box::new(group(g, None)))
        }
        cdr::GroupShapeChoiceChoice::GraphicFrame(f) => {
            p::GroupShapeChoiceChoice::GraphicFrame(Box::new(graphic_frame(
                f,
                f.xfrm.as_deref().cloned().unwrap_or_default(),
            )))
        }
        cdr::GroupShapeChoiceChoice::CxnSp(cx) => p::GroupShapeChoiceChoice::CxnSp(Box::new(
            connector(cx, cx.sp_pr.as_deref().cloned().unwrap_or_default()),
        )),
        cdr::GroupShapeChoiceChoice::Pic(pic) => p::GroupShapeChoiceChoice::Pic(Box::new(picture(
            pic,
            pic.sp_pr.as_deref().cloned().unwrap_or_default(),
        ))),
        cdr::GroupShapeChoiceChoice::ContentPart(part) => {
            p::GroupShapeChoiceChoice::ContentPart(Box::new(content_part(
                part,
                part.xfrm.as_deref().cloned().unwrap_or_default(),
            )))
        }
    })
}

/// The object an anchor holds, placed in its box, as the presentation element it mirrors.
fn anchored(
    anchor: &cdr::DrawingChoiceChoice,
    size: (i64, i64),
) -> Option<p::GroupShapeChoiceChoice> {
    let placed = anchor_box(anchor, size);
    // The two anchors hold the same choice of objects.
    let object = match anchor {
        cdr::DrawingChoiceChoice::RelSizeAnchor(rel) => match rel.choice.as_ref()? {
            cdr::RelSizeAnchorChoiceChoice::Sp(s) => Object::Shape(s),
            cdr::RelSizeAnchorChoiceChoice::GrpSp(g) => Object::Group(g),
            cdr::RelSizeAnchorChoiceChoice::GraphicFrame(f) => Object::Frame(f),
            cdr::RelSizeAnchorChoiceChoice::CxnSp(c) => Object::Connector(c),
            cdr::RelSizeAnchorChoiceChoice::Pic(pic) => Object::Picture(pic),
            cdr::RelSizeAnchorChoiceChoice::ContentPart(part) => Object::Ink(part),
        },
        cdr::DrawingChoiceChoice::AbsSizeAnchor(abs) => match abs.choice.as_ref()? {
            cdr::AbsSizeAnchorChoiceChoice::Sp(s) => Object::Shape(s),
            cdr::AbsSizeAnchorChoiceChoice::GrpSp(g) => Object::Group(g),
            cdr::AbsSizeAnchorChoiceChoice::GraphicFrame(f) => Object::Frame(f),
            cdr::AbsSizeAnchorChoiceChoice::CxnSp(c) => Object::Connector(c),
            cdr::AbsSizeAnchorChoiceChoice::Pic(pic) => Object::Picture(pic),
            cdr::AbsSizeAnchorChoiceChoice::ContentPart(part) => Object::Ink(part),
        },
    };
    Some(match object {
        Object::Shape(s) => p::GroupShapeChoiceChoice::Sp(Box::new(shape(
            s,
            placed_sp_pr(s.sp_pr.as_deref(), placed),
        ))),
        Object::Group(g) => p::GroupShapeChoiceChoice::GrpSp(Box::new(group(g, Some(placed)))),
        Object::Frame(f) => p::GroupShapeChoiceChoice::GraphicFrame(Box::new(graphic_frame(
            f,
            placed_xfrm(f.xfrm.as_deref(), placed),
        ))),
        Object::Connector(c) => p::GroupShapeChoiceChoice::CxnSp(Box::new(connector(
            c,
            placed_sp_pr(c.sp_pr.as_deref(), placed),
        ))),
        Object::Picture(pic) => p::GroupShapeChoiceChoice::Pic(Box::new(picture(
            pic,
            placed_sp_pr(pic.sp_pr.as_deref(), placed),
        ))),
        Object::Ink(part) => p::GroupShapeChoiceChoice::ContentPart(Box::new(content_part(
            part,
            placed_xfrm(part.xfrm.as_deref(), placed),
        ))),
    })
}

/// The object one anchor holds.
enum Object<'c> {
    Shape(&'c cdr::Shape),
    Group(&'c cdr::GroupShape),
    Frame(&'c cdr::GraphicFrame),
    Connector(&'c cdr::Connector),
    Picture(&'c cdr::Picture),
    Ink(&'c cdr14::ContentPart),
}

/// Every anchored object of `drawing` placed for a frame of `size` EMU, in document order,
/// as the children of one group whose space is the frame's own.
pub(crate) fn canvas(drawing: &cdr::Drawing, size: (i64, i64)) -> p::GroupShape {
    p::GroupShape {
        choice: drawing
            .choice
            .iter()
            .filter_map(|anchor| anchored(anchor, size))
            .collect(),
        ..p::GroupShape::default()
    }
}

#[cfg(test)]
mod tests;
