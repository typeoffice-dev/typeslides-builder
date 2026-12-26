//! The `p14` transitions that cut the slides into pieces, by rules measured in PowerPoint 16.114's
//! movies (`docs/design/playback.md`, 「조각으로 나누는 전환」;
//! `testing/powerpoint-probes/transition-geometry`).
//!
//! - The glitter: diamonds half a turn about their upright middle lines, the outgoing slide on
//!   their fronts and the incoming on their backs, in the light and before the camera of the
//!   checker (`crate::flip`). They start one after another across the slide, each put off by the
//!   next draw of the cells' random sequence.
//! - The vortex, in `crate::vortex`, and the shred, in `crate::shred`.
//!
//! Lengths are in slide heights and angles in degrees, clockwise.

use typecore_draw::{Group, Item, Point, Rect, Warp, WarpCell};

use crate::error::PlaybackError;
use crate::flip::{Draws, camera, darkening, unkeyed};
use crate::layers::black;
use crate::shred::shred;
use crate::solid::{Camera, Point3};
use crate::transition::Toward;
use crate::vortex::vortex;

/// A transition that cuts the slides into pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mosaic {
    /// `p14:glitter`, the pieces starting at the side `from`.
    Glitter { from: Toward, hexagons: bool },
    /// `p14:vortex`, running `towards` a side.
    Vortex { towards: Toward },
    /// `p14:shred` into strips or `rectangles`.
    Shred { rectangles: bool, out: bool },
}

impl Mosaic {
    /// Whether what is drawn is only near PowerPoint's: a glitter from another side than the left
    /// or in hexagons is drawn by the rule of the diamonds from the left, and a vortex towards
    /// another side by the rule of the one towards the right; every shred by that into strips going in.
    pub(crate) fn approximated(self) -> bool {
        match self {
            Self::Glitter { from, hexagons } => hexagons || from != Toward::Left,
            Self::Vortex { towards } => towards != Toward::Right,
            Self::Shred { rectangles, out } => rectangles || out,
        }
    }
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
        Mosaic::Glitter { from, .. } => glitter(a, b, bounds, from, u),
        Mosaic::Vortex { towards } => vortex(a, b, bounds, towards, u),
        Mosaic::Shred { .. } => shred(a, b, bounds, u),
    }
}

/// The diamonds of the glitter stand at every second point of a lattice of this many steps across
/// and down the slide, those of its edges included.
const DIAMONDS: (u32, u32) = (60, 30);
/// The share of the transition at which the first diamond would start with a draw of 0.
const FIRST: f64 = -0.0078;
/// How much later a diamond at the far side starts than one at the near side.
const SWEEP: f64 = 0.4569;
/// The most a diamond's start is put off by its draw.
const CHANCE: f64 = 0.2014;
/// How long a diamond takes for its half turn.
const TURN: f64 = 0.36;

/// The glitter at progress `u`: black, the backs of the diamonds in the incoming slide, and the
/// fronts in the outgoing one. Those that start at a side turn that side to the viewer.
fn glitter(
    a: Group,
    b: Group,
    bounds: Rect,
    from: Toward,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let camera = camera(bounds);
    let (columns, rows) = DIAMONDS;
    let level = matches!(from, Toward::Up | Toward::Down);
    let mirrored = matches!(from, Toward::Right | Toward::Down);
    let (mut fronts, mut backs) = (Vec::new(), Vec::new());
    // The draws go to two rows at a time from the bottom, along both from the left: the lower
    // row's diamonds stand at the even steps and the upper one's at the odd ones. A step past the
    // slide's edge takes its draw too.
    let mut draws = Draws::afresh();
    for pair in 0..=rows / 2 {
        for column in 0..columns + 2 {
            let chance = draws.next();
            let Some(row) = (rows - 2 * pair).checked_sub(column % 2) else {
                continue;
            };
            if column > columns {
                continue;
            }
            let share = if level {
                f64::from(row) / f64::from(rows)
            } else {
                f64::from(column) / f64::from(columns)
            };
            let share = if mirrored { 1.0 - share } else { share };
            let start = FIRST + SWEEP * share + CHANCE * chance;
            let turned = ((u - start) / TURN).clamp(0.0, 1.0) * 180.0;
            let cell = Diamond {
                middle: Point::new(
                    bounds.x + f64::from(column) / f64::from(columns) * bounds.width,
                    bounds.y + f64::from(row) / f64::from(rows) * bounds.height,
                ),
                half: (
                    bounds.width / f64::from(columns),
                    bounds.height / f64::from(rows),
                ),
            };
            let way = if mirrored { 1.0 } else { -1.0 };
            for (side, lean) in [(&mut fronts, turned), (&mut backs, turned - 180.0)] {
                cell.seen(&camera, bounds, level, way * lean, side);
            }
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

/// A diamond of the glitter, a corner up.
struct Diamond {
    middle: Point,
    /// Half its width and half its height.
    half: (f64, f64),
}

impl Diamond {
    /// Adds the face leaning by `lean` degrees about the level or the upright middle line to
    /// `side`, when it faces the camera: the triangles of it inside the slide.
    fn seen(
        &self,
        camera: &Camera,
        bounds: Rect,
        level: bool,
        lean: f64,
        side: &mut Vec<WarpCell>,
    ) {
        let centre = Point3::new(self.middle.x, self.middle.y, 0.0);
        let turn = |q: Point| Point3::new(q.x, q.y, 0.0).turned(level, centre, lean);
        let at = |x: f64, y: f64| {
            Point::new(
                self.middle.x + x * self.half.0,
                self.middle.y + y * self.half.1,
            )
        };
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        if !camera.sees_front(&corners.map(|(x, y)| turn(at(x, y)))) {
            return;
        }
        let shade = darkening(lean.to_radians());
        // A quarter lies in the slide or out of it: the lattice's lines run along its edges.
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
            let from = [self.middle, across, down];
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
