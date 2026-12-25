//! Numbers for new elements, taken from what a deck already holds.
//!
//! A deck states its identifiers as it likes (any number an attribute can hold), so a new
//! identifier is never the largest one plus one without a check: the largest may be the largest
//! number its type allows.

use std::collections::BTreeSet;

use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};

/// The first number of a slide layout or slide master identifier (`ST_SlideLayoutId`,
/// `ST_SlideMasterId`: at least 2147483648).
pub(crate) const LAYOUT_ID_MIN: u64 = 2_147_483_648;

/// The shape numbers of one part of a converted binary presentation: the numbers the drawing
/// gives its shapes (those past 1: 1 is the shape tree's own), each taken by one shape, and
/// numbers for the shapes the drawing gives none or gives a number another shape holds.
pub(crate) struct ShapeNumbers {
    /// Every number a shape holds or may still be given, and every number handed out.
    used: BTreeSet<u64>,
    /// The numbers of the drawing that a shape has taken.
    claimed: BTreeSet<u64>,
    /// Where the search for a number of a shape that has none starts.
    counter: u32,
}

impl ShapeNumbers {
    /// The numbers of a part whose drawing gives its shapes `explicit`.
    pub(crate) fn new(explicit: impl IntoIterator<Item = u32>) -> Self {
        Self {
            used: explicit
                .into_iter()
                .filter(|n| *n > 1)
                .map(u64::from)
                .collect(),
            claimed: BTreeSet::new(),
            counter: 2,
        }
    }

    /// The number of a shape the drawing gives `wanted`: that number the first time a shape
    /// asks for it, else (no number, or one a shape holds) the first one from 2 on that no
    /// shape holds.
    pub(crate) fn claim(&mut self, wanted: u32) -> u32 {
        if wanted > 1 && self.claimed.insert(u64::from(wanted)) {
            return wanted;
        }
        self.fresh()
    }

    /// Whether a shape of the drawing holds `number`.
    pub(crate) fn holds(&self, number: u32) -> bool {
        self.used.contains(&u64::from(number))
    }

    /// The first number from where the last one stopped that no shape holds.
    pub(crate) fn fresh(&mut self) -> u32 {
        let mut n = u64::from(self.counter);
        while self.used.contains(&n) {
            n += 1;
        }
        let id = u32::try_from(n)
            .ok()
            .or_else(|| {
                next_free(&self.used, 2, UNSIGNED_INT_MAX).and_then(|n| u32::try_from(n).ok())
            })
            .unwrap_or(2);
        self.used.insert(u64::from(id));
        self.counter = id.saturating_add(1);
        id
    }

    /// The number past every one a shape holds, for a shape added after the drawing's; `None`
    /// when no number is left.
    pub(crate) fn past_largest(&mut self) -> Option<u32> {
        let id = u32::try_from(next_free(&self.used, 2, UNSIGNED_INT_MAX)?).ok()?;
        self.used.insert(u64::from(id));
        self.counter = id.saturating_add(1);
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_with_no_number_takes_the_first_one_no_shape_holds() {
        let mut numbers = ShapeNumbers::new([2, 3, 5, 5, 0, 1]);
        assert_eq!(numbers.claim(0), 4);
        assert_eq!(numbers.claim(2), 2);
        assert_eq!(numbers.claim(3), 3);
        assert_eq!(numbers.claim(5), 5);
        // A number a shape has taken is not given twice.
        assert_eq!(numbers.claim(5), 6);
        assert_eq!(numbers.claim(1), 7);
        assert_eq!(numbers.claim(3), 8);
    }

    #[test]
    fn numbers_past_the_largest_never_wrap() {
        let mut numbers = ShapeNumbers::new([10, 2]);
        assert_eq!(numbers.past_largest(), Some(11));
        assert_eq!(numbers.past_largest(), Some(12));
        let mut numbers = ShapeNumbers::new([u32::MAX, 2]);
        assert_eq!(numbers.past_largest(), Some(3));
        assert_eq!(numbers.claim(0), 4);
    }
}
