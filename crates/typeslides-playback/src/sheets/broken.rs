//! The outgoing slide broken by a blow into pieces that fly apart and fall.

use std::f64::consts::{PI, TAU};

use typecore_draw::{Point, WarpCell};

use super::{Stage, twice_area};

/// Where the blow lands, below the slide's middle, in slide heights, and when.
const BLOW_BELOW: f64 = 0.02;
const BLOW_AT: f64 = 0.1;
/// How fast the fall of every piece quickens, in slide heights.
const PIECES_FALL: f64 = 1.95;
/// How fast a piece at the blow flies from it, in slide heights a length, how far from the blow little is
/// left of that, and how much faster the pieces below it go down.
const PIECES_FLY: f64 = 0.435;
const BLOW_REACH: f64 = 0.2;
const FLY_DOWN: f64 = 3.28;
/// The cracks that run from the blow, and how far one stands from an even spread, in shares of the angle
/// between two.
const CRACKS: u32 = 18;
const CRACK_OFF: f64 = 0.5;
/// How far from the blow the slide is broken across between two cracks, in slide heights, and by which
/// shares of that it differs.
const ACROSS: [f64; 2] = [0.3, 0.6];
const ACROSS_SHARES: (f64, f64) = (0.75, 0.5);
/// The light the pieces lose, and how long that takes.
const PIECES_SHADE: f64 = 0.03;
const PIECES_SHADES: f64 = 0.3;

/// The fractions of the multiples of the golden section, which spread evenly without a pattern.
fn spread(i: u32) -> f64 {
    let at = f64::from(i) * 0.618_033_988_749_894_9;
    at - libm::floor(at)
}

/// The part of the convex `shape` where `side` is not below 0.
fn kept(shape: &[Point], side: impl Fn(Point) -> f64) -> Vec<Point> {
    let mut out = Vec::with_capacity(shape.len() + 1);
    for (i, &p) in shape.iter().enumerate() {
        let q = shape[(i + 1) % shape.len()];
        let (a, b) = (side(p), side(q));
        if a >= 0.0 {
            out.push(p);
        }
        if (a >= 0.0) != (b >= 0.0) {
            let k = a / (a - b);
            out.push(Point::new(p.x + (q.x - p.x) * k, p.y + (q.y - p.y) * k));
        }
    }
    out
}

/// The middle of the area of a convex shape, `None` for one without an area.
fn middle(shape: &[Point]) -> Option<Point> {
    let first = *shape.first()?;
    let (mut area, mut x, mut y) = (0.0, 0.0, 0.0);
    for pair in shape.windows(2).skip(1) {
        let (p, q) = (pair[0], pair[1]);
        let part = (p.x - first.x) * (q.y - first.y) - (q.x - first.x) * (p.y - first.y);
        area += part;
        x += part * (first.x + p.x + q.x) / 3.0;
        y += part * (first.y + p.y + q.y) / 3.0;
    }
    (area > 1e-9).then(|| Point::new(x / area, y / area))
}

/// The pieces of a slide `aspect` as wide as high, in slide heights from the blow, each with its middle:
/// the farthest from the blow first.
pub(super) fn pieces(aspect: f64) -> Vec<(Vec<Point>, Point)> {
    let crack = |i: u32| {
        let off = CRACK_OFF * (spread(i % CRACKS) - 0.5);
        TAU * (f64::from(i) + off) / f64::from(CRACKS)
    };
    // Past every corner of the slide, the edge between two cracks being straight.
    let far = (aspect + 1.0) / libm::cos(PI / f64::from(CRACKS) * (1.0 + CRACK_OFF));
    let mut out = Vec::new();
    for i in 0..CRACKS {
        let edges = [crack(i), crack(i + 1)].map(libm::sincos);
        let share = ACROSS_SHARES.0 + ACROSS_SHARES.1 * spread(3 * i);
        let rings = [0.0, ACROSS[0] * share, ACROSS[1] * share, far];
        for ring in rings.windows(2) {
            let at = |r: f64, (sin, cos): (f64, f64)| Point::new(r * cos, r * sin);
            let mut shape = vec![
                at(ring[0], edges[0]),
                at(ring[1], edges[0]),
                at(ring[1], edges[1]),
                at(ring[0], edges[1]),
            ];
            shape = kept(&shape, |p| p.x + aspect / 2.0);
            shape = kept(&shape, |p| aspect / 2.0 - p.x);
            shape = kept(&shape, |p| p.y + BLOW_BELOW + 0.5);
            shape = kept(&shape, |p| 0.5 - BLOW_BELOW - p.y);
            if let Some(middle) = middle(&shape) {
                out.push((shape, middle));
            }
        }
    }
    let away = |p: &Point| libm::hypot(p.x, p.y);
    out.sort_by(|(_, p), (_, q)| away(q).total_cmp(&away(p)));
    out
}

/// How far a piece with its middle at `at` from the blow has gone at `u`, in slide heights.
fn gone(at: Point, u: f64) -> Point {
    let since = (u - BLOW_AT).max(0.0);
    let away = libm::hypot(at.x, at.y).max(1e-9);
    let reach = away / BLOW_REACH;
    let flown = PIECES_FLY * libm::exp(-reach * reach) * since / away;
    let down = if at.y > 0.0 { FLY_DOWN } else { 1.0 };
    Point::new(
        at.x * flown,
        at.y * flown * down + PIECES_FALL * since * since,
    )
}

/// The cells of the pieces at `u`, what lies over the rest later.
pub(super) fn broken(stage: &Stage, u: f64) -> Vec<WarpCell> {
    let (centre, h) = (stage.camera.centre, stage.bounds.height);
    let shade = PIECES_SHADE * ((u - BLOW_AT) / PIECES_SHADES).clamp(0.0, 1.0);
    let place = |p: Point, by: Point| {
        Point::new(
            centre.x + (p.x + by.x) * h,
            centre.y + (p.y + by.y + BLOW_BELOW) * h,
        )
    };
    let mut cells = Vec::new();
    for (shape, middle) in pieces(stage.aspect()) {
        let by = gone(middle, u);
        for pair in shape.windows(2).skip(1) {
            let corners = [shape[0], pair[0], pair[1]];
            if twice_area(corners) <= 1e-9 {
                continue;
            }
            cells.push(WarpCell {
                from: corners.map(|p| place(p, Point::new(0.0, 0.0))),
                to: corners.map(|p| place(p, by)),
                shade,
            });
        }
    }
    cells
}
