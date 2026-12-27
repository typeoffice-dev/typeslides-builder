//! The custom shows of a deck: the slides each lists, through the presentation's relationships.

use std::collections::BTreeMap;

use typecore_model::relationship::{ProductTarget, RelTarget};
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;

use super::slide_rels;
use crate::summary::SlideSummary;

/// The slides of a deck by the relationships that name them, read once for all the shows a
/// reading asks for.
struct Listed<'d> {
    /// The index of each slide by its relationship's id; none for one that leads to no slide.
    by_rel: BTreeMap<&'d str, Option<usize>>,
}

impl<'d> Listed<'d> {
    fn of(deck: &'d Deck) -> Self {
        let mut by_key: BTreeMap<&str, usize> = BTreeMap::new();
        for (index, slide) in deck.slides.iter().enumerate() {
            by_key.entry(&slide.key).or_insert(index);
        }
        // The first of two relationships with one id counts.
        let mut by_rel = BTreeMap::new();
        for rel in slide_rels(deck) {
            by_rel.entry(rel.id.as_str()).or_insert_with(|| {
                let RelTarget::Product(ProductTarget::Unit(key)) = &rel.target else {
                    return None;
                };
                by_key.get(key.as_str()).copied()
            });
        }
        Self { by_rel }
    }

    /// The `id` of `show` as a number and the slides it lists; none for a show without an id a
    /// link can name or without a list.
    fn slides(&self, show: &p::CustomShow) -> Option<(u32, Vec<usize>)> {
        let number = u32::try_from(show.id?).ok()?;
        let entries = &show.sld_lst.as_deref()?.sld;
        let slide = |rel: &str| self.by_rel.get(rel).copied().flatten();
        let slides = entries.iter().filter_map(|e| slide(e.r_id.as_deref()?));
        Some((number, slides.collect()))
    }
}

fn shows(deck: &Deck) -> &[p::CustomShow] {
    let list = deck.presentation.cust_show_lst.as_deref();
    list.map_or(&[], |list| &list.cust_show)
}

/// Every custom show of the deck by its `id`, with the slides it plays in order, leaving out
/// hidden ones as the show order does. The first show with an id is the one a link names.
pub(super) fn custom_shows(
    deck: &Deck,
    slides: &[SlideSummary],
    hidden_shown: bool,
) -> Vec<(u32, Vec<usize>)> {
    let shows = shows(deck);
    if shows.is_empty() {
        return Vec::new();
    }
    let listed = Listed::of(deck);
    let is_played = |&i: &usize| slides.get(i).is_some_and(|s| hidden_shown || !s.hidden);
    let played = shows.iter().filter_map(|show| {
        let (id, mut played) = listed.slides(show)?;
        played.retain(is_played);
        Some((id, played))
    });
    played.collect()
}

/// The custom shows of `deck` in their order, each its name and the slides it lists, hidden ones
/// with them: what a list to choose from names.
#[must_use]
pub fn named_custom_shows(deck: &Deck) -> Vec<(String, Vec<usize>)> {
    let shows = shows(deck);
    if shows.is_empty() {
        return Vec::new();
    }
    let listed = Listed::of(deck);
    let named = shows.iter().filter_map(|show| {
        let (_, slides) = listed.slides(show)?;
        Some((show.name.clone().unwrap_or_default(), slides))
    });
    named.collect()
}

/// The slides the first custom show `id` lists, hidden ones with them.
pub(super) fn custom_show(deck: &Deck, id: Option<i64>) -> Option<Vec<usize>> {
    let show = shows(deck).iter().find(|show| show.id == id)?;
    Some(Listed::of(deck).slides(show)?.1)
}

#[cfg(test)]
mod tests;
