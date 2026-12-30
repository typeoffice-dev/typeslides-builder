//! What the presentation keeps while it walks a slide's shape trees: the shapes and pictures
//! it converted of the slide's graphic frames, what the slide's ink may still cost, and the
//! cells of the table drawn last, which its frame's record takes.

use std::cell::{Cell, RefCell};

use typecore_draw::{Affine, Item};
use typecore_model::element::ElementView;
use typecore_render::error::RenderError;
use typeslides_model::element::presentation;

use super::tree::{draw_child, draw_children};
use super::{Part, Place, RenderOptions, Renderer, SlidePart};
use crate::diagram_whole::DiagramWhole;
use crate::frame_shapes::{FrameDrawings, FrameShapes};
use crate::grayscale::ColourMode;
use crate::ink::InkBudget;
use typecore_render::boxes::edit::CellFrame;
use typecore_render::effects::group::{GroupPlace, is_cast_together};
use typecore_render::frame_content::FrameContent;

/// The presentation's state of one slide being walked.
pub(crate) struct Walker<'a> {
    /// The shapes and pictures converted of the slide's graphic frames.
    pub frames: Option<&'a FrameDrawings<'a>>,
    /// What the slide's ink may still cost to read and to draw.
    pub ink: Cell<InkBudget>,
    /// The cells of the table drawn last, for its frame's record.
    cells: RefCell<Option<(String, Vec<CellFrame>)>>,
    /// Whether the slide is drawn in colour or in grayscale ([`ColourMode`]).
    pub colour: ColourMode,
    /// Whether ink is left undrawn ([`RenderOptions::hide_ink`]).
    pub hide_ink: bool,
}

impl<'a> Walker<'a> {
    /// The walk of a slide whose graphic frames hold `frames`, drawn in the colour mode and
    /// with the ink `options` ask for.
    pub(crate) fn new(frames: Option<&'a FrameDrawings<'a>>, options: &RenderOptions<'_>) -> Self {
        Walker {
            frames,
            ink: Cell::new(InkBudget::FULL),
            cells: RefCell::new(None),
            colour: options.colour,
            hide_ink: options.hide_ink,
        }
    }

    /// Keeps the cells of the table `key` for its frame's record, when edit geometry is
    /// asked for.
    pub(crate) fn record_cells(
        &self,
        r: &Renderer<'a>,
        key: &str,
        cells: impl FnOnce() -> Vec<CellFrame>,
    ) {
        if r.records_elements {
            *self.cells.borrow_mut() = Some((key.to_owned(), cells()));
        }
    }

    /// The cells kept for the element `key`; none for any other.
    pub(crate) fn cells_of(&self, key: &str) -> Vec<CellFrame> {
        match self.cells.borrow_mut().take() {
            Some((kept, cells)) if kept == key => cells,
            _ => Vec::new(),
        }
    }
}

impl<'a> Walker<'a> {
    /// The shapes of a diagram at `place`, in the scene the diagram states of itself, between its
    /// background and its outline.
    fn whole_diagram(
        &self,
        r: &mut Renderer<'a>,
        part: &SlidePart<'a>,
        place: &Place<'a>,
        shapes: &'a FrameShapes<'a>,
        whole: &'a DiagramWhole<'a>,
        key: &str,
    ) -> Result<Vec<Item>, RenderError> {
        let mut items = Vec::new();
        if let Some(background) = &whole.background {
            let ground = part.with_rels(whole.background_rels);
            let key = format!("{key}background");
            items.extend(draw_child(r, self, &ground, place, background, &key)?);
        }
        let in_scene = Place {
            scene: whole.scene_on(place.to_page),
            ..place.clone()
        };
        let tree = &shapes.tree;
        items.extend(draw_children(r, self, part, &in_scene, tree, key, false)?);
        if let Some(outline) = &whole.outline {
            let key = format!("{key}outline");
            items.extend(draw_child(r, self, part, place, outline, &key)?);
        }
        Ok(items)
    }
}

impl<'a> FrameContent<'a> for Walker<'a> {
    fn shapes(
        &self,
        r: &mut Renderer<'a>,
        part: &Part<'a>,
        place: &Place<'a>,
        frame: &ElementView<'a>,
        to_page: Affine,
        key: &str,
    ) -> Result<Option<Vec<Item>>, RenderError> {
        let (shapes, scope) = match self.frames.and_then(|all| all.of(frame)) {
            None => return Ok(None),
            Some(Ok(shown)) => shown,
            Some(Err(past)) => {
                r.not_drawn(key, past)?;
                return Ok(Some(Vec::new()));
            }
        };
        let shapes_part = SlidePart::of_frame(part, shapes, scope);
        let view = presentation::group_view(&shapes.tree);
        let mut shapes_place = Place {
            to_page,
            ancestors: vec![view],
            stroke_scale: place.stroke_scale,
            scene: None,
            grouped: false,
        };
        let Some(whole) = &shapes.whole else {
            let tree = &shapes.tree;
            return draw_children(r, self, &shapes_part, &shapes_place, tree, key, false).map(Some);
        };
        shapes_place.grouped = is_cast_together(&view, &shapes_place);
        let effects = r.enter_group(&shapes_part, &view)?;
        let items = self.whole_diagram(r, &shapes_part, &shapes_place, shapes, whole, key)?;
        let Some(effects) = effects else {
            return Ok(Some(items));
        };
        let bounds = &whole.bounds;
        let at = GroupPlace {
            frame: bounds,
            inner: Affine::translate(-bounds.x, -bounds.y),
            to_page,
        };
        r.leave_group(effects, at, key.trim_end_matches('/'), items)
            .map(Some)
    }

    fn fallback(&self, frame: &ElementView<'a>) -> Option<ElementView<'a>> {
        self.frames.and_then(|all| all.fallback(frame))
    }
}
