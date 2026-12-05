//! The field context of a slide: its number as `slidenum` prints it, and the caller's timestamp.

use typeslides_model::deck::Deck;

use typecore_render::fields::{FieldContext, Timestamp};

/// The context of the slide at `index` of `deck`: its 1-based position shifted by
/// `p:presentation @firstSlideNum`, so a deck stating `firstSlideNum="0"` prints `0` on its first
/// slide.
#[must_use]
pub(crate) fn slide_fields(
    deck: &Deck,
    index: usize,
    timestamp: Option<Timestamp>,
) -> FieldContext {
    let first = deck
        .presentation
        .first_slide_num
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(1);
    // The position is 1-based, so subtracting 1 before adding the deck's
    // first number lands on PowerPoint's value and never underflows.
    let position = u32::try_from(index).map_or(u32::MAX, |i| i.saturating_add(1));
    FieldContext {
        slide_number: position.saturating_sub(1).saturating_add(first),
        timestamp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slide_number_follows_the_decks_first_number() {
        let mut deck = Deck::default();
        assert_eq!(slide_fields(&deck, 2, None).slide_number, 3);
        deck.presentation.first_slide_num = Some(0);
        assert_eq!(slide_fields(&deck, 0, None).slide_number, 0);
    }
}
