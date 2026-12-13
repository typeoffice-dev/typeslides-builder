//! The page of the notes master view: the notes master's own shape tree on a page of the notes
//! size, each element recorded as the page's own (`notesMaster/{index}`), a placeholder holding
//! no text showing the prompt of its type as a notes page shows it.
//!
//! One call draws the notes master's tree, or the one element whose words are being typed
//! ([`render_notes_master_composing`]); nothing of the slides is read, so its cost does not grow
//! with the deck.

use std::mem;

use typecore_draw::DisplayList;
use typecore_render::element_style::{Composing, ElementStyle};
use typecore_render::error::RenderError;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{NOTES_MASTER_KEY, Scope};

use super::element::keyed;
use super::fields::template_fields;
use super::prompts::{self, PromptPage};
use super::walker::Walker;
use super::{RenderOptions, Rendered, SlidePart, background, deck_renderer, tree};
use crate::deck_resources::DeckResources;
use crate::frame_shapes::FrameDrawings;
use crate::notes::notes_size;
use crate::notes::page::notes_master;

/// The page of `deck`'s notes master at the notes size: its own master, or PowerPoint's default
/// one for a deck that writes none, as PowerPoint shows it.
///
/// # Errors
///
/// The errors of resolving the notes master's values and of drawing its elements.
pub fn render_notes_master_page(
    deck: &Deck,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let master = notes_master(deck)?;
    let scope = Scope::notes_master_of(deck, &master);
    let tree = master
        .master
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref());
    let rels = &master.rels[..];
    let (width, height) = notes_size(deck);
    let prompted = tree.map_or_else(Vec::new, |t| {
        prompts::prompted(t, PromptPage::NotesMaster, options.ui_language)
    });
    let resources = DeckResources(deck);
    let mut frame_shapes = FrameDrawings::default();
    if let Some(tree) = tree {
        frame_shapes.collect(&resources, &scope, rels, tree);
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
    let part = SlidePart::new(scope, NOTES_MASTER_KEY, rels, true);
    if let Some(tree) = tree {
        let place = tree::top_place(tree);
        for (at, child) in tree.choice.iter().enumerate() {
            if tree::is_hidden(child) {
                continue;
            }
            let key = format!("{NOTES_MASTER_KEY}/{at}");
            if !r.draws(&key) {
                continue;
            }
            match prompted.iter().find(|(place, _)| *place == at) {
                // A prompt is no word of the placeholder: none of its letters is recorded.
                Some((_, prompt)) => {
                    let records_text = mem::replace(&mut r.records_text, false);
                    let drawn = tree::draw_child(&mut r, &walker, &part, &place, prompt, &key);
                    r.records_text = records_text;
                    items.extend(drawn?);
                }
                None => items.extend(tree::draw_child(
                    &mut r, &walker, &part, &place, child, &key,
                )?),
            }
        }
    }
    r.finish(items)
}

/// The element of the notes master's page that `composing` names, alone, with its words as the
/// edits leave them, in the notes master's scope, its date and number fields printed as the page
/// prints them; `None` when the page draws no such element. A placeholder whose prompt stands in
/// for its words is drawn with the words being typed, not the prompt.
///
/// One call lays out the one body and draws the one element of the notes master's tree.
///
/// # Errors
///
/// The errors of [`render_notes_master_page`].
pub fn render_notes_master_composing<'a>(
    deck: &'a Deck,
    composing: &'a Composing<'a>,
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    // Held for the whole drawing: the element is drawn as stated but for its words.
    let as_stated = ElementStyle::default();
    let master = notes_master(deck)?;
    let scope = Scope::notes_master_of(deck, &master);
    let Some(tree) = master
        .master
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return Ok(None);
    };
    let rels = &master.rels[..];
    let (width, height) = notes_size(deck);
    let resources = DeckResources(deck);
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
    let part = SlidePart::new(scope, NOTES_MASTER_KEY, rels, true);
    let items = tree::draw_tree(&mut r, &walker, &part, tree)?;
    let Some(item) = keyed(items, composing.key) else {
        return Ok(None);
    };
    r.finish(vec![item]).map(Some)
}
