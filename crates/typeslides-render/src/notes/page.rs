//! A slide's notes page drawn the way PowerPoint prints it: from the notes
//! master and the notes page's own shapes, with the picture of the slide in
//! the slide image placeholder (SlideGlance 1's `notes_page.rs`).
//!
//! What PowerPoint 16.113 for Mac prints, read from its notes pages of
//! SlideGlance 1's `SlideGlance/slideglance:testing/corpus/decks/probes/notes.pptx` and
//! `notes-master.pptx`:
//!
//! - The notes master's background and its shapes that are not placeholders
//!   are drawn on every page.
//! - A page draws the placeholders it holds and no others: the header, date
//!   and footer show only on a page holding a placeholder of that type,
//!   whatever the master's `p:hf` says.
//! - A placeholder takes the master placeholder's outline and fill where it
//!   states none (`typeslides_model::resolve`, shape properties).
//! - A slide with no notes page is printed with the master's slide image and
//!   slide number placeholders.
//! - The slide image is the slide drawn whole, scaled into the placeholder's
//!   box, under the placeholder's outline.
//! - A note longer than its body placeholder goes on to further pages. A
//!   further page holds the page's other placeholders and no slide image,
//!   and its body keeps the placeholder's left and width and runs from
//!   0.75 in below the page's top to 0.75 in above its bottom. A line goes to
//!   the next page when its room in the block does not end above the box's
//!   bottom inset, and a paragraph broken across pages continues there with
//!   no space before it and no bullet.

use std::borrow::Cow;
use std::collections::BTreeMap;

use typecore_draw::{
    Affine, Clip, DisplayList, EdgeMode, FillRule, Group, Item, NodeKey, Path, Rect,
};
use typecore_model::schema::a;
use typecore_ooxml::Element;
use typecore_ooxml::value::Emu;
use typecore_text::body::TextRequest;
use typeslides_model::deck::{Deck, NotesMaster};
use typeslides_model::element::presentation;
use typeslides_model::page_master::default_notes_master_of;
use typeslides_model::resolve::{NOTES_MASTER_KEY, Placed, ResolveError, Scope};
use typeslides_model::schema::p;
use typeslides_text::applied::{deck_kinsoku, shape_text_body};

use super::split::split;
use crate::deck_resources::DeckResources;
use crate::resolve_failure;
use crate::slide::deck_renderer;
use crate::slide::fields::slide_fields;
use crate::slide::walker::Walker;
use crate::slide::{
    Place, RenderOptions, Rendered, Renderer, SlidePart, draw_background, draw_child, draw_tree,
    is_hidden, slide_frame_shapes, slide_items, slide_size, top_place,
};
use typecore_render::element_style::Composing;
use typecore_render::error::{ProductError, RenderError};
use typecore_render::geometry::Geometry;
use typecore_render::shape;
use typecore_render::text::{TextState, measuring};
use typecore_render::transform::Frame;
use typecore_render::units::{EMU_PER_PX, px};

/// 7.5 in by 10 in, PowerPoint's default `p:notesSz`, in EMU.
pub(super) const DEFAULT_NOTES_SIZE_EMU: (i64, i64) = (6_858_000, 9_144_000);

/// Where a further page's body starts below the top and ends above the
/// bottom, in EMU: 0.75 in.
const FURTHER_PAGE_MARGIN_EMU: i64 = 685_800;

/// How many pages one note may take; a note needing more is cut there
/// rather than paging on a body that can never fit.
const MAX_PAGES: usize = 200;

/// How many of a page's slide image placeholders the slide is drawn in: each draws all of it
/// again, where PowerPoint writes one on a page. The rest are drawn as their frame alone.
const MAX_SLIDE_IMAGES: usize = 16;

/// The slide in a placeholder past [`MAX_SLIDE_IMAGES`].
const SLIDE_PAST_PAGE: &str =
    "the slide in a slide image placeholder past those a page draws it in";

/// The notes page size (`p:notesSz`), in px: the page the notes page view fits to the window.
pub fn notes_size(deck: &Deck) -> (f64, f64) {
    let size = deck.presentation.notes_sz.as_deref();
    (
        px(size
            .and_then(|s| s.cx)
            .map_or(DEFAULT_NOTES_SIZE_EMU.0, |e| e.0)),
        px(size
            .and_then(|s| s.cy)
            .map_or(DEFAULT_NOTES_SIZE_EMU.1, |e| e.0)),
    )
}

/// The body placeholder of a notes page's shape tree, with its place in the tree.
pub(super) fn body_of(tree: &p::GroupShape) -> Option<(usize, &p::Shape)> {
    tree.choice.iter().enumerate().find_map(|(i, c)| match c {
        p::GroupShapeChoiceChoice::Sp(s)
            if placeholder_type(c) == Some(p::PlaceholderType::Body) =>
        {
            Some((i, s.as_ref()))
        }
        _ => None,
    })
}

/// The placeholder type of a top-level shape.
fn placeholder_type(child: &p::GroupShapeChoiceChoice) -> Option<p::PlaceholderType> {
    match child {
        p::GroupShapeChoiceChoice::Sp(s) => Placed::Shape(s)
            .placeholder()
            .map(|ph| ph.type_.clone().unwrap_or(p::PlaceholderType::Obj)),
        _ => None,
    }
}

/// The notes page of the slide at `index` of `deck`, drawn at the notes
/// page's size: one page, and more where the note is longer than its body
/// placeholder. Fields print as they do on the slide.
///
/// # Errors
///
/// a [`RenderError::Product`] failure to resolve when the slide is not in the deck or the deck
/// has no notes master, and the errors of [`crate::render_slide`].
pub fn render_notes_page(
    deck: &Deck,
    index: usize,
    options: &RenderOptions<'_>,
) -> Result<Vec<Rendered>, RenderError> {
    draw_notes(deck, index, options, Pages::Printed)
}

/// How a notes page's body is laid out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pages {
    /// As printed: a note past its body placeholder goes on to further pages.
    Printed,
    /// As the notes page view shows it: one page, the whole note in the body, running
    /// past the page's foot when it is longer, and the list as tall as what it draws.
    Viewed,
}

/// The pages of the slide at `index`'s notes, laid out as `pages` asks.
pub(super) fn draw_notes(
    deck: &Deck,
    index: usize,
    options: &RenderOptions<'_>,
    pages_as: Pages,
) -> Result<Vec<Rendered>, RenderError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    let master = notes_master(deck)?;
    let master = master.as_ref();
    let master_scope = Scope::notes_master_of(deck, master);
    let scope = match &slide.notes {
        Some(_) => Scope::notes_under(deck, index, master).map_err(resolve_failure)?,
        None => master_scope.clone(),
    };
    let page_key = format!("notes:{}", slide.key);
    let master_tree = master
        .master
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref());
    let page_tree = slide
        .notes
        .as_ref()
        .and_then(|n| n.notes.c_sld.as_deref())
        .and_then(|c| c.sp_tree.as_deref());
    let page_rels = slide.notes.as_ref().map_or(&[][..], |n| &n.rels[..]);

    // The body's pages, as owned shapes each holding its page's paragraphs.
    let body = page_tree.and_then(body_of);
    let bodies = match (body, pages_as) {
        (Some((_, shape)), Pages::Printed) => paginate(deck, &scope, shape, options, index)?,
        (Some((_, shape)), Pages::Viewed) => vec![Some(shape.clone())],
        (None, _) => vec![None],
    };
    // The slide image placeholders, drawn as their frame alone.
    let images = page_tree
        .or(master_tree)
        .map(slide_images)
        .unwrap_or_default();

    let (width, height) = notes_size(deck);
    // The view's list reaches the foot of the note when it runs past the page.
    let drawn_height = match (body, pages_as) {
        (Some((_, shape)), Pages::Viewed) => height.max(super::view::body_foot(
            deck,
            &scope,
            shape,
            &[],
            options,
            index,
        )?),
        _ => height,
    };
    let slide_shapes = slide_frame_shapes(deck, index)?;
    let mut pages = Vec::with_capacity(bodies.len());
    for (page, body_shape) in bodies.iter().enumerate() {
        // The slide image draws the slide's charts with their user shapes.
        let walker = Walker::new(Some(&slide_shapes), options);
        let resources = DeckResources::of(deck);
        let mut r = deck_renderer(
            deck,
            &resources,
            scope.palette()?,
            DisplayList::new(width, drawn_height)?,
            options,
            slide_fields(deck, index, options.timestamp),
        );
        r.frame_content = Some(&walker);
        let mut items = draw_background(&mut r, walker.colour, &scope, page_tree, width, height)?;
        let master_part =
            SlidePart::new(scope.master_under(), NOTES_MASTER_KEY, &master.rels, false);
        if let Some(tree) = master_tree
            && scope.shows_master_shapes().value
        {
            items.extend(draw_tree(&mut r, &walker, &master_part, tree)?);
        }
        let first = page == 0;
        match page_tree {
            Some(tree) => {
                let part = SlidePart::new(scope.clone(), &page_key, page_rels, true);
                let place = top_place(tree);
                for (i, child) in tree.choice.iter().enumerate() {
                    if is_hidden(child) {
                        continue;
                    }
                    let key = format!("{page_key}/{i}");
                    if let Some(image) = images.get(&i) {
                        if first {
                            items.extend(slide_image(
                                &mut r,
                                &walker,
                                (deck, index),
                                &part,
                                &place,
                                image,
                                &key,
                            )?);
                        }
                    } else if body.is_some_and(|(at, _)| at == i) {
                        if let Some(shape) = body_shape {
                            items.extend(shape::draw(
                                &mut r,
                                &part,
                                &place,
                                &presentation::shape_view(shape),
                                &|f| shape.walk(f),
                                &key,
                            )?);
                        }
                    } else {
                        items.extend(draw_child(&mut r, &walker, &part, &place, child, &key)?);
                    }
                }
            }
            None => {
                // A slide with no notes page: the master's slide image and
                // slide number.
                // The master's placeholders are drawn as the page's own: the page has none.
                let part =
                    SlidePart::new(master_scope.clone(), NOTES_MASTER_KEY, &master.rels, true);
                if let Some(tree) = master_tree {
                    let place = top_place(tree);
                    for (i, child) in tree.choice.iter().enumerate() {
                        if is_hidden(child) {
                            continue;
                        }
                        let key = format!("{NOTES_MASTER_KEY}/{i}");
                        if let Some(image) = images.get(&i) {
                            items.extend(slide_image(
                                &mut r,
                                &walker,
                                (deck, index),
                                &part,
                                &place,
                                image,
                                &key,
                            )?);
                        } else if placeholder_type(child) == Some(p::PlaceholderType::SldNum) {
                            items.extend(draw_child(&mut r, &walker, &part, &place, child, &key)?);
                        }
                    }
                }
            }
        }
        pages.push(r.finish(items)?);
    }
    Ok(pages)
}

/// The notes master `deck`'s notes pages are drawn under: its own, or PowerPoint's default one
/// for a deck with none, as PowerPoint shows them.
pub(crate) fn notes_master(deck: &Deck) -> Result<Cow<'_, NotesMaster>, RenderError> {
    match &deck.notes_master {
        Some(master) => Ok(Cow::Borrowed(master)),
        None => default_notes_master_of(deck)
            .map(Cow::Owned)
            .map_err(|e| RenderError::Product(ProductError::new("the default notes master", e))),
    }
}

/// The body placeholder of the notes page of the slide at `index`, alone, keyed as the page
/// keys it and placed where the page draws it, with its words as `composing` leaves them;
/// `None` when `composing` names no body placeholder of the page. The page's list is as wide
/// and as tall as the view's.
///
/// One call lays out the one body; nothing else of the deck or the page is drawn, so its cost
/// does not grow with the deck.
pub(super) fn draw_notes_body<'a>(
    deck: &'a Deck,
    index: usize,
    composing: &'a Composing<'a>,
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    let Some(notes) = &slide.notes else {
        return Ok(None);
    };
    let Some(tree) = notes
        .notes
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return Ok(None);
    };
    let page_key = format!("notes:{}", slide.key);
    let Some((i, body)) = body_of(tree) else {
        return Ok(None);
    };
    let key = format!("{page_key}/{i}");
    if composing.key != key || composing.cell.is_some() {
        return Ok(None);
    }
    let master = notes_master(deck)?;
    let scope = Scope::notes_under(deck, index, master.as_ref()).map_err(resolve_failure)?;
    let (width, height) = notes_size(deck);
    let drawn_height = height.max(super::view::body_foot(
        deck,
        &scope,
        body,
        composing.edits,
        options,
        index,
    )?);
    let resources = DeckResources::of(deck);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(width, drawn_height)?,
        options,
        slide_fields(deck, index, options.timestamp),
    );
    r.composing = Some(composing);
    let part = SlidePart::new(scope, &page_key, &notes.rels, true);
    let place = top_place(tree);
    let Some(item) = shape::draw(
        &mut r,
        &part,
        &place,
        &presentation::shape_view(body),
        &|f| body.walk(f),
        &key,
    )?
    else {
        return Ok(None);
    };
    r.finish(vec![item]).map(Some)
}

/// A slide image placeholder of a page.
pub(crate) struct SlideImage {
    /// The placeholder as its frame alone: no fill and no words.
    frame: p::Shape,
    /// Whether the slide is drawn in it ([`MAX_SLIDE_IMAGES`]).
    shows: bool,
}

/// The slide image placeholders of `tree`, by their place in it.
pub(crate) fn slide_images(tree: &p::GroupShape) -> BTreeMap<usize, SlideImage> {
    let frames = tree.choice.iter().enumerate().filter_map(|(i, c)| match c {
        p::GroupShapeChoiceChoice::Sp(s)
            if placeholder_type(c) == Some(p::PlaceholderType::SldImg) =>
        {
            let mut frame = s.as_ref().clone();
            frame.tx_body = None;
            let sp_pr = frame.sp_pr.get_or_insert_with(Box::default);
            sp_pr.choice_2 = Some(a::ShapePropertiesChoice2Choice::NoFill(Box::default()));
            Some((i, frame))
        }
        _ => None,
    });
    frames
        .enumerate()
        .map(|(nth, (i, frame))| {
            let shows = nth < MAX_SLIDE_IMAGES;
            (i, SlideImage { frame, shows })
        })
        .collect()
}

/// The slide at `index` of `deck` drawn into the slide image placeholder `image`
/// ([`picture_in`]).
fn slide_image<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    (deck, index): (&'a Deck, usize),
    part: &SlidePart<'a>,
    place: &Place<'a>,
    image: &'a SlideImage,
    key: &str,
) -> Result<Vec<Item>, RenderError> {
    picture_in(r, (part, place, image, key), slide_size(deck), |r| {
        slide_items(r, walker, deck, index)
    })
}

/// What `draw` draws at a page of `size`, scaled whole into the box of the slide image
/// placeholder `image` of `part`, placed by `place` and keyed `key`, cut to that page, then the
/// frame's outline over it.
///
/// What is drawn is a picture on the page: none of its elements is an element of the page, so
/// nothing of it is recorded (no edit geometry, no placed words, no ranges, units or chart
/// parts) and none of its groups is keyed. A press on it reaches the placeholder.
pub(crate) fn picture_in<'a>(
    r: &mut Renderer<'a>,
    (part, place, image, key): (&SlidePart<'a>, &Place<'a>, &'a SlideImage, &str),
    (sw, sh): (f64, f64),
    draw: impl FnOnce(&mut Renderer<'a>) -> Result<Vec<Item>, RenderError>,
) -> Result<Vec<Item>, RenderError> {
    let frame = &image.frame;
    let Some(xfrm) = part.scope.transform(Placed::Shape(frame)) else {
        return Ok(Vec::new());
    };
    let at = Frame::of(xfrm.value);
    let mut out = Vec::new();
    if !image.shows {
        r.not_drawn(key, SLIDE_PAST_PAGE)?;
    }
    let pictured = image.shows && sw > 0.0 && sh > 0.0;
    if pictured {
        let records = (
            r.records_text,
            r.records_elements,
            r.text_ranges,
            r.text_units,
            r.graphic_parts,
        );
        r.records_text = false;
        r.records_elements = false;
        r.text_ranges = false;
        r.text_units = false;
        r.graphic_parts = false;
        let drawn = draw(r);
        (
            r.records_text,
            r.records_elements,
            r.text_ranges,
            r.text_units,
            r.graphic_parts,
        ) = records;
        let mut picture = pictured_at(drawn?, (sw, sh), Rect::new(at.x, at.y, at.w, at.h))?;
        picture.key = Some(NodeKey::new(format!("{key}/slide"))?);
        out.push(Item::Group(picture));
    }
    out.extend(shape::draw(
        r,
        part,
        place,
        &presentation::shape_view(frame),
        &|f| frame.walk(f),
        key,
    )?);
    if pictured {
        r.record_painted(key);
    }
    Ok(out)
}

/// The page of `size` that `items` draw, stretched over `at` and cut to the page, none of its
/// groups keyed: a picture of it on another page.
pub(crate) fn pictured_at(
    mut items: Vec<Item>,
    (width, height): (f64, f64),
    at: Rect,
) -> Result<Group, RenderError> {
    unkeyed(&mut items);
    let mut picture = Group::new(items);
    picture.transform =
        Affine::translate(at.x, at.y).then(Affine::scale(at.width / width, at.height / height));
    picture.clip = Some(Clip {
        path: Path::rect(Rect::new(0.0, 0.0, width, height))?,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    Ok(picture)
}

/// `items` with no group keyed, at any depth.
fn unkeyed(items: &mut [Item]) {
    for item in items {
        match item {
            Item::Group(g) => {
                g.key = None;
                unkeyed(&mut g.items);
            }
            Item::Warp(w) => {
                let source = w.source_mut();
                source.key = None;
                unkeyed(&mut source.items);
            }
            Item::Path(_) | Item::Glyphs(_) | Item::Picture(_) => {}
        }
    }
}

/// The body placeholder `body` as one shape per page, each holding the
/// paragraphs its page shows; a single page holding the body as it is where
/// no fonts are given to measure it with.
fn paginate<'a>(
    deck: &'a Deck,
    scope: &Scope<'a>,
    body: &p::Shape,
    options: &RenderOptions<'a>,
    index: usize,
) -> Result<Vec<Option<p::Shape>>, RenderError> {
    let Some(fonts) = options.text else {
        return Ok(vec![Some(body.clone())]);
    };
    let state = TextState::new(
        fonts,
        deck_kinsoku(&deck.presentation),
        slide_fields(deck, index, options.timestamp),
    );
    let page_height = notes_size(deck).1;
    let mut pages = Vec::new();
    let mut current = body.clone();
    loop {
        let Some(cut) = overflow(scope, &state, &current)? else {
            pages.push(Some(current));
            break;
        };
        let Some(xfrm) = scope
            .transform(Placed::Shape(&current))
            .map(|x| x.value.clone())
        else {
            pages.push(Some(current));
            break;
        };
        let measured = shape_text_body(scope, &current)?
            .map(|b| b.paragraphs)
            .unwrap_or_default();
        let paragraphs = current
            .tx_body
            .as_deref()
            .map(|b| b.p.clone())
            .unwrap_or_default();
        let (kept, rest) = split(&paragraphs, &measured, cut);
        let mut next = current.clone();
        set_paragraphs(&mut current, kept);
        pages.push(Some(current));
        if pages.len() >= MAX_PAGES {
            break;
        }
        set_paragraphs(&mut next, rest);
        next.sp_pr.get_or_insert_with(Box::default).xfrm = Some(Box::new(further_box(
            xfrm,
            (page_height * EMU_PER_PX).round() as i64,
        )));
        current = next;
    }
    Ok(pages)
}

/// Where `shape`'s words first run past its box; `None` when they fit.
fn overflow(
    scope: &Scope<'_>,
    state: &TextState<'_>,
    shape: &p::Shape,
) -> Result<Option<(usize, usize)>, RenderError> {
    let Some(xfrm) = scope.transform(Placed::Shape(shape)) else {
        return Ok(None);
    };
    let Some(text) = shape_text_body(scope, shape)? else {
        return Ok(None);
    };
    let frame = Frame::of(xfrm.value);
    let applied = scope.shape_properties(shape);
    let geometry = Geometry::of(applied.geometry.as_ref().map(|g| g.value));
    let (l, t, rr, b) = geometry.text_insets(frame.w, frame.h);
    let mut request = TextRequest::of_body(&text);
    request.insets.left += l;
    request.insets.top += t;
    request.insets.right += rr;
    request.insets.bottom += b;
    Ok(measuring(state, &scope.theme(), |ctx| {
        ctx.first_line_past(&request, frame.w, frame.h)
    }))
}

/// `xfrm` moved to a further page: its left and width kept, its top 0.75 in
/// below the page's and its foot 0.75 in above the page's.
fn further_box(mut xfrm: a::Transform2D, page_height: i64) -> a::Transform2D {
    let off = xfrm.off.get_or_insert_with(Box::default);
    off.y = Some(Emu(FURTHER_PAGE_MARGIN_EMU));
    let ext = xfrm.ext.get_or_insert_with(Box::default);
    ext.cy = Some(Emu((page_height - 2 * FURTHER_PAGE_MARGIN_EMU).max(0)));
    xfrm
}

/// `shape`'s paragraphs replaced by `paragraphs`.
fn set_paragraphs(shape: &mut p::Shape, paragraphs: Vec<a::TextParagraph>) {
    if let Some(body) = shape.tx_body.as_deref_mut() {
        body.p = paragraphs;
    }
}
