//! One element drawn other than as the deck states it: in the colours and the text format a
//! slide show's colour and format effects give it at a time (`docs/design/playback.md`,
//! 「상태를 그리기 목록으로」). The playback asks [`render_element`] for the element's group drawn
//! so, and puts it where the element's group stands in the slide drawn at rest; nothing else of
//! the slide is drawn again.

use typecore_draw::{DisplayList, Item};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{ResolveError, Scope};
use typeslides_model::schema::p;

use super::walker::Walker;
use super::{RenderOptions, Rendered, SlidePart, background, slide_frame_shapes, slide_size, tree};
use crate::deck_resources::DeckResources;
use crate::resolve_failure;
use crate::slide::deck_renderer;
use crate::slide::fields::slide_fields;
use typecore_render::element_style::{Composing, ElementStyle};
use typecore_render::error::RenderError;

/// The element of the slide at `index` that `composing` names, alone, with its words as the
/// edits leave them: [`render_element`] with the element drawn as stated otherwise. What the
/// renderer reckons from the words is reckoned from the words drawn (the rows of a table,
/// grown to the cells' words). What the build writes from the words (the font scale of a body
/// that shrinks to fit, the height of a shape that resizes to its text) is reckoned again the
/// way the build reckons it when [`Composing::refit`] says the build does, and drawn as
/// written otherwise. The position a layout container gives an item and its siblings stays
/// the build's; the commit's build places them again.
///
/// One call lays out the one body and draws the one element; nothing else of the deck or the
/// slide is read but the path of groups down to it, so its cost does not grow with the deck.
///
/// # Errors
///
/// The errors of [`crate::render_slide`].
pub fn render_composing<'a>(
    deck: &'a Deck,
    index: usize,
    composing: &'a Composing<'a>,
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    let as_stated = ElementStyle::default();
    draw_alone(
        deck,
        index,
        composing.key,
        &as_stated,
        Some(composing),
        options,
    )
}

/// The element of the slide at `index` keyed `key` drawn in `style`, alone: a [`Rendered`]
/// whose list holds the element's group, keyed `key`, as the slide drawn with `options` places
/// it inside its parent (its own transform included), with the same faces and the text
/// grouping `options` asks. `None` when the slide's own shape tree holds no element so keyed,
/// or the element draws nothing.
///
/// The work is the element's own drawing and the path of groups down to it; the rest of the
/// slide is not drawn. A shape that shows the slide's background through itself
/// (`@useBgFill`) is drawn over that background, so the background is read too.
///
/// # Errors
///
/// The errors of [`crate::render_slide`].
pub fn render_element<'a>(
    deck: &'a Deck,
    index: usize,
    key: &'a str,
    style: &'a ElementStyle<'a>,
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    draw_alone(deck, index, key, style, None, options)
}

/// [`render_element`] and [`render_composing`]: the element `key` alone, in `style`, its words
/// as `composing` leaves them.
fn draw_alone<'b>(
    deck: &'b Deck,
    index: usize,
    key: &'b str,
    style: &'b ElementStyle<'b>,
    composing: Option<&'b Composing<'b>>,
    options: &RenderOptions<'b>,
) -> Result<Option<Rendered>, RenderError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    let Some(tree) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return Ok(None);
    };
    let (width, height) = slide_size(deck);
    let scope = Scope::slide(deck, index).map_err(resolve_failure)?;
    let frame_shapes = slide_frame_shapes(deck, index)?;
    let walker = Walker::new(Some(&frame_shapes), options);
    let resources = DeckResources::of(deck);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(width, height)?,
        options,
        slide_fields(deck, index, options.timestamp),
    );
    r.frame_content = Some(&walker);
    r.style = Some((key, style));
    r.composing = composing;
    // A shape showing the background through itself (`@useBgFill`) is drawn over it, so the
    // background is drawn (and its items left out) only for an element that holds one.
    let element = key
        .strip_prefix(slide.key.as_str())
        .and_then(|rest| rest.strip_prefix('/'))
        .and_then(|path| element_at(tree, path));
    if element.is_some_and(shows_background) {
        background::draw(&mut r, walker.colour, &scope, Some(tree), width, height)?;
    }
    let part = SlidePart::new(scope, &slide.key, &slide.rels, true);
    let items = tree::draw_tree(&mut r, &walker, &part, tree)?;
    let Some(item) = keyed(items, key) else {
        return Ok(None);
    };
    r.finish(vec![item]).map(Some)
}

/// The element of `tree` at `path`, its index in the tree and then in each group down to it,
/// joined by `.` as the renderer keys it.
fn element_at<'t>(tree: &'t p::GroupShape, path: &str) -> Option<&'t p::GroupShapeChoiceChoice> {
    let mut group = tree;
    let mut found = None;
    for index in path.split('.') {
        let child = group.choice.get(index.parse::<usize>().ok()?)?;
        if let p::GroupShapeChoiceChoice::GrpSp(g) = child {
            group = g;
        }
        found = Some(child);
    }
    found
}

/// Whether `element`, or a shape in it, shows the slide's background through itself.
fn shows_background(element: &p::GroupShapeChoiceChoice) -> bool {
    match element {
        p::GroupShapeChoiceChoice::Sp(s) => s.use_bg_fill == Some(true),
        p::GroupShapeChoiceChoice::GrpSp(g) => g.choice.iter().any(shows_background),
        _ => false,
    }
}

/// The item keyed `key` among `items` and the groups inside them.
pub(super) fn keyed(items: Vec<Item>, key: &str) -> Option<Item> {
    for item in items {
        let Item::Group(group) = item else {
            continue;
        };
        if group.key.as_ref().is_some_and(|k| k.as_str() == key) {
            return Some(Item::Group(group));
        }
        if let Some(found) = keyed(group.items, key) {
            return Some(found);
        }
    }
    None
}
