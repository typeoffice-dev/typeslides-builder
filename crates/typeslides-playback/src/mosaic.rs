//! The `p14` transitions that cut the slides into pieces, by rules measured in PowerPoint 16.114's
//! movies (`docs/design/playback.md`, 「조각으로 나누는 전환」;
//! `testing/powerpoint-probes/transition-geometry`).
//!
//! - The glitter: diamonds or hexagons half a turn about their upright middle lines, the outgoing
//!   slide on their fronts and the incoming on their backs, in the light and before the camera of
//!   the checker (`crate::flip`). They start one after another from the side `dir` names, each put
//!   off by the next draw of the cells' random sequence.
//! - The honeycomb, in `crate::honeycomb`, the vortex, in `crate::vortex`, and the shred, in
//!   `crate::shred`.
//!
//! Lengths are in slide heights and angles in degrees, clockwise.

use typecore_draw::{Group, Item, Point, Rect, Warp, WarpCell};

use crate::error::PlaybackError;
use crate::flip::{Draws, camera, darkening, unkeyed};
use crate::honeycomb::honeycomb;
use crate::layers::black;
use crate::shred::shred;
use crate::solid::{Camera, Point3};
use crate::transition::Toward;
use crate::vortex::vortex;

/// A transition that cuts the slides into pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mosaic {
    /// `p14:honeycomb`.
    Honeycomb,
    /// `p14:glitter`, the pieces starting at the side `from`.
    Glitter { from: Toward, hexagons: bool },
    /// `p14:vortex`, running `towards` a side.
    Vortex { towards: Toward },
    /// `p14:shred` into strips or `rectangles`.
    Shred { rectangles: bool, out: bool },
}

/// The slides `a` and `b` over `bounds` at progress `u` of `kind`.
pub(crate) fn compose(
    kind: Mosaic,
    a: Group,
    b: Group,
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    match kind {
        Mosaic::Honeycomb => honeycomb(a, b, bounds, u),
        Mosaic::Glitter { from, hexagons } => glitter(a, b, bounds, from, hexagons, u),
        Mosaic::Vortex { towards } => vortex(a, b, bounds, towards, u),
        Mosaic::Shred { rectangles, out } => shred(a, b, bounds, rectangles, out, u),
    }
}

/// The diamonds of the glitter stand at every second point of a lattice of this many steps across
/// and down the slide.
const DIAMONDS: (u32, u32) = (60, 30);
/// The steps from the first hexagon of a row to its last, and from the first row to the last; every
/// second row stands half a step to the right.
const HEXAGONS: (u32, u32) = (35, 32);
/// The share of the transition at which the first piece would start with a draw of 0.
const FIRST: f64 = -0.0078;
/// How much later a piece at the far side starts than one at the near side.
const SWEEP: f64 = 0.4569;
/// The most a piece's start is put off by its draw.
const CHANCE: f64 = 0.2014;
/// How long a piece takes for its half turn.
const TURN: f64 = 0.36;

/// The glitter at progress `u`: black, the backs of the pieces in the incoming slide, and the
/// fronts in the outgoing one. The pieces start in the order in which they lie from the side `from`.
fn glitter(
    a: Group,
    b: Group,
    bounds: Rect,
    from: Toward,
    hexagons: bool,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let camera = camera(bounds);
    let (mut fronts, mut backs) = (Vec::new(), Vec::new());
    let pieces = if hexagons {
        hexagon_pieces()
    } else {
        diamond_pieces()
    };
    for (piece, chance) in pieces {
        let (x, y) = piece.middle;
        let share = match from {
            Toward::Left | Toward::LeftUp | Toward::LeftDown => x,
            Toward::Right | Toward::RightUp | Toward::RightDown => 1.0 - x,
            Toward::Up => y,
            Toward::Down => 1.0 - y,
        };
        let start = FIRST + SWEEP * share + CHANCE * chance;
        let turned = ((u - start) / TURN).clamp(0.0, 1.0) * 180.0;
        for (side, lean) in [(&mut fronts, turned), (&mut backs, turned - 180.0)] {
            piece.seen(&camera, bounds, -lean, side);
        }
    }
    let mut items = vec![black(bounds)?];
    for (slide, cells) in [(b, backs), (a, fronts)] {
        if !cells.is_empty() {
            // A slide in cells names its elements to nobody: its copies carry no keys.
            items.push(Item::Warp(Warp::new(unkeyed(slide), bounds, cells)?));
        }
    }
    Ok(items)
}

/// The diamonds, each with its draw. The draws go to two rows at a time from the bottom, along both
/// from the left: the lower row's diamonds stand at the even steps and the upper one's at the odd
/// ones. A step past the slide's edge takes its draw too.
fn diamond_pieces() -> Vec<(Piece, f64)> {
    let (columns, rows) = DIAMONDS;
    let mut draws = Draws::afresh();
    let mut pieces = Vec::new();
    for pair in 0..=rows / 2 {
        for column in 0..columns + 2 {
            let chance = draws.next();
            let Some(row) = (rows - 2 * pair).checked_sub(column % 2) else {
                continue;
            };
            if column > columns {
                continue;
            }
            let (columns, rows) = (f64::from(columns), f64::from(rows));
            pieces.push((
                Piece {
                    middle: (f64::from(column) / columns, f64::from(row) / rows),
                    half: (1.0 / columns, 1.0 / rows),
                    outline: &[(1.0, 0.0), (0.0, 1.0)],
                },
                chance,
            ));
        }
    }
    pieces
}

/// The hexagons, each with its draw. The draws go to two rows at a time from the bottom, to the
/// lower row and the upper one by turns, but for the hexagons on the right edge, which follow from
/// the bottom up, and the topmost row, which comes last.
fn hexagon_pieces() -> Vec<(Piece, f64)> {
    let (columns, rows) = HEXAGONS;
    let pairs = (0..rows / 2).map(|pair| rows - 2 * pair);
    let places = pairs
        .clone()
        .flat_map(|low| (0..columns).flat_map(move |column| [(column, low), (column, low - 1)]))
        .chain(pairs.map(|low| (columns, low)))
        .chain((0..=columns).map(|column| (column, 0)));
    let mut draws = Draws::afresh();
    places
        .map(|(column, row)| {
            let across = f64::from(column) + 0.5 * f64::from(row % 2);
            let (columns, rows) = (f64::from(columns), f64::from(rows));
            let piece = Piece {
                middle: (across / columns, f64::from(row) / rows),
                half: (0.5 / columns, 2.0 / 3.0 / rows),
                outline: &[(1.0, 0.0), (1.0, 0.5), (0.0, 1.0)],
            };
            (piece, draws.next())
        })
        .collect()
}

/// A piece of the glitter, a corner up, in shares of the slide.
struct Piece {
    middle: (f64, f64),
    /// Half its width and half its height.
    half: (f64, f64),
    /// A quarter of its outline, from the side to the corner, in halves of its size.
    outline: &'static [(f64, f64)],
}

impl Piece {
    /// Adds the face leaning by `lean` degrees about its upright middle line to `side`, when it
    /// faces the camera: the triangles of it inside the slide.
    fn seen(&self, camera: &Camera, bounds: Rect, lean: f64, side: &mut Vec<WarpCell>) {
        let at = |x: f64, y: f64| {
            Point::new(
                bounds.x + (self.middle.0 + x * self.half.0) * bounds.width,
                bounds.y + (self.middle.1 + y * self.half.1) * bounds.height,
            )
        };
        let middle = at(0.0, 0.0);
        let centre = Point3::new(middle.x, middle.y, 0.0);
        let turn = |q: Point| Point3::new(q.x, q.y, 0.0).turned(false, centre, lean);
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        if !camera.sees_front(&corners.map(|(x, y)| turn(at(x, y)))) {
            return;
        }
        let shade = darkening(lean.to_radians());
        // A quarter lies in the slide or out of it: the edges run through middles and sides.
        let edge = 1e-6 * bounds.height;
        for (x, y) in corners {
            let (across, down) = (at(x, 0.0), at(0.0, y));
            if across.x < bounds.x - edge
                || across.x > bounds.right() + edge
                || down.y < bounds.y - edge
                || down.y > bounds.bottom() + edge
            {
                continue;
            }
            for pair in self.outline.windows(2) {
                let &[p, q] = pair else { continue };
                let from = [middle, at(x * p.0, y * p.1), at(x * q.0, y * q.1)];
                let [Some(p), Some(q), Some(r)] = from.map(|q| camera.project(turn(q))) else {
                    continue;
                };
                side.push(WarpCell {
                    from,
                    to: [p, q, r],
                    shade,
                });
            }
        }
    }
}
