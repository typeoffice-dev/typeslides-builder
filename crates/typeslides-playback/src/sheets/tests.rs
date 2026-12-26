//! The sheets: at rest and gone at the ends, never stretched, and drawn within bounds.

use typecore_draw::{Item, Point, Rect, WarpCell};

use super::airplane::airplane;
use super::bird::wing;
use super::broken::pieces;
use super::curl::{drape, peel};
use super::curtains::curtain;
use super::page::{PAGE_STEPS, page_places};
use super::{Sheet, Spot, draw, twice_area};

const SLIDES: [Rect; 2] = [
    Rect::new(0.0, 0.0, 960.0, 540.0),
    Rect::new(0.0, 0.0, 720.0, 540.0),
];
const SHEETS: [Sheet; 12] = [
    Sheet::FallOver,
    Sheet::Drape,
    Sheet::PeelOff,
    Sheet::PageCurlDouble,
    Sheet::PageCurlSingle,
    Sheet::Airplane,
    Sheet::Curtains,
    Sheet::Prestige,
    Sheet::Wind,
    Sheet::Crush,
    Sheet::Fracture,
    Sheet::Origami,
];

/// The cells of every warp drawn at `u`.
fn cells(sheet: Sheet, bounds: Rect, u: f64) -> Vec<WarpCell> {
    draw(sheet, &[], &[], bounds, u)
        .expect("a sheet drawn")
        .into_iter()
        .filter_map(|item| match item {
            Item::Warp(w) => Some(w.cells().to_vec()),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn a_sheet_lies_on_the_slide_at_the_start() {
    for bounds in SLIDES {
        for sheet in SHEETS {
            let cells = cells(sheet, bounds, 0.0);
            // The draped slide has not come into view yet.
            assert_eq!(cells.is_empty(), sheet == Sheet::Drape, "{sheet:?}");
            for (from, to) in cells.iter().flat_map(|c| c.from.iter().zip(&c.to)) {
                let off = libm::hypot(from.x - to.x, from.y - to.y) / bounds.height;
                assert!(off < 1e-6, "{sheet:?} {off} at {from:?}");
            }
        }
    }
}

#[test]
fn a_sheet_shows_only_the_incoming_slide_at_the_end() {
    for bounds in SLIDES {
        for sheet in SHEETS {
            let cells = cells(sheet, bounds, 1.0);
            let inside = |p: &Point| {
                p.x > bounds.x && p.x < bounds.right() && p.y > bounds.y && p.y < bounds.bottom()
            };
            match sheet {
                // The incoming slide itself, whole and lit, on the slide or on the page's back.
                Sheet::Drape | Sheet::PageCurlDouble => {
                    for c in &cells {
                        assert!(c.shade < 1e-6, "{sheet:?} {}", c.shade);
                        for (from, to) in c.from.iter().zip(&c.to) {
                            assert!(
                                libm::hypot(from.x - to.x, from.y - to.y) < 1e-6 * bounds.width,
                                "{sheet:?} {from:?} {to:?}"
                            );
                        }
                    }
                }
                _ => assert!(
                    !cells.iter().flat_map(|c| &c.to).any(inside),
                    "{sheet:?} is still in view"
                ),
            }
        }
    }
}

/// How far two places of a sheet stand from each other.
fn apart(p: Spot, q: Spot) -> f64 {
    p.at.minus(q.at).length()
}

/// Two points close together at `(s, t)` keep their distance along the bend of `spot` and across it.
fn assert_unstretched(aspect: f64, (s, t): (f64, f64), spot: impl Fn(f64, f64) -> Spot) {
    let near = 1e-5;
    for (ds, dt) in [(near, 0.0), (0.0, near)] {
        let rest = libm::hypot(ds * aspect, dt);
        let now = apart(spot(s, t), spot(s + ds, t + dt));
        assert!((now / rest - 1.0).abs() < 1e-3, "{now} {rest} at {s} {t}");
    }
}

#[test]
fn a_sheet_bends_without_stretching() {
    for aspect in [16.0 / 9.0, 4.0 / 3.0] {
        for i in 0..=20 {
            let u = f64::from(i) / 20.0;
            let (peel, drape) = (peel(aspect, u), drape(u));
            let plane = airplane(aspect, u);
            for (s, t) in [(0.2, 0.3), (0.5, 0.5), (0.7, 0.9)] {
                assert_unstretched(aspect, (s, t), |s, t| peel.spot(aspect, s, t));
                assert_unstretched(aspect, (s, t), |s, t| drape.spot(aspect, s, t));
                // A fold keeps every point of a wing as far from its corner as it is on the slide.
                for below in [false, true] {
                    let wing = wing(aspect, below, u);
                    let (p, q) = (wing(s, t), wing(0.0, 0.0));
                    let rest = libm::hypot((p.on.0 - q.on.0) * aspect, p.on.1 - q.on.1);
                    assert!((apart(p, q) / rest - 1.0).abs() < 1e-9, "a wing at {u}");
                }
                // A fold keeps every point's distance from the airplane's nose.
                let on = plane(s, t).on;
                let rest = libm::hypot((on.0 - 0.5) * aspect, on.1);
                let now = apart(plane(s, t), plane(0.0, 0.0));
                assert!((now / rest - 1.0).abs() < 1e-9, "{now} {rest} at {u}");
            }
        }
    }
}

#[test]
fn a_page_keeps_its_width_and_turns_over() {
    let aspect = 16.0 / 9.0;
    let step = aspect / 2.0 / f64::from(PAGE_STEPS);
    for i in 0..=10 {
        let places = page_places(aspect, f64::from(i) / 10.0);
        for pair in places.windows(2) {
            assert!((pair[1].minus(pair[0]).length() - step).abs() < 1e-9);
        }
    }
    let edge = |u: f64| page_places(aspect, u).last().expect("an edge").x;
    assert!((edge(0.0) - aspect / 2.0).abs() < 1e-9);
    assert!((edge(1.0) + aspect / 2.0).abs() < 1e-9);
}

#[test]
fn what_a_curl_lays_over_the_rest_is_drawn_later() {
    let bounds = SLIDES[0];
    // Halfway the lower right corner has turned over: its cells come last and are seen from behind.
    let cells = cells(Sheet::PeelOff, bounds, 0.5);
    let last = cells.last().expect("cells");
    assert!(
        last.from
            .iter()
            .any(|p| p.x > 0.95 * bounds.width && p.y > 0.95 * bounds.height)
    );
    assert!(twice_area(last.to) < 0.0, "seen from behind: {:?}", last.to);
    let first = cells.first().expect("cells");
    for (from, to) in first.from.iter().zip(&first.to) {
        assert!(
            libm::hypot(from.x - to.x, from.y - to.y) < 1e-6,
            "the flat part comes first: {from:?} {to:?}"
        );
    }
}

#[test]
fn a_curtain_follows_from_the_top_and_swings_past() {
    let aspect = 16.0 / 9.0;
    // How far from its side of the slide the inner edge stands, at the top and the bottom.
    let edge = |right: bool, u: f64| {
        let hang = curtain(aspect, right, u);
        let from_side = |t: f64| {
            let x = hang(0.5, t).at.x / aspect;
            if right { 0.5 - x } else { 0.5 + x }
        };
        (from_side(0.0), from_side(1.0))
    };
    for right in [false, true] {
        let (top, bottom) = edge(right, 0.15);
        assert!(
            top < bottom - 0.05,
            "the bottom comes later: {top} {bottom}"
        );
        let (top, bottom) = edge(right, 0.4);
        assert!(bottom < top - 0.05, "and swings past: {top} {bottom}");
        let (top, bottom) = edge(right, 0.67);
        assert!(bottom > top + 0.05, "and back: {top} {bottom}");
    }
}

#[test]
fn the_pieces_of_a_broken_slide_make_up_the_slide() {
    for aspect in [16.0 / 9.0, 4.0 / 3.0] {
        let area: f64 = pieces(aspect)
            .iter()
            .flat_map(|(shape, _)| {
                shape
                    .windows(2)
                    .skip(1)
                    .map(|pair| twice_area([shape[0], pair[0], pair[1]]) / 2.0)
            })
            .sum();
        assert!((area - aspect).abs() < 1e-9, "{area} of {aspect}");
    }
}
