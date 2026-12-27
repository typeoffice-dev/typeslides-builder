//! The pages of the notes master view and the handout master view (PowerPoint 16.114, measured on
//! both): the page master's own shape tree on a page of the notes size, each element recorded as
//! the page's own (`notesMaster/{index}`, `handoutMaster/{index}`).
//!
//! - A placeholder holding no text shows the prompt of its type as a notes page shows it.
//! - The slide image of the notes master shows the page of the first slide master, with the text
//!   its placeholders hold and no prompt, whole and cut to its box, under the box's own frame.
//!   Nothing in the picture is an element of the page: a press on it reaches the placeholder.
//! - The boxes a handout prints its slides in are no part of the handout master:
//!   [`handout_slide_boxes`](super::handout_slide_boxes) names them for the view, which paints
//!   them over the page's picture as it paints the outlines of the placeholders
//!   ([`page_master_placeholders`]).
//!
//! One call draws the page master's tree and, on the notes master, the first slide master's page;
//! nothing of the slides is read, so its cost does not grow with the deck.

use std::borrow::Cow;

use typecore_draw::DisplayList;
use typecore_model::relationship::Relationship;
use typecore_render::element_style::{Composing, ElementStyle};
use typecore_render::error::{ProductError, RenderError};
use typeslides_model::deck::{Deck, HandoutMaster, NotesMaster};
use typeslides_model::page_master::default_handout_master_of;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_registry::kinds::PageMaster;

use super::element::keyed;
use super::fields::template_fields;
use super::master_page::{self, MasterPage, PagePlaceholder};
use super::prompts::{self, PromptPage};
use super::walker::Walker;
use super::{RenderOptions, Rendered, SlidePart, background, deck_renderer, slide_size, tree};
use crate::deck_resources::DeckResources;
use crate::frame_shapes::FrameDrawings;
use crate::notes::notes_size;
use crate::notes::page::{frames_of, notes_master, picture_in};

/// The handout master `deck`'s handouts are drawn under: its own, or PowerPoint's default one
/// for a deck with none.
pub(crate) fn handout_master(deck: &Deck) -> Result<Cow<'_, HandoutMaster>, RenderError> {
    match &deck.handout_master {
        Some(master) => Ok(Cow::Borrowed(master)),
        None => default_handout_master_of(deck)
            .map(Cow::Owned)
            .map_err(|e| RenderError::Product(ProductError::new("the default handout master", e))),
    }
}

/// The page master a view shows: the deck's own, or PowerPoint's default one for a deck that
/// writes none, as PowerPoint shows it.
enum Held<'a> {
    Notes(Cow<'a, NotesMaster>),
    Handout(Cow<'a, HandoutMaster>),
}

impl<'a> Held<'a> {
    fn of(deck: &'a Deck, page: PageMaster) -> Result<Self, RenderError> {
        match page {
            PageMaster::Notes => notes_master(deck).map(Held::Notes),
            PageMaster::Handout => handout_master(deck).map(Held::Handout),
        }
    }

    fn scope<'s>(&'s self, deck: &'s Deck) -> Scope<'s> {
        match self {
            Held::Notes(master) => Scope::notes_master_of(deck, master),
            Held::Handout(master) => Scope::handout_master_of(deck, master),
        }
    }

    fn tree(&self) -> Option<&p::GroupShape> {
        let c_sld = match self {
            Held::Notes(master) => master.master.c_sld.as_deref(),
            Held::Handout(master) => master.master.c_sld.as_deref(),
        };
        c_sld?.sp_tree.as_deref()
    }

    fn rels(&self) -> &[Relationship] {
        match self {
            Held::Notes(master) => &master.rels,
            Held::Handout(master) => &master.rels,
        }
    }
}

/// The page of `deck`'s notes master or handout master at the notes size, as its view shows it.
///
/// # Errors
///
/// The errors of resolving the page master's values and of drawing its elements.
pub fn render_page_master(
    deck: &Deck,
    page: PageMaster,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let held = Held::of(deck, page)?;
    let scope = held.scope(deck);
    let (tree, rels) = (held.tree(), held.rels());
    let (width, height) = notes_size(deck);
    let prompted = tree.map_or_else(Vec::new, |t| {
        prompts::prompted(t, PromptPage::PageMaster, options.ui_language)
    });
    // The slide image placeholders of the notes master, drawn as their frame alone.
    let frames = match page {
        PageMaster::Notes => tree.map(frames_of).unwrap_or_default(),
        PageMaster::Handout => Vec::new(),
    };
    let pictured = MasterPage::Master(0);
    let resources = DeckResources::of(deck);
    let mut frame_shapes = FrameDrawings::default();
    if let Some(tree) = tree {
        frame_shapes.collect(&resources, &scope, rels, tree);
    }
    if !frames.is_empty() && !deck.masters.is_empty() {
        master_page::collect_frames(deck, pictured, &resources, &mut frame_shapes)?;
    }
    let walker = Walker::new(Some(&frame_shapes), options);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(width, height)?,
        options,
        template_fields(options.timestamp),
    );
    r.frame_content = Some(&walker);
    let mut items = background::draw(&mut r, walker.colour, &scope, tree, width, height)?;
    let part = SlidePart::new(scope, page.key(), rels, true);
    if let Some(tree) = tree {
        let place = tree::top_place(tree);
        for (at, child) in tree.choice.iter().enumerate() {
            if tree::is_hidden(child) {
                continue;
            }
            let key = format!("{}/{at}", page.key());
            if let Some((_, frame)) = frames.iter().find(|(place, _)| *place == at) {
                items.extend(picture_in(
                    &mut r,
                    (&part, &place, frame, &key),
                    slide_size(deck),
                    |r| match deck.masters.is_empty() {
                        true => Ok(Vec::new()),
                        false => master_page::page_items(r, &walker, deck, pictured, &[]),
                    },
                )?);
                continue;
            }
            match prompted.iter().find(|(place, _)| *place == at) {
                Some((_, prompt)) => items.extend(prompts::draw_prompted(
                    &mut r,
                    &walker,
                    &part,
                    &place,
                    (child, prompt),
                    &key,
                )?),
                None => items.extend(tree::draw_child(
                    &mut r, &walker, &part, &place, child, &key,
                )?),
            }
        }
    }
    r.finish(items)
}

/// The element of the page master's page that `composing` names, alone, with its words as the
/// edits leave them, in the page master's scope, its date and number fields printed as the page
/// prints them; `None` when the page draws no such element. A placeholder whose prompt stands in
/// for its words is drawn with the words being typed, not the prompt.
///
/// One call lays out the one body and draws the one element of the page master's tree.
///
/// # Errors
///
/// The errors of [`render_page_master`].
pub fn render_page_master_composing<'a>(
    deck: &'a Deck,
    page: PageMaster,
    composing: &'a Composing<'a>,
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    // Held for the whole drawing: the element is drawn as stated but for its words.
    let as_stated = ElementStyle::default();
    let held = Held::of(deck, page)?;
    let scope = held.scope(deck);
    let Some(tree) = held.tree() else {
        return Ok(None);
    };
    let rels = held.rels();
    let (width, height) = notes_size(deck);
    let resources = DeckResources::of(deck);
    let mut frame_shapes = FrameDrawings::default();
    frame_shapes.collect(&resources, &scope, rels, tree);
    let walker = Walker::new(Some(&frame_shapes), options);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(width, height)?,
        options,
        template_fields(options.timestamp),
    );
    r.frame_content = Some(&walker);
    r.style = Some((composing.key, &as_stated));
    r.composing = Some(composing);
    let part = SlidePart::new(scope, page.key(), rels, true);
    let items = tree::draw_tree(&mut r, &walker, &part, tree)?;
    let Some(item) = keyed(items, composing.key) else {
        return Ok(None);
    };
    r.finish(vec![item]).map(Some)
}

/// The placeholders the page master's page shows, in the order they are drawn, with what the view
/// marks on each. A slide image is outlined by the frame it is drawn with, never by the view, and
/// none of them offers anything to insert.
#[must_use]
pub fn page_master_placeholders(deck: &Deck, page: PageMaster) -> Vec<PagePlaceholder> {
    let Ok(held) = Held::of(deck, page) else {
        return Vec::new();
    };
    let Some(tree) = held.tree() else {
        return Vec::new();
    };
    master_page::placeholders_of(&held.scope(deck), page.key(), tree)
        .into_iter()
        .map(|(kind, placeholder)| PagePlaceholder {
            outlined: placeholder.outlined && kind != Some(p::PlaceholderType::SldImg),
            offer: None,
            ..placeholder
        })
        .collect()
}
