//! The shapes a graphic frame draws from another part or from DrawingML of its own: a
//! chart's user shapes, a diagram's drawing and a locked canvas. Each is converted into the
//! presentation shapes it mirrors, in the frame's own EMU space, before the slide is drawn,
//! so the slide's own shape renderers draw them inside the frame. Beside them, the picture
//! the deck stores of a frame: the one its `mc:Fallback` holds, read from the branch the
//! model keeps as written, or a 3D model's raster (`am3d:raster`).

use std::ptr;

use typecore_model::element::ElementView;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;
use typecore_ooxml::{Opaque, read_fragment};
use typeslides_model::element::presentation;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

use crate::ink::CanvasInk;
use crate::{canvas, chart_shapes, diagram_shapes};
use typecore_render::resources::DrawingResources;

/// The shapes one frame draws, as one presentation group in the frame's own EMU space, and
/// the relationships their pictures are found through.
pub(crate) struct FrameShapes<'d> {
    pub tree: p::GroupShape,
    pub rels: &'d [Relationship],
}

/// The namespace of `mc:AlternateContent` and its branches.
const MARKUP_COMPATIBILITY: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The shapes every chart and diagram frame of one slide draws, and the picture each frame
/// shown from an `mc:Choice` has in its `mc:Fallback`, by the frame.
///
/// Memory: one converted group per chart or diagram frame, one picture per frame with a
/// fallback picture and the canvases' ink ([`CanvasInk`]), all released with the slide's
/// drawing.
#[derive(Default)]
pub(crate) struct FrameDrawings<'d> {
    entries: Vec<(*const p::GraphicalObjectFrame, FrameShapes<'d>, Scope<'d>)>,
    fallbacks: Vec<(*const p::GraphicalObjectFrame, p::Picture)>,
    /// The ink the slide's canvases count in their boxes, read once a file within one
    /// budget.
    pub(crate) canvas_ink: CanvasInk,
}

impl<'d> FrameDrawings<'d> {
    /// The shapes of every frame in `tree` (a part's shape tree, groups entered), whose
    /// parts `rels` and `scope` resolve.
    pub(crate) fn collect(
        &mut self,
        resources: &dyn DrawingResources<'d>,
        scope: &Scope<'d>,
        rels: &'d [Relationship],
        tree: &'d p::GroupShape,
    ) {
        for (index, child) in tree.choice.iter().enumerate() {
            match child {
                p::GroupShapeChoiceChoice::GrpSp(group) => {
                    self.collect(resources, scope, rels, group);
                }
                p::GroupShapeChoiceChoice::GraphicFrame(frame) => {
                    let shapes = chart_shapes::user_shapes(resources, scope, rels, frame)
                        .or_else(|| diagram_shapes::drawing_of(resources, rels, frame))
                        .or_else(|| {
                            canvas::canvas_of(resources, rels, frame, &mut self.canvas_ink)
                        });
                    if let Some(shapes) = shapes {
                        self.entries
                            .push((std::ptr::from_ref(&**frame), shapes, *scope));
                    }
                    let stored = fallback_picture(tree, index).or_else(|| model_raster(frame));
                    if let Some(picture) = stored {
                        self.fallbacks.push((std::ptr::from_ref(&**frame), picture));
                    }
                }
                _ => {}
            }
        }
    }

    /// The view of the picture the deck stores of the frame `frame` is the view of: the one
    /// its `mc:Fallback` holds, where the frame is shown from an `mc:Choice` whose
    /// `mc:Fallback` holds one, else its 3D model's raster.
    pub(crate) fn fallback(&self, frame: &ElementView<'_>) -> Option<ElementView<'_>> {
        self.fallbacks
            .iter()
            .find(|(at, _)| ptr::addr_eq(*at, frame.product))
            .map(|(_, picture)| presentation::picture_view(picture))
    }

    /// The shapes the frame `frame` is the view of draws, where it draws some.
    pub(crate) fn of(&self, frame: &ElementView<'_>) -> Option<&FrameShapes<'d>> {
        self.with_scope(frame).map(|(shapes, _)| shapes)
    }

    /// [`Self::of`] with the scope of the part the frame stands in.
    pub(crate) fn with_scope(
        &self,
        frame: &ElementView<'_>,
    ) -> Option<(&FrameShapes<'d>, Scope<'d>)> {
        self.entries
            .iter()
            .find(|(at, _, _)| ptr::addr_eq(*at, frame.product))
            .map(|(_, shapes, scope)| (shapes, *scope))
    }
}

/// The raster a 3D model frame stores of the model (`am3d:raster`), as a picture stretched
/// over the frame's box; `None` for a frame showing no model or a model without one.
fn model_raster(frame: &p::GraphicalObjectFrame) -> Option<p::Picture> {
    let blip = frame
        .graphic
        .as_deref()
        .and_then(|g| g.graphic_data.as_deref())
        .into_iter()
        .flat_map(|d| &d.content)
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::Model3D(model) => {
                model.raster.as_deref()?.blip.clone()
            }
            _ => None,
        })?;
    let nv = frame.nv_graphic_frame_pr.as_deref();
    Some(p::Picture {
        nv_pic_pr: Some(Box::new(p::PictureNonVisual {
            c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
            c_nv_pic_pr: Some(Box::default()),
            nv_pr: Some(Box::default()),
            ..p::PictureNonVisual::default()
        })),
        blip_fill: Some(Box::new(a::BlipFillProperties {
            blip: Some(blip),
            choice: Some(a::BlipFillPropertiesChoiceChoice::Stretch(Box::new(
                a::StretchInfoProperties {
                    fill_rect: Some(Box::default()),
                    ..a::StretchInfoProperties::default()
                },
            ))),
            ..a::BlipFillProperties::default()
        })),
        sp_pr: Some(Box::new(a::ShapeProperties {
            xfrm: frame.xfrm.clone(),
            choice: Some(a::ShapePropertiesChoiceChoice::PrstGeom(Box::new(
                a::PresetGeometry2D {
                    prst: Some(a::ShapeType::Rect),
                    av_lst: Some(Box::default()),
                    ..a::PresetGeometry2D::default()
                },
            ))),
            ..a::ShapeProperties::default()
        })),
        ..p::Picture::default()
    })
}

/// The picture in the `mc:Fallback` of the `mc:AlternateContent` whose chosen `mc:Choice`
/// holds `tree`'s child `index`. The model reads the chosen branch into `tree`'s children
/// and keeps the others as written; an alternate's position counts every declared child,
/// so the group's own properties stand before its shapes.
fn fallback_picture(tree: &p::GroupShape, index: usize) -> Option<p::Picture> {
    let before = usize::from(tree.nv_grp_sp_pr.is_some()) + usize::from(tree.grp_sp_pr.is_some());
    let at = before + index;
    let alternate = tree
        .unknown
        .alternates
        .iter()
        .find(|alt| !alt.chosen_fallback && alt.at <= at && at < alt.at + alt.count)?;
    alternate
        .branches
        .iter()
        .flatten()
        .find_map(picture_in_fallback)
}

/// The first `p:pic` of `branch` when it is an `mc:Fallback`: its content read as the
/// children of a shape tree, under the namespace declarations the branch was kept with.
fn picture_in_fallback(branch: &Opaque) -> Option<p::Picture> {
    let (uri, local) = branch.root_name()?;
    if uri != MARKUP_COMPATIBILITY || local != "Fallback" {
        return None;
    }
    let xml = branch.xml.as_str();
    let name_end = xml
        .get(1..)?
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')?
        + 1;
    let tag_end = xml.find('>')?;
    if xml.get(..tag_end)?.ends_with('/') {
        return None;
    }
    let name = xml.get(1..name_end)?;
    let attrs = xml.get(name_end..tag_end)?;
    let inner = xml
        .get(tag_end + 1..)?
        .strip_suffix(&format!("</{name}>"))?;
    let tree: p::GroupShape =
        read_fragment(format!("<p:spTree{attrs}>{inner}</p:spTree>").as_bytes()).ok()?;
    tree.choice.into_iter().find_map(|child| match child {
        p::GroupShapeChoiceChoice::Pic(picture) => Some(*picture),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
