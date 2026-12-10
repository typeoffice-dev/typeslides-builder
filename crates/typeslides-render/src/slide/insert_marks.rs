//! The insert buttons the slide master view shows on a placeholder that takes content
//! (PowerPoint 16.114, measured on its view). The view paints them in screen units, the same at
//! every zoom, so a box here is the placeholder's box as the view shows it (its size on the page
//! times the view's scale) and every length is in that unit. The sizes are the view's
//! ([`InsertSizes`]): the page and the pictures of the view's list have their own.
//!
//! - A content placeholder shows up to six buttons in three columns and two rows, in the order
//!   of [`CONTENT`]. The columns and rows that fit stay, counted from the first: two columns
//!   keep the first two of each row, one row the first row.
//! - Along one side, one, two and three buttons fit from [`LEAST`] button sides; under the
//!   first the placeholder shows no button. `n` buttons of side `b` on a side `l` long stand
//!   `(l - b n) / (n + 1)` apart, rounded to the sizes' step, at least 0 and at most the sizes'
//!   gap, and their run is centred on the box.
//! - A placeholder of one kind of content shows one button at its centre, whatever its size:
//!   a button side where both sides of the box reach it, else the box's shorter side rounded to
//!   the step, plus one step. The view writes the button's label beside the glyph where the box
//!   takes the labelled button; the label and its fit are the view's, as its text is.
//!
//! The glyph inside a button is [`insert_glyph`](super::layout_icons::insert_glyph)'s,
//! TypeSlides's own drawing.

use typecore_draw::Rect;

use super::layout_icons::InsertGlyph;
use super::master_page::InsertOffer;

/// The sizes the buttons of one view are placed by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InsertSizes {
    /// A button's side.
    pub button: f64,
    /// The most two buttons stand apart.
    pub gap: f64,
    /// What a gap and a shrunk button's side are rounded to.
    pub step: f64,
}

/// The least length of a box's side, in button sides, that takes one, two and three buttons
/// along it (measured with a side of 32: one at 31.0 and none at 29.9, two at 63.2 and one at
/// 62.5, three at 94.4 and two at 93.8).
pub const LEAST: [f64; 3] = [31.0 / 32.0, 63.0 / 32.0, 94.0 / 32.0];

/// The six of a content placeholder, row by row.
pub const CONTENT: [InsertGlyph; 6] = [
    InsertGlyph::Picture,
    InsertGlyph::SmartArt,
    InsertGlyph::Cameo,
    InsertGlyph::Media,
    InsertGlyph::Table,
    InsertGlyph::Chart,
];

/// An insert button of a placeholder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InsertButton {
    /// What it offers.
    pub glyph: InsertGlyph,
    /// Its box, from the top left of the placeholder's box.
    pub rect: Rect,
}

impl InsertOffer {
    /// The glyph of the one button a placeholder of one kind of content shows; `None` for a
    /// content placeholder, which shows [`CONTENT`].
    #[must_use]
    pub fn glyph(self) -> Option<InsertGlyph> {
        match self {
            InsertOffer::Content => None,
            InsertOffer::Picture | InsertOffer::ClipArt => Some(InsertGlyph::Picture),
            InsertOffer::Chart => Some(InsertGlyph::Chart),
            InsertOffer::Table => Some(InsertGlyph::Table),
            InsertOffer::Media => Some(InsertGlyph::Media),
            InsertOffer::SmartArt => Some(InsertGlyph::SmartArt),
        }
    }
}

impl InsertSizes {
    /// `length` rounded to the step.
    fn stepped(&self, length: f64) -> f64 {
        (length / self.step).round() * self.step
    }

    /// How many buttons, at most `most`, fit along a side `length` long.
    fn fitting(&self, length: f64, most: usize) -> usize {
        LEAST
            .iter()
            .take(most)
            .rposition(|least| length >= *least * self.button)
            .map_or(0, |at| at + 1)
    }

    /// Where `count` buttons stand along a side `length` long: the first one's start and the
    /// step from one to the next.
    fn run(&self, length: f64, count: usize) -> (f64, f64) {
        let n = count as f64;
        let gap = self
            .stepped((length - self.button * n) / (n + 1.0))
            .clamp(0.0, self.gap);
        let across = self.button * n + gap * (n - 1.0);
        ((length - across) / 2.0, self.button + gap)
    }
}

/// The buttons a placeholder offering `offer` shows in a box `width` by `height`, by `sizes`.
/// Nothing for sizes with no button side or no step.
#[must_use]
pub fn insert_buttons(
    offer: InsertOffer,
    width: f64,
    height: f64,
    sizes: &InsertSizes,
) -> Vec<InsertButton> {
    if sizes.button <= 0.0 || sizes.step <= 0.0 {
        return Vec::new();
    }
    if let Some(glyph) = offer.glyph() {
        let shorter = width.min(height);
        if shorter <= 0.0 {
            return Vec::new();
        }
        let side = sizes.button.min(sizes.stepped(shorter) + sizes.step);
        let rect = Rect::new((width - side) / 2.0, (height - side) / 2.0, side, side);
        return vec![InsertButton { glyph, rect }];
    }
    let (columns, rows) = (sizes.fitting(width, 3), sizes.fitting(height, 2));
    if columns == 0 || rows == 0 {
        return Vec::new();
    }
    let ((left, across), (top, down)) = (sizes.run(width, columns), sizes.run(height, rows));
    (0..rows)
        .flat_map(|row| (0..columns).map(move |column| (row, column)))
        .map(|(row, column)| InsertButton {
            glyph: CONTENT[row * 3 + column],
            rect: Rect::new(
                left + column as f64 * across,
                top + row as f64 * down,
                sizes.button,
                sizes.button,
            ),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page's sizes in PowerPoint 16.114's view, in screen points.
    const PAGE: InsertSizes = InsertSizes {
        button: 32.0,
        gap: 12.0,
        step: 1.0,
    };

    /// The sizes in the pictures of its list.
    const LIST: InsertSizes = InsertSizes {
        button: 8.75,
        gap: 6.75,
        step: 0.5,
    };

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn glyphs(width: f64, height: f64) -> Vec<InsertGlyph> {
        insert_buttons(InsertOffer::Content, width, height, &PAGE)
            .into_iter()
            .map(|b| b.glyph)
            .collect()
    }

    /// The span of the buttons along x: from the first one's left to the last one's right.
    fn span(width: f64, height: f64) -> f64 {
        let buttons = insert_buttons(InsertOffer::Content, width, height, &PAGE);
        let left = buttons.iter().map(|b| b.rect.x).fold(f64::MAX, f64::min);
        let right = buttons
            .iter()
            .map(|b| b.rect.x + b.rect.width)
            .fold(f64::MIN, f64::max);
        right - left
    }

    #[test]
    fn a_content_placeholder_keeps_the_columns_and_rows_that_fit() {
        use InsertGlyph as G;
        // The boxes PowerPoint 16.114 showed these buttons in.
        assert_eq!(glyphs(323.5, 242.6), CONTENT);
        assert_eq!(glyphs(107.83, 31.0), CONTENT[..3]);
        assert_eq!(glyphs(107.83, 29.65), []);
        assert_eq!(
            glyphs(83.64, 107.53),
            [G::Picture, G::SmartArt, G::Media, G::Table]
        );
        assert_eq!(
            glyphs(63.16, 80.06),
            [G::Picture, G::SmartArt, G::Media, G::Table]
        );
        assert_eq!(glyphs(62.27, 80.06), [G::Picture, G::Media]);
        assert_eq!(glyphs(94.35, 121.31).len(), 6);
        assert_eq!(glyphs(93.8, 121.31).len(), 4);
        assert_eq!(glyphs(95.58, 31.06), CONTENT[..3]);
        assert_eq!(glyphs(95.58, 29.87), []);
        assert_eq!(glyphs(29.87, 121.31), []);
    }

    #[test]
    fn the_buttons_stand_apart_by_what_the_box_leaves() {
        // Measured spans between the buttons' outer edges, less the outline: two buttons.
        for (width, measured) in [(63.35, 64.0), (66.05, 65.0), (68.74, 66.0), (83.64, 71.0)] {
            assert!(near(span(width, 121.31), measured), "{width}");
        }
        // Three buttons.
        for (width, measured) in [(94.35, 96.0), (98.4, 98.0), (107.83, 102.0)] {
            assert!(near(span(width, 121.31), measured), "{width}");
        }
        // A wide box: the gap stays at its most, and the run is centred.
        let wide = insert_buttons(InsertOffer::Content, 400.0, 200.0, &PAGE);
        assert!(near(wide[1].rect.x - wide[0].rect.x, 44.0));
        assert!(near(wide[3].rect.y - wide[0].rect.y, 44.0));
        assert!(near(wide[0].rect.x, (400.0 - 120.0) / 2.0));
        assert!(near(wide[0].rect.y, (200.0 - 76.0) / 2.0));
    }

    #[test]
    fn a_placeholder_of_one_kind_shows_one_button_that_shrinks_with_it() {
        let side = |width: f64, height: f64| {
            let buttons = insert_buttons(InsertOffer::Chart, width, height, &PAGE);
            assert_eq!(buttons.len(), 1);
            assert_eq!(buttons[0].glyph, InsertGlyph::Chart);
            buttons[0].rect.width
        };
        // Measured sides, less the outline.
        assert_eq!(side(148.27, 80.88), 32.0);
        assert_eq!(side(148.27, 31.0), 32.0);
        assert_eq!(side(131.43, 29.87), 31.0);
        assert_eq!(side(148.27, 26.96), 28.0);
        assert_eq!(side(131.43, 27.48), 28.0);
        assert_eq!(side(114.58, 23.96), 25.0);
        // A box shorter than its button keeps the button on its centre.
        let small = insert_buttons(InsertOffer::Table, 97.85, 14.23, &PAGE);
        assert_eq!(small[0].rect.width, 15.0);
        assert!(near(small[0].rect.y, (14.23 - 15.0) / 2.0));
    }

    #[test]
    fn the_pictures_of_the_list_place_theirs_by_their_own_sizes() {
        let shown =
            |width: f64, height: f64| insert_buttons(InsertOffer::Content, width, height, &LIST);
        // A placeholder 25 by 15 in the picture: two in one row, the gap and both margins 2.5.
        let two = shown(25.0, 15.0);
        assert_eq!(two.len(), 2);
        assert!(near(two[0].rect.x, 2.5));
        assert!(near(two[1].rect.x - two[0].rect.x, 8.75 + 2.5));
        assert_eq!(shown(25.0, 8.75).len(), 2);
        assert_eq!(shown(25.0, 7.5).len(), 0);
        // A full grid's columns and rows stand 15.5 apart.
        let full = shown(80.0, 45.0);
        assert_eq!(full.len(), 6);
        assert!(near(full[1].rect.x - full[0].rect.x, 15.5));
        assert!(near(full[3].rect.y - full[0].rect.y, 15.5));
        // Sizes that place nothing.
        let none = InsertSizes {
            button: 0.0,
            ..LIST
        };
        assert_eq!(insert_buttons(InsertOffer::Content, 80.0, 45.0, &none), []);
    }

    #[test]
    fn every_offer_of_one_kind_has_its_glyph() {
        use InsertOffer as O;
        assert_eq!(O::Content.glyph(), None);
        for (offer, glyph) in [
            (O::Picture, InsertGlyph::Picture),
            (O::ClipArt, InsertGlyph::Picture),
            (O::Chart, InsertGlyph::Chart),
            (O::Table, InsertGlyph::Table),
            (O::Media, InsertGlyph::Media),
            (O::SmartArt, InsertGlyph::SmartArt),
        ] {
            assert_eq!(offer.glyph(), Some(glyph));
        }
    }
}
