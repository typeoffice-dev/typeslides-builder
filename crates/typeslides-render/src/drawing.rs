//! A slide drawn with what its text was drawn in: the families drawn in another face and the
//! groups of the app set the slide waits for, known per slide from the drawing itself.
//!
//! The drawing records on the thread that makes it ([`DrawingFonts::recording`]), whatever
//! chain [`RenderOptions::text`] lends it, so two slides drawn at once through one chain keep
//! apart, and an edit that redraws one slide makes that slide's answer again and no other.
//! [`crate::render_slide`] is this drawing with the answer left out.
//!
//! **A slide whose text asks for a face whose file has not arrived is not shown.** Drawn
//! with the face that answers next, its lines would break elsewhere than in the face the
//! deck names, so [`draw_slide`] answers [`SlideDrawing::Waiting`] with the groups it waits
//! for in place of the drawing (`docs/design/viewer.md`, 「글꼴 받기 확인」).

use typecore_font::DrawingFonts;
use typeslides_model::deck::Deck;

use crate::slide::{RenderOptions, Rendered, draw};
use typecore_render::error::RenderError;

/// A slide as [`draw_slide`] answers it.
#[derive(Debug)]
pub enum SlideDrawing {
    /// The slide, drawn in the faces its text names or in what stands for them.
    Drawn {
        /// The drawing, boxed: it is many times the size of what a waiting slide answers.
        rendered: Box<Rendered>,
        /// What its text was drawn in.
        fonts: DrawingFonts,
    },
    /// The slide's text asked for faces whose files have not arrived ([`DrawingFonts::waiting`]):
    /// it is not drawn in another face, and is drawn once they arrive.
    Waiting(DrawingFonts),
}

impl SlideDrawing {
    /// What the slide's text was drawn in, or asked for and waits for.
    #[must_use]
    pub fn fonts(&self) -> &DrawingFonts {
        match self {
            Self::Drawn { fonts, .. } | Self::Waiting(fonts) => fonts,
        }
    }
}

/// The slide at `index` drawn with `options`, with what its text was drawn in.
///
/// # Errors
///
/// The errors of [`crate::render_slide`] but [`RenderError::Waiting`], which this answers as
/// [`SlideDrawing::Waiting`].
pub fn draw_slide(
    deck: &Deck,
    index: usize,
    options: &RenderOptions<'_>,
) -> Result<SlideDrawing, RenderError> {
    let (rendered, fonts) = DrawingFonts::recording(|| draw(deck, index, options));
    let rendered = rendered?;
    Ok(if fonts.waits() {
        SlideDrawing::Waiting(fonts)
    } else {
        SlideDrawing::Drawn {
            rendered: Box::new(rendered),
            fonts,
        }
    })
}
