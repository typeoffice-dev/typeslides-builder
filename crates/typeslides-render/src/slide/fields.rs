//! The field context of a slide: its number as `slidenum` prints it, and the caller's timestamp;
//! and of a master's or a layout's own page, which stands at no number.

use typeslides_model::deck::Deck;

use typecore_render::fields::{FieldContext, PageNumber, Timestamp};

/// The number the slide at `index` of `deck` prints: its place counted from
/// `p:presentation @firstSlideNum`, so a deck stating `firstSlideNum="0"` prints `0` on its first
/// slide. A window that lists slides by number reads it here, so the list and the slides say the
/// same.
#[must_use]
pub fn slide_number(deck: &Deck, index: usize) -> u32 {
    let first = deck
        .presentation
        .first_slide_num
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(1);
    u32::try_from(index).map_or(u32::MAX, |i| i.saturating_add(first))
}

/// The context of the slide at `index` of `deck`: its number ([`slide_number`]).
#[must_use]
pub(crate) fn slide_fields(
    deck: &Deck,
    index: usize,
    timestamp: Option<Timestamp>,
) -> FieldContext {
    FieldContext {
        slide_number: PageNumber::Of(slide_number(deck, index)),
        timestamp,
    }
}

/// The context of a master's or a layout's own page: a slide number field prints the number
/// mark there, whatever the deck's slides.
#[must_use]
pub(crate) fn template_fields(timestamp: Option<Timestamp>) -> FieldContext {
    FieldContext {
        slide_number: PageNumber::Template,
        timestamp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slide_number_follows_the_decks_first_number() {
        let mut deck = Deck::default();
        assert_eq!(slide_fields(&deck, 2, None).slide_number, PageNumber::Of(3));
        deck.presentation.first_slide_num = Some(0);
        assert_eq!(slide_fields(&deck, 0, None).slide_number, PageNumber::Of(0));
        assert_eq!(slide_number(&deck, 4), 4);
        deck.presentation.first_slide_num = Some(12);
        assert_eq!(slide_number(&deck, 0), 12);
        assert_eq!(slide_number(&deck, usize::MAX), u32::MAX);
    }
}
