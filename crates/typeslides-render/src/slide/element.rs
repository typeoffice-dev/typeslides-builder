//! One element drawn other than as the deck states it: in the colours and the text format a
//! slide show's colour and format effects give it at a time (`docs/design/playback.md`,
//! 「상태를 그리기 목록으로」). The playback asks [`render_element`] for the element's group drawn
//! so, and puts it where the element's group stands in the slide drawn at rest; nothing else of
//! the slide is drawn again. The elements drawn again for one position come from one
//! [`SlideElements`], which draws them out of what one page may take.

use typecore_draw::{DisplayList, Item};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{ResolveError, Scope};
use typeslides_model::schema::p;

use super::walker::Walker;
use super::{
    RenderOptions, Rendered, Renderer, SlidePart, background, slide_frame_shapes, slide_size, tree,
};
use crate::deck_resources::DeckResources;
use crate::frame_shapes::FrameDrawings;
use crate::ink::InkBudget;
use crate::resolve_failure;
use crate::slide::deck_renderer;
use crate::slide::fields::slide_fields;
use typecore_render::element_style::{Composing, ElementStyle};
use typecore_render::error::RenderError;
use typecore_render::renderer::PageLeft;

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
    SlideElements::new(deck, index, options).draw_with(composing.key, &as_stated, Some(composing))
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
    SlideElements::new(deck, index, options).draw(key, style)
}

/// The elements of one slide drawn alone, one after another, each in a style of its own
/// ([`render_element`]).
///
/// They take together what one page may: its amounts of text, geometry, chart points, solids and
/// models, the pictures it opens, its ink and the drawing parts its frames show. An element drawn
/// after those are spent is drawn as the page draws one then.
pub struct SlideElements<'a> {
    deck: &'a Deck,
    index: usize,
    options: RenderOptions<'a>,
    /// The shapes of the slide's frames, converted with the first element drawn.
    frames: Option<FrameDrawings<'a>>,
    /// What the elements drawn before left; none before the first.
    left: Option<(PageLeft, InkBudget)>,
}

impl<'a> SlideElements<'a> {
    /// The elements of the slide at `index` of `deck`, drawn with `options`.
    #[must_use]
    pub fn new(deck: &'a Deck, index: usize, options: &RenderOptions<'a>) -> Self {
        Self {
            deck,
            index,
            options: *options,
            frames: None,
            left: None,
        }
    }

    /// The element keyed `key` drawn in `style` ([`render_element`]).
    ///
    /// # Errors
    ///
    /// The errors of [`crate::render_slide`].
    pub fn draw(
        &mut self,
        key: &str,
        style: &ElementStyle<'_>,
    ) -> Result<Option<Rendered>, RenderError> {
        self.draw_with(key, style, None)
    }

    fn draw_with(
        &mut self,
        key: &str,
        style: &ElementStyle<'_>,
        composing: Option<&Composing<'_>>,
    ) -> Result<Option<Rendered>, RenderError> {
        let frames = match self.frames.take() {
            Some(frames) => frames,
            None => slide_frame_shapes(self.deck, self.index)?,
        };
        let frames = self.frames.insert(frames);
        let element = Alone {
            key,
            style,
            composing,
        };
        draw_alone(
            (self.deck, self.index),
            element,
            &self.options,
            frames,
            &mut self.left,
        )
    }
}

/// An element drawn alone: its key, the style it is drawn in and its words as edits leave them.
#[derive(Clone, Copy)]
struct Alone<'b> {
    key: &'b str,
    style: &'b ElementStyle<'b>,
    composing: Option<&'b Composing<'b>>,
}

/// `element` of the slide drawn out of what is `left` of the page's amounts, which then holds what
/// it leaves, whether it is drawn or not.
fn draw_alone<'b>(
    (deck, index): (&'b Deck, usize),
    element: Alone<'b>,
    options: &RenderOptions<'b>,
    frames: &'b FrameDrawings<'b>,
    left: &mut Option<(PageLeft, InkBudget)>,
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
    let walker = Walker::new(Some(frames), options);
    let resources = DeckResources::of(deck);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(width, height)?,
        options,
        slide_fields(deck, index, options.timestamp),
    );
    if let Some((page, ink)) = left.take() {
        r.go_on_from(page);
        walker.ink.set(ink);
    }
    r.frame_content = Some(&walker);
    r.style = Some((element.key, element.style));
    r.composing = element.composing;
    let items = background_beneath(&mut r, &walker, &scope, (&slide.key, tree), element.key)
        .and_then(|()| {
            let part = SlidePart::new(scope, &slide.key, &slide.rels, true);
            tree::draw_tree(&mut r, &walker, &part, tree)
        });
    *left = Some((r.left(), walker.ink.get()));
    let Some(item) = keyed(items?, element.key) else {
        return Ok(None);
    };
    r.finish(vec![item]).map(Some)
}

/// Draws the background a shape that shows it through itself (`@useBgFill`) is drawn over, its
/// items left out, where the element keyed `key` of `tree`, the shape tree of the slide keyed
/// `slide`, holds such a shape.
fn background_beneath<'b>(
    r: &mut Renderer<'b>,
    walker: &Walker<'b>,
    scope: &Scope<'b>,
    (slide, tree): (&str, &'b p::GroupShape),
    key: &str,
) -> Result<(), RenderError> {
    let element = key
        .strip_prefix(slide)
        .and_then(|rest| rest.strip_prefix('/'))
        .and_then(|path| element_at(tree, path));
    if element.is_some_and(shows_background) {
        let bounds = r.list.bounds();
        background::draw(
            r,
            walker.colour,
            scope,
            Some(tree),
            bounds.width,
            bounds.height,
        )?;
    }
    Ok(())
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
