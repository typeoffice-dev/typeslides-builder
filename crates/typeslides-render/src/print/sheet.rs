//! The slides that stand on one page being drawn.

use std::mem;

use typecore_draw::{Item, Rect};
use typecore_render::error::RenderError;
use typeslides_model::deck::Deck;

use crate::frame_shapes::FrameDrawings;
use crate::notes::page::pictured_at;
use crate::slide::fields::slide_fields;
use crate::slide::walker::Walker;
use crate::slide::{RenderOptions, Renderer, slide_frame_shapes, slide_items, slide_size};

/// What the charts and diagrams of a page's slides draw, held for as long as the page is drawn.
pub(super) struct Shapes<'a>(Vec<(usize, FrameDrawings<'a>)>);

impl<'a> Shapes<'a> {
    pub(super) fn of(deck: &'a Deck, slides: &[usize]) -> Result<Self, RenderError> {
        slides
            .iter()
            .map(|&index| Ok((index, slide_frame_shapes(deck, index)?)))
            .collect::<Result<_, _>>()
            .map(Shapes)
    }

    /// The slides, each with what draws its elements.
    pub(super) fn walkers(&'a self, options: &RenderOptions<'a>) -> Vec<(usize, Walker<'a>)> {
        self.0
            .iter()
            .map(|(index, shapes)| (*index, Walker::new(Some(shapes), options)))
            .collect()
    }
}

/// The slide at `index` of `deck`, whole, stretched over `at` on the page `r` draws, printing the
/// number and the date it prints alone.
pub(super) fn slide_at<'a>(
    r: &mut Renderer<'a>,
    (deck, index): (&'a Deck, usize),
    walker: &'a Walker<'a>,
    options: &RenderOptions<'a>,
    at: Rect,
) -> Result<Item, RenderError> {
    let content = r.frame_content.replace(walker);
    let fields = r.text.as_mut().map(|text| {
        mem::replace(
            &mut text.fields,
            slide_fields(deck, index, options.timestamp),
        )
    });
    let drawn = slide_items(r, walker, deck, index);
    r.frame_content = content;
    if let (Some(text), Some(fields)) = (r.text.as_mut(), fields) {
        text.fields = fields;
    }
    Ok(Item::Group(pictured_at(drawn?, slide_size(deck), at)?))
}
