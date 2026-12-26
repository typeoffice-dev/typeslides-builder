//! The outlines a morph meets, piece by piece.

use super::*;
use crate::morph::figure::figures;

/// A regular polygon of `corners` from the left end of its circle on, clockwise.
fn polygon(corners: usize) -> Path {
    let mut b = PathBuilder::new();
    for k in 0..corners {
        let (sin, cos) = libm::sincos(std::f64::consts::TAU * k as f64 / corners as f64);
        let (x, y) = (0.5 - 0.5 * cos, 0.5 - 0.5 * sin);
        if k == 0 {
            b.move_to(x, y);
        } else {
            b.line_to(x, y);
        }
    }
    b.close();
    b.finish().expect("a polygon")
}

fn corners(path: &Path) -> Vec<Point> {
    figures(path.elements())[0]
        .pieces
        .iter()
        .map(|p| p.points[0])
        .collect()
}

fn met(a: &Path, b: &Path, q: f64) -> Met {
    between(a, b, q, &mut MOST_PIECES.clone()).expect("the outlines meet")
}

fn between_whole(a: &Path, b: &Path, q: f64) -> Path {
    met(a, b, q).path
}

/// Figures of straight lines through `points`, each closed or left open.
fn drawn(contours: &[(&[(f64, f64)], bool)]) -> Path {
    let mut b = PathBuilder::new();
    for (points, closed) in contours {
        for (k, (x, y)) in points.iter().enumerate() {
            if k == 0 {
                b.move_to(*x, *y);
            } else {
                b.line_to(*x, *y);
            }
        }
        if *closed {
            b.close();
        }
    }
    b.finish().expect("figures")
}

const SQUARE: [(f64, f64); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
/// The other way round.
const HOLE: [(f64, f64); 4] = [(0.1, 0.5), (0.1, 0.9), (0.5, 0.9), (0.5, 0.5)];

fn near(a: Point, b: Point) -> bool {
    libm::hypot(a.x - b.x, a.y - b.y) < 1e-9
}

#[test]
fn the_pieces_of_an_outline_start_at_whole_steps_of_sixty() {
    // Seven pieces do not share sixty steps evenly: each starts at the step before its place.
    let starts: Vec<f64> = (0..=7).map(|i| start(i, 7, STEPS)).collect();
    assert_eq!(starts, [0.0, 8.0, 17.0, 25.0, 34.0, 42.0, 51.0, 60.0]);
    // Of seventy, those that start at one step share it.
    let starts: Vec<f64> = (0..=9).map(|i| start(i, 70, STEPS)).collect();
    assert_eq!(starts, [0.0, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 6.5, 7.0]);
    assert_eq!(start(70, 70, STEPS), 60.0);
}

#[test]
fn an_outline_is_cut_where_a_piece_of_the_other_ends() {
    // The corners of a triangle meet a heptagon's sides at steps 20 and 40: a third of the way
    // over its third side (17 to 25) and three quarters over its fifth (34 to 42).
    let (three, seven) = (polygon(3), polygon(7));
    let half = corners(&between_whole(&three, &seven, 0.5));
    assert_eq!(half.len(), 9);
    let (a, b) = (corners(&three), corners(&seven));
    let met = |side: usize, share: f64, corner: usize| {
        lerp(a[corner], lerp(b[side], b[side + 1], share), 0.5)
    };
    assert!(near(half[0], lerp(a[0], b[0], 0.5)), "{half:?}");
    assert!(near(half[3], met(2, 3.0 / 8.0, 1)), "{half:?}");
    assert!(near(half[6], met(4, 6.0 / 8.0, 2)), "{half:?}");
}

#[test]
fn a_line_back_to_the_first_point_closes_a_figure_as_closing_it_does() {
    let mut own = PathBuilder::new();
    for (k, p) in corners(&polygon(4)).iter().enumerate() {
        if k == 0 {
            own.move_to(p.x, p.y);
        } else {
            own.line_to(p.x, p.y);
        }
    }
    let first = corners(&polygon(4))[0];
    own.line_to(first.x, first.y).close();
    let own = own.finish().expect("a polygon");
    let (x, y) = (
        corners(&between_whole(&own, &polygon(8), 0.5)),
        corners(&between_whole(&polygon(4), &polygon(8), 0.5)),
    );
    assert_eq!(x.len(), y.len());
    assert!(x.iter().zip(&y).all(|(a, b)| near(*a, *b)), "{x:?} {y:?}");
}

#[test]
fn a_curve_against_lines_stays_on_its_curve() {
    // A half circle of one curve and the line that closes it, against a square: at the end the
    // cut curve is the curve it was.
    let mut arc = PathBuilder::new();
    arc.move_to(1.0, 0.5)
        .cubic_to(
            Point::new(1.0, 1.0),
            Point::new(0.0, 1.0),
            Point::new(0.0, 0.5),
        )
        .close();
    let arc = arc.finish().expect("a figure");
    let whole = figures(arc.elements())[0].pieces[0];
    let end = between_whole(&polygon(4), &arc, 1.0);
    let pieces = &figures(end.elements())[0].pieces;
    assert_eq!(pieces.len(), 4);
    for (k, piece) in pieces[..2].iter().enumerate() {
        let expected = whole.part(k as f64 / 2.0, (k + 1) as f64 / 2.0);
        assert!(!piece.straight);
        assert!(
            piece
                .points
                .iter()
                .zip(&expected.points)
                .all(|(a, b)| near(*a, *b)),
            "{:?}",
            piece.points
        );
    }
}

#[test]
fn the_way_back_of_an_open_outline_takes_the_last_steps() {
    // Three sides left open take 13 steps each and the way back the last 21, so the corners of
    // a triangle meet the second side after 7 of its 13 steps and the way back after 1 of 21.
    let triangle = drawn(&[(&[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)], true)]);
    let open = drawn(&[(&SQUARE, false)]);
    let met = met(&open, &triangle, 0.5);
    let points = corners(&met.path);
    let at =
        |x: f64, y: f64, corner: (f64, f64)| Point::new((x + corner.0) / 2.0, (y + corner.1) / 2.0);
    assert!(
        near(points[2], at(1.0, 7.0 / 13.0, (1.0, 1.0))),
        "{points:?}"
    );
    assert!(
        near(points[5], at(0.0, 20.0 / 21.0, (0.0, 1.0))),
        "{points:?}"
    );
    // The outgoing drawing's line stops where it stopped.
    let Some(Less {
        outgoing: true,
        part: Part::Line(line),
    }) = met.less
    else {
        panic!("the way back is drawn of both");
    };
    assert_eq!(line.elements().len(), 1 + 4);
    assert!(!line.elements().contains(&PathEl::Close));
}

#[test]
fn a_line_both_leave_open_stays_open() {
    let (three, two) = (drawn(&[(&SQUARE, false)]), drawn(&[(&SQUARE[..3], false)]));
    let met = met(&three, &two, 0.5);
    assert!(met.less.is_none());
    assert!(!met.path.elements().contains(&PathEl::Close));
    let end = figures(met.path.elements())[0]
        .pieces
        .last()
        .map(|p| p.points[3]);
    assert!(
        end.is_some_and(|p| near(p, Point::new(0.5, 1.0))),
        "{end:?}"
    );
}

#[test]
fn a_hole_opens_within_the_outline_that_has_none() {
    let (plain, holed) = (
        drawn(&[(&SQUARE, true)]),
        drawn(&[(&HOLE, true), (&SQUARE, true)]),
    );
    let hole = |met: &Met| {
        let region = region(met.path.elements()).expect("a region");
        region.hole.expect("a hole").bounds()
    };
    let (start, end) = (met(&plain, &holed, 0.0), met(&plain, &holed, 1.0));
    let (low, high) = hole(&start);
    assert!(near(low, Point::new(0.275, 0.275)) && near(high, Point::new(0.725, 0.725)));
    let (low, high) = hole(&end);
    assert!(near(low, Point::new(0.1, 0.5)) && near(high, Point::new(0.5, 0.9)));
    // The outgoing drawing is whole, and so is the incoming one when the hole closes.
    for (met, outgoing) in [(start, true), (met(&holed, &plain, 0.5), false)] {
        let Some(Less {
            outgoing: lacks,
            part: Part::Outline(only),
        }) = met.less
        else {
            panic!("both have the hole");
        };
        assert_eq!(lacks, outgoing);
        assert_eq!(figures(only.elements()).len(), 1);
    }
}

#[test]
fn a_hole_meets_a_hole_and_an_outline_the_outline_around_it() {
    let ring = |hole_first: bool, hole: &[(f64, f64)]| {
        let (a, b): ((&[_], bool), (&[_], bool)) = ((&SQUARE, true), (hole, true));
        drawn(&if hole_first { [b, a] } else { [a, b] })
    };
    let small: Vec<_> = HOLE.iter().map(|(x, y)| (x + 0.4, y - 0.4)).collect();
    let met = met(&ring(true, &HOLE), &ring(false, &small), 0.5);
    assert!(met.less.is_none());
    let region = region(met.path.elements()).expect("a region");
    let (low, high) = region.hole.expect("a hole").bounds();
    assert!(near(low, Point::new(0.3, 0.3)) && near(high, Point::new(0.7, 0.7)));
    let (low, high) = region.outer.bounds();
    assert!(near(low, Point::new(0.0, 0.0)) && near(high, Point::new(1.0, 1.0)));
}

#[test]
fn outlines_of_figures_beside_each_other_stay_apart() {
    let two = |x: f64| {
        let left: Vec<_> = SQUARE.iter().map(|(a, b)| (a * 0.4 + x, b * 0.4)).collect();
        let right: Vec<_> = SQUARE
            .iter()
            .map(|(a, b)| (a * 0.4, b * 0.4 + 0.6))
            .collect();
        drawn(&[(&left, true), (&right, true)])
    };
    let apart = |a: &Path, b: &Path| between(a, b, 0.5, &mut MOST_PIECES.clone()).err();
    assert_eq!(apart(&two(0.0), &two(0.6)), Some(Unmet::Apart));
    // An inner figure that goes the same way round is no hole a morph opens.
    let same: Vec<_> = HOLE.iter().rev().copied().collect();
    let inner = drawn(&[(&SQUARE, true), (&same, true)]);
    assert_eq!(
        apart(&inner, &drawn(&[(&SQUARE, true)])),
        Some(Unmet::Apart)
    );
    // One outline of any number of figures is itself all the way.
    assert_eq!(between_whole(&two(0.6), &two(0.6), 0.5), two(0.6));
}
