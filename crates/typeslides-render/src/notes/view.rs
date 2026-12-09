//! A slide's notes page as the notes page view shows it (PowerPoint 16.114에서 측정): one page
//! per slide, the page drawn as printed, but the whole note kept in the body placeholder, its
//! lines running on past the page's foot when it is longer than the placeholder, where
//! printing goes on to further pages.

use typecore_render::error::RenderError;
use typecore_render::geometry::Geometry;
use typecore_render::text::{TextState, measuring};
use typecore_render::transform::Frame;
use typecore_text::body::{MeasureConstraint, TextRequest};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_text::applied::{deck_kinsoku, shape_text_body};

use super::page::{Pages, draw_notes};
use crate::slide::fields::slide_fields;
use crate::slide::{RenderOptions, Rendered};

/// The notes page of the slide at `index` of `deck` as the notes page view shows it: the
/// printed page with the whole note in its body. The list is as wide as the page and as tall
/// as the page or the note's foot, whichever is lower; below the page it draws the note
/// alone.
///
/// # Errors
///
/// the errors of [`super::render_notes_page`].
pub fn render_notes_view(
    deck: &Deck,
    index: usize,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let mut pages = draw_notes(deck, index, options, Pages::Viewed)?;
    // A viewed page is one page.
    Ok(pages.swap_remove(0))
}

/// Where the words of the body placeholder `body` end, in px from the page's top: its box's
/// top, its top inset, the lines' height and its bottom inset. The box's foot where no fonts
/// are given to measure the words with, or the box has no place.
pub(super) fn body_foot(
    deck: &Deck,
    scope: &Scope<'_>,
    body: &p::Shape,
    options: &RenderOptions<'_>,
    index: usize,
) -> Result<f64, RenderError> {
    let Some(xfrm) = scope.transform(Placed::Shape(body)) else {
        return Ok(0.0);
    };
    let frame = Frame::of(xfrm.value);
    let foot = frame.y + frame.h;
    let Some(fonts) = options.text else {
        return Ok(foot);
    };
    let Some(text) = shape_text_body(scope, body)? else {
        return Ok(foot);
    };
    let state = TextState::new(
        fonts,
        deck_kinsoku(&deck.presentation),
        slide_fields(deck, index, options.timestamp),
    );
    let applied = scope.shape_properties(body);
    let geometry = Geometry::of(applied.geometry.as_ref().map(|g| g.value));
    let (l, t, r, b) = geometry.text_insets(frame.w, frame.h);
    let mut request = TextRequest::of_body(&text);
    request.insets.left += l;
    request.insets.top += t;
    request.insets.right += r;
    request.insets.bottom += b;
    let inset = request.insets;
    let measured = measuring(&state, &scope.theme(), |ctx| {
        ctx.measure_text(
            &request,
            MeasureConstraint {
                width: Some((frame.w - inset.left - inset.right).max(0.0)),
                height: None,
            },
        )
    });
    Ok(foot.max(frame.y + inset.top + measured.height + inset.bottom))
}
