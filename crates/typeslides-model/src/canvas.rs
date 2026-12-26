//! The elements of a locked canvas (`lc:lockedCanvas`) as the presentation elements they
//! mirror. A canvas group holds DrawingML shapes whose elements mirror the presentation ones
//! (`a:sp` for `p:sp`, `a:pic` for `p:pic`, and so on); PowerPoint draws a graphic frame
//! showing one, and writes the shapes it copies to the clipboard as one
//! (`testing/powerpoint-probes/clipboard`). Pasting them, PowerPoint 16.114 gives each element
//! the presentation element of the same name with an empty `p:nvPr`, and the text of its text
//! shape (`a:txSp`) laid in the shape's rectangle (`a:useSpRect`) as the shape's `p:txBody`.
//!
//! An ink content part (`a14:contentPart`) becomes the `p:contentPart` it mirrors, naming the
//! same ink part: PowerPoint 16.114 draws a canvas's ink (TypeCORE's `testing/powerpoint-probes/undrawn-parts`,
//! `same-gvml-ink`).
//!
//! A text shape that states a rectangle of its own (`a:xfrm`) has no presentation form: it
//! becomes a shape of its own drawing only the text. PowerPoint 16.114 lays that text where
//! neither the rectangle's offset nor its extent says: unwrapped, its first line starting at the
//! canvas's origin, the body's insets falling outside it, for every rectangle stated (five
//! rectangles and two places of the shape drew alike; `testing/powerpoint-probes/text-gaps`,
//! `txsp`). A text shape stating neither stops PowerPoint at its repair prompt (`txsp-none`);
//! its text is laid in the shape's rectangle here.

use typecore_ooxml::value::Emu;

use crate::schema::{p, p14};
use typecore_model::schema::{a, a14};

mod written;

pub use written::mirrored;

/// The elements of the canvas group `g`, in order, as the presentation elements they mirror.
pub fn elements(g: &a::GvmlGroupShape) -> Vec<p::GroupShapeChoiceChoice> {
    let mut out = Vec::with_capacity(g.choice.len());
    for element in &g.choice {
        match element {
            a::GvmlGroupShapeChoiceChoice::Sp(s) => {
                let (drawn, text) = shape(s);
                out.push(p::GroupShapeChoiceChoice::Sp(Box::new(drawn)));
                out.extend(text.map(|t| p::GroupShapeChoiceChoice::Sp(Box::new(t))));
            }
            a::GvmlGroupShapeChoiceChoice::TxSp(t) => {
                if let Some(text) = text_shape(None, None, t) {
                    out.push(p::GroupShapeChoiceChoice::Sp(Box::new(text)));
                }
            }
            a::GvmlGroupShapeChoiceChoice::Pic(pic) => {
                let nv = pic.nv_pic_pr.as_deref();
                out.push(p::GroupShapeChoiceChoice::Pic(Box::new(p::Picture {
                    nv_pic_pr: Some(Box::new(p::PictureNonVisual {
                        c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
                        c_nv_pic_pr: nv.and_then(|n| n.c_nv_pic_pr.clone()),
                        nv_pr: Some(Box::default()),
                        ..p::PictureNonVisual::default()
                    })),
                    blip_fill: pic.blip_fill.clone(),
                    sp_pr: pic.sp_pr.clone(),
                    style: pic.style.clone(),
                    ..p::Picture::default()
                })));
            }
            a::GvmlGroupShapeChoiceChoice::CxnSp(c) => {
                let nv = c.nv_cxn_sp_pr.as_deref();
                out.push(p::GroupShapeChoiceChoice::CxnSp(Box::new(p::Connector {
                    nv_cxn_sp_pr: Some(Box::new(p::ConnectorNonVisual {
                        c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
                        c_nv_cxn_sp_pr: nv.and_then(|n| n.c_nv_cxn_sp_pr.clone()),
                        nv_pr: Some(Box::default()),
                        ..p::ConnectorNonVisual::default()
                    })),
                    sp_pr: c.sp_pr.clone(),
                    style: c.style.clone(),
                    ..p::Connector::default()
                })));
            }
            a::GvmlGroupShapeChoiceChoice::GraphicFrame(f) => {
                let nv = f.nv_graphic_frame_pr.as_deref();
                out.push(p::GroupShapeChoiceChoice::GraphicFrame(Box::new(
                    p::GraphicalObjectFrame {
                        nv_graphic_frame_pr: Some(Box::new(p::GraphicalObjectFrameNonVisual {
                            c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
                            c_nv_graphic_frame_pr: nv.and_then(|n| n.c_nv_graphic_frame_pr.clone()),
                            nv_pr: Some(Box::default()),
                            ..p::GraphicalObjectFrameNonVisual::default()
                        })),
                        xfrm: f.xfrm.clone(),
                        graphic: f.graphic.clone(),
                        ..p::GraphicalObjectFrame::default()
                    },
                )));
            }
            a::GvmlGroupShapeChoiceChoice::GrpSp(group) => {
                out.push(p::GroupShapeChoiceChoice::GrpSp(Box::new(p::GroupShape {
                    nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
                        c_nv_pr: group
                            .nv_grp_sp_pr
                            .as_deref()
                            .and_then(|n| n.c_nv_pr.clone()),
                        c_nv_grp_sp_pr: group
                            .nv_grp_sp_pr
                            .as_deref()
                            .and_then(|n| n.c_nv_grp_sp_pr.clone()),
                        nv_pr: Some(Box::default()),
                        ..p::GroupShapeNonVisual::default()
                    })),
                    grp_sp_pr: group.grp_sp_pr.clone(),
                    choice: elements(group),
                    ..p::GroupShape::default()
                })));
            }
            a::GvmlGroupShapeChoiceChoice::ContentPart(c) => {
                let nv = c.nv_content_part_pr.as_deref();
                out.push(p::GroupShapeChoiceChoice::ContentPart(Box::new(
                    presentation_part(
                        c.r_id.as_ref(),
                        nv.and_then(|n| n.c_nv_pr.as_deref()),
                        nv.and_then(|n| n.c_nv_content_part_pr.as_deref()),
                        c.xfrm.as_deref(),
                    ),
                )));
            }
        }
    }
    out
}

/// Where, among the `elements(g)`, the shapes whose text lies in the shape's rectangle
/// (`a:useSpRect`, or no rectangle stated) stand, in order: those shapes hold their text as
/// their own `p:txBody`.
pub fn rect_text_indices(g: &a::GvmlGroupShape) -> Vec<usize> {
    let mut found = Vec::new();
    let mut at = 0;
    for element in &g.choice {
        match element {
            a::GvmlGroupShapeChoiceChoice::Sp(s) => {
                let (_, text) = shape(s);
                let in_rect = matches!(
                    s.tx_sp.as_deref().and_then(|t| t.choice.as_ref()),
                    Some(a::GvmlTextShapeChoiceChoice::UseSpRect(_)) | None
                ) && s.tx_sp.as_deref().is_some_and(|t| t.tx_body.is_some());
                if in_rect {
                    found.push(at);
                }
                at += 1 + usize::from(text.is_some());
            }
            a::GvmlGroupShapeChoiceChoice::TxSp(t) => {
                at += usize::from(text_shape(None, None, t).is_some());
            }
            _ => at += 1,
        }
    }
    found
}

/// A canvas `a:sp` as the `p:sp` it mirrors, and, where its text shape states a rectangle
/// of its own, the text-only shape on that rectangle (its text moved off the first).
fn shape(s: &a::GvmlShape) -> (p::Shape, Option<p::Shape>) {
    let nv = s.nv_sp_pr.as_deref();
    let nv_sp_pr = p::ShapeNonVisual {
        c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
        c_nv_sp_pr: nv.and_then(|n| n.c_nv_sp_pr.clone()),
        nv_pr: Some(Box::default()),
        ..p::ShapeNonVisual::default()
    };
    let own_rect = match s.tx_sp.as_deref().and_then(|t| t.choice.as_ref()) {
        Some(a::GvmlTextShapeChoiceChoice::Xfrm(_)) => true,
        Some(a::GvmlTextShapeChoiceChoice::UseSpRect(_)) | None => false,
    };
    let drawn = p::Shape {
        nv_sp_pr: Some(Box::new(nv_sp_pr.clone())),
        sp_pr: s.sp_pr.clone(),
        style: s.style.clone(),
        tx_body: if own_rect {
            None
        } else {
            s.tx_sp.as_deref().and_then(|t| t.tx_body.clone())
        },
        ..p::Shape::default()
    };
    let text = if own_rect {
        s.tx_sp
            .as_deref()
            .and_then(|t| origin_text_shape(Some(nv_sp_pr), s.style.clone(), t))
    } else {
        None
    };
    (drawn, text)
}

/// The default left and top insets of a text body, EMU (`a:bodyPr@lIns`, `@tIns`).
const DEFAULT_INSETS: (i64, i64) = (91_440, 45_720);

/// The text of a shape's text shape stating a rectangle of its own, as PowerPoint draws it: a
/// shape drawing only the text, unwrapped, whose text area starts at the canvas's origin with
/// the insets outside it; `None` for a text shape holding no text.
fn origin_text_shape(
    nv_sp_pr: Option<p::ShapeNonVisual>,
    style: Option<Box<a::ShapeStyle>>,
    t: &a::GvmlTextShape,
) -> Option<p::Shape> {
    let mut tx_body = t.tx_body.clone()?;
    let body_pr = tx_body.body_pr.get_or_insert_with(Box::default);
    let left = body_pr.l_ins.map_or(DEFAULT_INSETS.0, |e| e.0);
    let top = body_pr.t_ins.map_or(DEFAULT_INSETS.1, |e| e.0);
    let right = body_pr.r_ins.map_or(DEFAULT_INSETS.0, |e| e.0);
    let bottom = body_pr.b_ins.map_or(DEFAULT_INSETS.1, |e| e.0);
    body_pr.wrap = Some(a::TextWrappingType::None);
    let xfrm = a::Transform2D {
        off: Some(Box::new(a::Point2D {
            x: Some(Emu(-left)),
            y: Some(Emu(-top)),
            ..a::Point2D::default()
        })),
        ext: Some(Box::new(a::PositiveSize2D {
            cx: Some(Emu(left.saturating_add(right).max(0))),
            cy: Some(Emu(top.saturating_add(bottom).max(0))),
            ..a::PositiveSize2D::default()
        })),
        ..a::Transform2D::default()
    };
    Some(text_only(nv_sp_pr, style, xfrm, tx_body))
}

/// A shape drawing only `tx_body`, on `xfrm`.
fn text_only(
    nv_sp_pr: Option<p::ShapeNonVisual>,
    style: Option<Box<a::ShapeStyle>>,
    xfrm: a::Transform2D,
    tx_body: Box<a::TextBody>,
) -> p::Shape {
    p::Shape {
        nv_sp_pr: Some(Box::new(nv_sp_pr.unwrap_or_else(|| p::ShapeNonVisual {
            nv_pr: Some(Box::default()),
            ..p::ShapeNonVisual::default()
        }))),
        sp_pr: Some(Box::new(text_only_properties(xfrm))),
        style,
        tx_body: Some(tx_body),
        ..p::Shape::default()
    }
}

/// The text of the canvas group's own text shape `t` on its rectangle, as a shape that draws no
/// fill, line or effects; `None` for a text shape laid in a shape's rectangle or holding no text.
/// A text shape standing in the group, not in a shape, was not measured.
fn text_shape(
    nv_sp_pr: Option<p::ShapeNonVisual>,
    style: Option<Box<a::ShapeStyle>>,
    t: &a::GvmlTextShape,
) -> Option<p::Shape> {
    let Some(a::GvmlTextShapeChoiceChoice::Xfrm(xfrm)) = &t.choice else {
        return None;
    };
    let tx_body = t.tx_body.clone()?;
    Some(text_only(nv_sp_pr, style, *xfrm.clone(), tx_body))
}

/// The properties of a shape that draws only its text, on `xfrm`: a rectangle with no fill,
/// line or effects.
pub fn text_only_properties(xfrm: a::Transform2D) -> a::ShapeProperties {
    a::ShapeProperties {
        xfrm: Some(Box::new(xfrm)),
        choice: Some(a::ShapePropertiesChoiceChoice::PrstGeom(Box::new(
            a::PresetGeometry2D {
                prst: Some(a::ShapeType::Rect),
                av_lst: Some(Box::default()),
                ..a::PresetGeometry2D::default()
            },
        ))),
        choice_2: Some(a::ShapePropertiesChoice2Choice::NoFill(Box::default())),
        ln: Some(Box::new(a::LineProperties {
            choice: Some(a::LinePropertiesChoiceChoice::NoFill(Box::default())),
            ..a::LineProperties::default()
        })),
        choice_3: Some(a::ShapePropertiesChoice3Choice::EffectLst(Box::default())),
        ..a::ShapeProperties::default()
    }
}

/// A content part of a locked canvas (`a14:contentPart`) or of a chart's drawing
/// (`cdr14:contentPart`) as the `p:contentPart` it mirrors, so the slide draws its ink:
/// PowerPoint 16.114 drew the ink of both (TypeCORE's `testing/powerpoint-probes/undrawn-parts`,
/// `same-gvml-ink`, `same-cdr-ink`).
pub fn presentation_part(
    r_id: Option<&String>,
    c_nv_pr: Option<&a::NonVisualDrawingProps>,
    c_nv_content_part_pr: Option<&a14::NonVisualInkContentPartProperties>,
    xfrm: Option<&a::Transform2D>,
) -> p::ContentPart {
    p::ContentPart {
        r_id: r_id.cloned(),
        nv_content_part_pr: Some(Box::new(p14::ContentPartNonVisual {
            c_nv_pr: c_nv_pr.cloned().map(Box::new),
            c_nv_content_part_pr: c_nv_content_part_pr.cloned().map(Box::new),
            nv_pr: Some(Box::default()),
            ..p14::ContentPartNonVisual::default()
        })),
        xfrm: xfrm.cloned().map(Box::new),
        ..p::ContentPart::default()
    }
}
