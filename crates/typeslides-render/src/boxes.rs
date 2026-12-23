//! Where a drawn slide's elements and words are ([`typecore_render::boxes`]), and the site in
//! the deck's sources of the element a drawing keys ([`site_of`]), which a patch is written at.

#[cfg(test)]
mod tests;

use typecore_registry::sites::{ShapeSite, Sites};
use typeslides_model::deck::Deck;
use typeslides_registry::{part_keyed, shape_at};

pub use typecore_render::boxes::{
    ElementBox, edit, element_at, element_boxes, links, node, search, shape_edit, text,
};

/// The site in `sites` of the element a drawing keys `key`: the key's part
/// (`<part key>/`, a master's, a layout's or a slide's key in `deck`, or a
/// page master's) and
/// its place in that part's shape tree (`<index>[.<index>...]`, a group's
/// children counted inside it). `None` for a key naming no part of `deck`,
/// one that is no place in a shape tree (a form control's `c<index>`), and
/// one `sites` holds no element at. It reads the sites of that part alone
/// ([`shape_at`]).
#[must_use]
pub fn site_of<'s>(sites: &'s Sites, deck: &Deck, key: &str) -> Option<&'s ShapeSite> {
    let (part_key, place) = key.rsplit_once('/')?;
    let location = place
        .split('.')
        .map(|step| step.parse::<usize>().ok())
        .collect::<Option<Vec<usize>>>()?;
    let part = part_keyed(sites, deck, part_key)?;
    shape_at(sites, deck, part, &location)
}
