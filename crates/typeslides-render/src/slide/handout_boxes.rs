//! The boxes the slides of a handout stand in, as the handout master view marks them on its page
//! (PowerPoint 16.114, measured on upright and on wide pages, with slides of 16:9 and of 4:3).
//!
//! A box is no element of the handout master: where it stands follows from the sizes of the page
//! and of the slides alone, so the view paints it over the page's picture. The boxes are shares of
//! the page. Columns stand between 7 % and 93 % of its width, 4 % apart, and rows between 10 % and
//! 90 % of its height, 7 % apart; a slide stands whole in its share, centred.

use typecore_draw::Rect;
use typeslides_model::deck::Deck;

use super::slide_size;
use crate::notes::notes_size;

/// What one page of a handout holds, as 「한 페이지에 넣을 슬라이드 수」 names it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum HandoutSlides {
    Two,
    /// Three slides, each beside lines to write on.
    Three,
    Four,
    #[default]
    Six,
    Nine,
    /// The outline of the deck's text, in one box.
    Outline,
}

impl HandoutSlides {
    /// Every choice, in the order the handout master tab lists them.
    pub const ALL: [HandoutSlides; 6] = [
        HandoutSlides::Two,
        HandoutSlides::Three,
        HandoutSlides::Four,
        HandoutSlides::Six,
        HandoutSlides::Nine,
        HandoutSlides::Outline,
    ];

    /// How many slides one page holds; `None` for the outline, which counts no slides.
    #[must_use]
    pub fn a_page(self) -> Option<usize> {
        match self {
            HandoutSlides::Two => Some(2),
            HandoutSlides::Three => Some(3),
            HandoutSlides::Four => Some(4),
            HandoutSlides::Six => Some(6),
            HandoutSlides::Nine => Some(9),
            HandoutSlides::Outline => None,
        }
    }
}

/// A box in shares of the page: where it starts and how much it takes, across and down.
#[derive(Debug, Clone, Copy)]
struct Share {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Part `at` of `count` equal parts, `gap` apart, between two margins of `margin`: where it
/// starts and how much it takes.
fn part(at: u8, count: u8, margin: f64, gap: f64) -> (f64, f64) {
    let taken = (1.0 - 2.0 * margin - gap * f64::from(count - 1)) / f64::from(count);
    (margin + f64::from(at) * (taken + gap), taken)
}

/// The share of the slide in column `column` of `columns` and row `row` of `rows`.
fn share((column, columns): (u8, u8), (row, rows): (u8, u8)) -> Share {
    let (x, width) = part(column, columns, 0.07, 0.04);
    let (y, height) = part(row, rows, 0.10, 0.07);
    Share {
        x,
        y,
        width,
        height,
    }
}

/// The shares of `columns` by `rows` slides, row by row.
fn grid(columns: u8, rows: u8) -> Vec<Share> {
    (0..rows)
        .flat_map(|row| (0..columns).map(move |column| share((column, columns), (row, rows))))
        .collect()
}

/// The two shares of an upright page of two slides, which take more of the page than the rows
/// of any other count.
fn stacked() -> Vec<Share> {
    (0..2)
        .map(|row| {
            let (y, height) = part(row, 2, 0.10, 0.07);
            Share {
                x: 0.0,
                y: y + (height - 0.375) / 2.0,
                width: 1.0,
                height: 0.375,
            }
        })
        .collect()
}

/// The shares of the slides on a page that stands upright or lies wide.
fn shares(slides: HandoutSlides, upright: bool) -> Vec<Share> {
    match (slides, upright) {
        (HandoutSlides::Two, true) => stacked(),
        (HandoutSlides::Two, false) => grid(2, 1),
        (HandoutSlides::Three, true) => (0..3).map(|row| share((0, 2), (row, 3))).collect(),
        (HandoutSlides::Three, false) => (0..3).map(|at| share((at, 3), (0, 2))).collect(),
        (HandoutSlides::Four, _) => grid(2, 2),
        (HandoutSlides::Six, true) => grid(2, 3),
        (HandoutSlides::Six, false) => grid(3, 2),
        (HandoutSlides::Nine, _) => grid(3, 3),
        (HandoutSlides::Outline, _) => Vec::new(),
    }
}

/// The shares of the lines beside three slides, which stand where a page of six has the slides
/// after them.
fn beside(upright: bool) -> Vec<Share> {
    match upright {
        true => (0..3).map(|row| share((1, 2), (row, 3))).collect(),
        false => (0..3).map(|at| share((at, 3), (1, 2))).collect(),
    }
}

/// The box of the outline on a page that stands upright or lies wide.
fn outline(upright: bool) -> Share {
    let (x, width) = match upright {
        true => (0.1154, 0.7770),
        false => (0.1101, 0.7798),
    };
    Share {
        x,
        y: 0.0865,
        width,
        height: 0.8270,
    }
}

/// `share` of a page of `page`.
fn on_page(share: Share, page: (f64, f64)) -> Rect {
    Rect::new(
        share.x * page.0,
        share.y * page.1,
        share.width * page.0,
        share.height * page.1,
    )
}

/// The box of a slide of `slide` standing whole in `share` of a page of `page`, centred.
fn standing(share: Share, page: (f64, f64), slide: (f64, f64)) -> Rect {
    let cell = on_page(share, page);
    if slide.0 <= 0.0 || slide.1 <= 0.0 {
        return cell;
    }
    let scale = (cell.width / slide.0).min(cell.height / slide.1);
    let (width, height) = (slide.0 * scale, slide.1 * scale);
    Rect::new(
        cell.x + (cell.width - width) / 2.0,
        cell.y + (cell.height - height) / 2.0,
        width,
        height,
    )
}

/// Whether a page of `page` stands upright.
fn is_upright(page: (f64, f64)) -> bool {
    page.1 >= page.0
}

/// The boxes of `slides` on a page of `page` for slides of `slide`, each width and height in one
/// unit, which the boxes are in.
fn boxes(page: (f64, f64), slide: (f64, f64), slides: HandoutSlides) -> Vec<Rect> {
    let upright = is_upright(page);
    if slides == HandoutSlides::Outline {
        return vec![on_page(outline(upright), page)];
    }
    shares(slides, upright)
        .into_iter()
        .map(|share| standing(share, page, slide))
        .collect()
}

/// The boxes of the lines beside the slides of a page of three, in the order of the slides,
/// each as large as its slide, in the px of the page ([`notes_size`]).
pub(crate) fn handout_line_boxes(deck: &Deck) -> Vec<Rect> {
    let page = notes_size(deck);
    beside(is_upright(page))
        .into_iter()
        .map(|share| standing(share, page, slide_size(deck)))
        .collect()
}

/// The boxes a page of `deck`'s handouts holds for `slides`, in the order the slides stand in
/// them, in the px of the page ([`notes_size`]).
#[must_use]
pub fn handout_slide_boxes(deck: &Deck, slides: HandoutSlides) -> Vec<Rect> {
    boxes(notes_size(deck), slide_size(deck), slides)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far a box may stand from its reading, in points: a reading is of the middle of a
    /// painted line on a page drawn at 109 % or 145 %.
    const READ: f64 = 0.6;

    const UPRIGHT: (f64, f64) = (540.0, 720.0);
    const WIDE: (f64, f64) = (720.0, 540.0);

    /// The left, top, right and bottom edges of the boxes on a page of `page` points for slides
    /// as wide as `aspect` times their height.
    fn edges(page: (f64, f64), aspect: f64, slides: HandoutSlides) -> Vec<[f64; 4]> {
        boxes(page, (aspect, 1.0), slides)
            .into_iter()
            .map(|b| [b.x, b.y, b.x + b.width, b.y + b.height])
            .collect()
    }

    /// Checks the boxes against the columns `(left, right)` and rows `(top, bottom)` read.
    #[track_caller]
    fn stand(found: &[[f64; 4]], columns: &[(f64, f64)], rows: &[(f64, f64)]) {
        let read: Vec<[f64; 4]> = rows
            .iter()
            .flat_map(|r| columns.iter().map(move |c| [c.0, r.0, c.1, r.1]))
            .collect();
        assert_eq!(found.len(), read.len(), "{found:?}");
        for (found, read) in found.iter().zip(&read) {
            assert!(
                found.iter().zip(read).all(|(f, r)| (f - r).abs() < READ),
                "{found:?} against {read:?}"
            );
        }
    }

    #[test]
    fn the_boxes_of_an_upright_page_stand_where_powerpoint_draws_them() {
        use HandoutSlides as H;
        let at = |aspect, slides| edges(UPRIGHT, aspect, slides);
        let wide = 16.0 / 9.0;
        stand(
            &at(wide, H::Two),
            &[(30.0, 510.0)],
            &[(68.3, 338.3), (381.7, 651.7)],
        );
        let rows = [(89.1, 213.2), (297.7, 422.3), (506.3, 630.9)];
        let columns = [(37.9, 258.9), (280.6, 502.2)];
        stand(&at(wide, H::Three), &columns[..1], &rows);
        stand(
            &at(wide, H::Four),
            &columns,
            &[(141.2, 265.9), (454.2, 578.8)],
        );
        stand(&at(wide, H::Six), &columns, &rows);
        stand(
            &at(wide, H::Nine),
            &[(37.9, 178.2), (199.9, 340.2), (361.9, 502.2)],
            &[(111.7, 190.6), (320.3, 399.2), (529.4, 608.3)],
        );
        let slide = 4.0 / 3.0;
        stand(
            &at(slide, H::Two),
            &[(90.0, 450.0)],
            &[(68.3, 338.3), (381.7, 651.7)],
        );
        stand(
            &at(slide, H::Six),
            &[(42.9, 253.9), (285.7, 497.1)],
            &[(72.0, 230.3), (280.6, 438.9), (489.7, 648.0)],
        );
        stand(&at(slide, H::Outline), &[(62.3, 481.9)], &[(62.3, 657.7)]);
    }

    #[test]
    fn the_boxes_of_a_wide_page_stand_where_powerpoint_draws_them() {
        use HandoutSlides as H;
        let at = |aspect, slides| edges(WIDE, aspect, slides);
        let wide = 16.0 / 9.0;
        let two = [(50.5, 345.5), (374.5, 669.5)];
        let three = [(50.5, 237.5), (266.5, 453.5), (482.5, 669.5)];
        stand(&at(wide, H::Two), &two, &[(186.9, 353.1)]);
        stand(&at(wide, H::Three), &three, &[(100.0, 205.3)]);
        stand(&at(wide, H::Four), &two, &[(69.6, 235.4), (304.3, 470.4)]);
        stand(&at(wide, H::Six), &three, &[(100.0, 205.3), (334.7, 440.0)]);
        stand(
            &at(wide, H::Nine),
            &three,
            &[(60.9, 166.2), (217.4, 322.6), (373.9, 479.1)],
        );
        let slide = 4.0 / 3.0;
        stand(
            &at(slide, H::Four),
            &[(66.5, 329.5), (390.5, 653.5)],
            &[(54.0, 251.0), (289.0, 486.0)],
        );
        stand(
            &at(slide, H::Nine),
            &[(64.7, 223.3), (280.7, 439.3), (496.7, 655.3)],
            &[(54.0, 172.7), (210.5, 329.2), (366.9, 485.7)],
        );
        stand(&at(slide, H::Outline), &[(79.3, 640.7)], &[(46.7, 493.3)]);
    }
}
