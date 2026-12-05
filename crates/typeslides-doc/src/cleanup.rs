//! What the cleanup items of a deck's imported modules (`docs/design/deck-inputs.md`,
//! 「가져오기 정리 항목」) read of the import's own rewrites: the theme colors a slide's hex
//! colors are matched against (R11b), the stated values a slide's shapes apply the same
//! without (R10), and the form an element shares with others (R12).

use std::collections::BTreeSet;

use typecore_doc::Built;
use typecore_registry::Node;
use typeslides_model::deck::Deck;
use typeslides_registry::Registry;

use crate::import::{ImportReport, element_form as form_of, omit_inherited_in};
use crate::lint::{master_of_layout, theme_colors};

/// The theme colors of the master the slide at `slide` of `deck` follows, as R11b matches hex
/// colors against them: each slot with its upper-case hex, in the theme's order.
pub fn slide_theme_colors(deck: &Deck, slide: usize) -> Vec<(&'static str, String)> {
    deck.slides
        .get(slide)
        .and_then(|s| master_of_layout(deck, &s.layout))
        .map(|m| theme_colors(&deck.masters[m].theme))
        .unwrap_or_default()
}

/// `tree` (the deck tree `built` was built from) with R10 applied to the slide at `slide`: the
/// paragraph and run values its keyed shapes state that their text applies the same without,
/// taken out (`docs/design/import-restructuring.md`, R10).
pub fn omit_inherited(tree: &Node, built: &Built, slide: usize) -> Node {
    omit_inherited_in(
        Registry::shared(),
        tree.clone(),
        built,
        Some(&BTreeSet::from([slide])),
        &mut ImportReport::default(),
    )
}

/// The form a slide element shares with the elements R12 writes as one component: what it
/// writes without its box, name and children. Only a keyed basic shape with a frame and two
/// form props or more has one.
pub fn element_form(node: &Node) -> Option<Node> {
    form_of(node)
}
