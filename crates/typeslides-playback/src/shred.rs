//! The shred into strips (`p14:shred`), by the rule measured in PowerPoint 16.114's movie
//! (`docs/design/playback.md`, 「조각으로 나누는 전환」; `testing/powerpoint-probes/transition-geometry`).
//!
//! Upright cuts, each with one jump aside at some height, part a slide into strips. The camera
//! moves on a straight line up and to the left while it keeps looking at the slide's middle, the
//! strips draw apart along the slide's normal, every other one towards the viewer, and then fly
//! off. The outgoing slide does so in the first [`HANDOVER`] of the transition; the incoming one
//! runs the same way backwards in the rest, along the same cuts.
//!
//! Lengths are in slide heights.

use typecore_draw::{Group, Item, Rect, Warp, WarpCell};

use crate::error::PlaybackError;
use crate::flip::{Draws, camera, unkeyed};
use crate::layers::black;
use crate::solid::{Point3, face};

/// The strips across the slide.
const STRIPS: u32 = 25;
/// The outgoing slide's share of the transition.
const HANDOVER: f64 = 0.6;
/// Where the camera goes from its place before the slide's middle: left, up and away from it.
const AWAY: [f64; 3] = [-0.7, -0.6, 0.35];
/// The least distance of a strip from the slide's plane before the flight, and what a draw adds.
const APART: (f64, f64) = (0.05, 0.375);
/// How far a strip of the middle speed flies.
const FLIGHT: f64 = 7.4;

/// The steps down a strip as high as the slide in which its perspective is followed.
const MESH: f64 = 24.0;

/// A slide's part of the transition: the share of it at which the strips are apart, and the part
/// of it, from that share on, in which they fly.
struct Course {
    apart: f64,
    flight: (f64, f64),
}

const OUT: Course = Course {
    apart: 0.8,
    flight: (0.8, 0.995),
};
const INTO: Course = Course {
    apart: 0.6,
    flight: (0.6, 1.0),
};

/// An edge of a strip: how far across the slide it stands over the height `turn` and under it,
/// all three as shares of the slide.
#[derive(Clone, Copy, Debug)]
struct Cut {
    over: f64,
    turn: f64,
    under: f64,
}

impl Cut {
    const fn straight(across: f64) -> Self {
        Self {
            over: across,
            turn: 0.0,
            under: across,
        }
    }

    fn at(self, down: f64) -> f64 {
        if down < self.turn {
            self.over
        } else {
            self.under
        }
    }
}

/// A strip: its edges, how far from the slide's plane it draws, towards the viewer above 0, and
/// how fast it flies.
#[derive(Clone, Copy, Debug)]
struct Strip {
    left: Cut,
    right: Cut,
    apart: f64,
    speed: f64,
}

/// The next draw, a tenth of the range kept free at both its ends.
fn inner(draws: &mut Draws) -> f64 {
    0.1 + 0.8 * draws.next()
}

/// The strips of a slide from the left. The cuts take three draws each, from the right: where the
/// cut stands at the bottom, about the middle between two even strips' edges, how high it turns,
/// and how far it leans at the top towards the cut to its right. Then each strip takes two, from
/// the left: its distance and its speed.
fn strips() -> Vec<Strip> {
    /// How much lower a cut turns than the one to its right at least when it stands under that
    /// one's upper part.
    const CLEAR: f64 = 0.07;
    let n = f64::from(STRIPS);
    let mut draws = Draws::afresh();
    let mut edges = vec![Cut::straight(1.0)];
    let mut right = Cut::straight(1.0);
    for k in (1..STRIPS).rev() {
        let under = (f64::from(k) - 0.5 + inner(&mut draws)) / n;
        let turn = 1.0 - inner(&mut draws);
        // Above its own turn the cut is held off by the part of its neighbour that stands there.
        let reach = if right.turn > turn + CLEAR {
            right.over
        } else {
            right.under
        };
        let over = under + inner(&mut draws) * (reach - under);
        right = Cut { over, turn, under };
        edges.push(right);
    }
    edges.push(Cut::straight(0.0));
    edges.reverse();
    let mut towards = 1.0;
    edges
        .windows(2)
        .map(|pair| {
            let apart = towards * (APART.0 + APART.1 * draws.next());
            towards = -towards;
            Strip {
                left: pair[0],
                right: pair[1],
                apart,
                speed: 0.5 + draws.next(),
            }
        })
        .collect()
}

/// Slow at both ends: a parabola to the middle and one from it.
fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 {
        2.0 * x * x
    } else {
        1.0 - 2.0 * (1.0 - x) * (1.0 - x)
    }
}

/// The shred into strips at progress `u`: black, then the strips of the slide whose part it is,
/// the farthest first.
pub(crate) fn shred(a: Group, b: Group, bounds: Rect, u: f64) -> Result<Vec<Item>, PlaybackError> {
    let (slide, course, t) = if u < HANDOVER {
        (a, OUT, u / HANDOVER)
    } else {
        (b, INTO, (1.0 - u) / (1.0 - HANDOVER))
    };
    let camera = camera(bounds);
    let h = bounds.height;
    // The camera stays where it is and the slide is turned and moved instead.
    let far = camera.distance / h;
    let gone = ease(t);
    let [x, y, z] = [AWAY[0] * gone, AWAY[1] * gone, far + AWAY[2] * gone];
    let level = libm::hypot(x, z);
    let (aside, up) = (libm::atan2(x, z), libm::atan2(y, level));
    let back = (libm::hypot(level, y) - far) * h;
    let middle = Point3::new(camera.centre.x, camera.centre.y, 0.0);
    let apart = libm::pow(ease(t / course.apart), 2.0);
    let (from, to) = course.flight;
    let flown = FLIGHT * libm::pow(((t - from) / (to - from)).max(0.0), 6.0);
    let mut strips = strips();
    let distance = |s: &Strip| s.apart * apart + s.apart.signum() * s.speed * flown;
    strips.sort_by(|p, q| distance(p).total_cmp(&distance(q)));
    let mut cells: Vec<WarpCell> = Vec::new();
    for strip in &strips {
        let off = distance(strip) * h;
        let place = |across: f64, down: f64| {
            let p = Point3::new(
                bounds.x + across * bounds.width,
                bounds.y + down * bounds.height,
                off,
            )
            .turned_about_y(middle, aside.to_degrees())
            .turned_about_x(middle, up.to_degrees());
            Point3::new(p.x, p.y, p.z - back)
        };
        let mut turns = [0.0, strip.left.turn, strip.right.turn, 1.0];
        turns.sort_by(f64::total_cmp);
        for part in turns.windows(2) {
            let (top, bottom) = (part[0], part[1]);
            let height = (top + bottom) / 2.0;
            let (left, right) = (strip.left.at(height), strip.right.at(height));
            if bottom <= top || right <= left {
                continue;
            }
            let source = Rect::new(
                bounds.x + left * bounds.width,
                bounds.y + top * bounds.height,
                (right - left) * bounds.width,
                (bottom - top) * bounds.height,
            );
            let corners = [(left, top), (right, top), (right, bottom), (left, bottom)]
                .map(|(x, y)| place(x, y));
            // A piece is at most the slide's height: few enough steps for a count.
            let down = ((bottom - top) * MESH).ceil() as u32;
            cells.extend(face(&camera, source, corners, (2, down), 0.0));
        }
    }
    let mut items = vec![black(bounds)?];
    if !cells.is_empty() {
        // A slide in pieces names its elements to nobody: its copy carries no keys.
        items.push(Item::Warp(Warp::new(unkeyed(slide), bounds, cells)?));
    }
    Ok(items)
}
