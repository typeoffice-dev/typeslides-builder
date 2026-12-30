//! The shapes a graphic frame draws from another part or from DrawingML of its own: a
//! chart's user shapes, a diagram's drawing and a locked canvas. Each is converted into the
//! presentation shapes it mirrors, in the frame's own EMU space, before the slide is drawn,
//! so the slide's own shape renderers draw them inside the frame. Beside them, the picture
//! the deck stores of a frame: the one its `mc:Fallback` holds, read from the branch the
//! model keeps as written, or a 3D model's raster (`am3d:raster`).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::ptr;

use typecore_model::element::ElementView;
use typecore_model::parts::Chart;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;
use typecore_ooxml::{Alternate, Element, Opaque, read_fragment, write_fragment};
use typecore_render::page_work::PageWork;
use typeslides_model::element::presentation;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

use crate::diagram_whole::DiagramWhole;
use crate::ink::CanvasInk;
use crate::{canvas, chart_shapes, diagram_shapes};
use typecore_render::resources::DrawingResources;

/// The shapes one frame draws, as one presentation group in the frame's own EMU space, and
/// the relationships their pictures are found through.
pub(crate) struct FrameShapes<'d> {
    pub tree: p::GroupShape,
    pub rels: &'d [Relationship],
    /// The chart the shapes stand over, whose theme and colour map their words are drawn in;
    /// `None` for those a SmartArt or a locked canvas holds.
    pub chart: Option<&'d Chart>,
    /// What a SmartArt states of itself as a whole; `None` where it states nothing, and for the
    /// shapes of a chart or a locked canvas.
    pub whole: Option<DiagramWhole<'d>>,
}

/// The namespace of `mc:AlternateContent` and its branches.
const MARKUP_COMPATIBILITY: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The bytes, as they are written, of the drawing parts the frames of one slide draw again. A
/// part is drawn whole for the first frame that names it, and each further one converts and
/// draws it over. PowerPoint writes a part of its own for every chart and every diagram, the
/// largest of them measured at 26 KB.
const DRAWN_AGAIN_BYTES: u64 = 4 << 20;

/// The shapes of a drawing part past [`DRAWN_AGAIN_BYTES`].
pub(crate) const SHAPES_PAST_SLIDE: &str =
    "the shapes of a chart or a diagram the slide shows more often than it draws them";

/// What one frame draws of another part or of its own.
enum Shown<'d> {
    Shapes(Box<FrameShapes<'d>>),
    /// Shapes the slide has drawn before and does not draw again.
    PastSlide,
}

/// Where `value` stands in memory, which a frame and a part are found by.
fn at<T: ?Sized>(value: &T) -> usize {
    ptr::from_ref(value).cast::<()>().addr()
}

/// The shapes every chart and diagram frame of one slide draws, and the picture each frame
/// shown from an `mc:Choice` has in its `mc:Fallback`, by the frame.
///
/// Memory: one converted group per chart or diagram frame, one picture per frame with a
/// fallback picture and the canvases' ink ([`CanvasInk`]), all released with the slide's
/// drawing. The groups are converted from the file's own bytes once, and again within
/// [`DRAWN_AGAIN_BYTES`].
pub(crate) struct FrameDrawings<'d> {
    entries: BTreeMap<usize, (Shown<'d>, Scope<'d>)>,
    fallbacks: BTreeMap<usize, p::Picture>,
    /// The drawing parts converted, by where they stand, each with its bytes once they were
    /// asked for.
    parts: BTreeMap<usize, Option<u64>>,
    /// What is left of [`DRAWN_AGAIN_BYTES`].
    again: PageWork,
    /// The ink the slide's canvases count in their boxes, read once a file within one
    /// budget.
    pub(crate) canvas_ink: CanvasInk,
}

impl Default for FrameDrawings<'_> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            fallbacks: BTreeMap::new(),
            parts: BTreeMap::new(),
            again: PageWork::new(DRAWN_AGAIN_BYTES),
            canvas_ink: CanvasInk::default(),
        }
    }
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
        // The alternate whose fallback was read last: its picture stands for the whole branch,
        // so the first frame of the branch shows it.
        let mut read = None;
        for (index, child) in tree.choice.iter().enumerate() {
            match child {
                p::GroupShapeChoiceChoice::GrpSp(group) => {
                    self.collect(resources, scope, rels, group);
                }
                p::GroupShapeChoiceChoice::GraphicFrame(frame) => {
                    if let Some(shown) = self.shown(resources, scope, rels, frame) {
                        self.entries.insert(at(&**frame), (shown, scope.clone()));
                    }
                    let alternate = alternate_of(tree, index).filter(|at| read != Some(*at));
                    read = alternate.or(read);
                    let stored = alternate
                        .and_then(|at| fallback_picture(&tree.unknown.alternates[at]))
                        .or_else(|| model_raster(frame));
                    if let Some(picture) = stored {
                        self.fallbacks.insert(at(&**frame), picture);
                    }
                }
                _ => {}
            }
        }
    }

    /// What `frame` draws of a chart's user shapes, a diagram's drawing or a canvas of its
    /// own; `None` for a frame of none of them.
    fn shown(
        &mut self,
        resources: &dyn DrawingResources<'d>,
        scope: &Scope<'d>,
        rels: &'d [Relationship],
        frame: &'d p::GraphicalObjectFrame,
    ) -> Option<Shown<'d>> {
        let shapes = if let Some((chart, drawing)) =
            chart_shapes::user_shapes(resources, rels, frame)
        {
            if !self.converts(&drawing.drawing, "c:userShapes") {
                return Some(Shown::PastSlide);
            }
            chart_shapes::placed_on(chart, drawing, scope, frame)
        } else if let Some((diagram, drawing)) = diagram_shapes::drawing_of(resources, rels, frame)
        {
            if !self.converts(drawing, "dsp:drawing") {
                return Some(Shown::PastSlide);
            }
            diagram_shapes::shapes_of(diagram, drawing, scope, frame)
        } else {
            canvas::canvas_of(resources, rels, frame, &mut self.canvas_ink)
        };
        shapes.map(|shapes| Shown::Shapes(Box::new(shapes)))
    }

    /// Whether the drawing part `part`, written as `name`, is converted for one more frame: for
    /// the first one, and for the others while the slide has its bytes left.
    fn converts<T: Element>(&mut self, part: &T, name: &str) -> bool {
        match self.parts.entry(at(part)) {
            Entry::Vacant(first) => {
                first.insert(None);
                true
            }
            Entry::Occupied(mut seen) => {
                let bytes = seen
                    .get_mut()
                    .get_or_insert_with(|| write_fragment(part, name).len() as u64);
                self.again.take(*bytes)
            }
        }
    }

    /// The view of the picture the deck stores of the frame `frame` is the view of: the one
    /// its `mc:Fallback` holds, where the frame is shown from an `mc:Choice` whose
    /// `mc:Fallback` holds one, else its 3D model's raster.
    pub(crate) fn fallback(&self, frame: &ElementView<'_>) -> Option<ElementView<'_>> {
        self.fallbacks
            .get(&at(frame.product))
            .map(presentation::picture_view)
    }

    /// The shapes the frame `frame` is the view of draws, where it draws some, with the scope
    /// of the part the frame stands in; `Err` for shapes the slide does not draw again.
    pub(crate) fn of(
        &self,
        frame: &ElementView<'_>,
    ) -> Option<Result<(&FrameShapes<'d>, Scope<'d>), &'static str>> {
        let (shown, scope) = self.entries.get(&at(frame.product))?;
        Some(match shown {
            Shown::Shapes(shapes) => Ok((shapes, scope.clone())),
            Shown::PastSlide => Err(SHAPES_PAST_SLIDE),
        })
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

/// Which of `tree`'s `mc:AlternateContent` holds its child `index` in the chosen `mc:Choice`.
/// The model reads the chosen branch into `tree`'s children and keeps the alternates in the
/// order they stand; an alternate's position counts every declared child, so the group's own
/// properties stand before its shapes.
fn alternate_of(tree: &p::GroupShape, index: usize) -> Option<usize> {
    let before = usize::from(tree.nv_grp_sp_pr.is_some()) + usize::from(tree.grp_sp_pr.is_some());
    let at = before + index;
    let alternates = &tree.unknown.alternates;
    // An alternate whose branch is empty stands where the next element does, before it.
    let last = alternates
        .partition_point(|alt| alt.at <= at)
        .checked_sub(1)?;
    let alternate = &alternates[last];
    (!alternate.chosen_fallback && at < alternate.at + alternate.count).then_some(last)
}

/// The picture in the `mc:Fallback` of `alternate`, which the model keeps as written.
fn fallback_picture(alternate: &Alternate) -> Option<p::Picture> {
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
