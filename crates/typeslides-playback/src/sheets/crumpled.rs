//! The sheet crumpled into a ball that falls.

use crate::ease::Ease;
use crate::solid::Point3;

use super::{Facet, Spot};

/// How the sheet is drawn together.
const CRUMPLING: Ease = Ease {
    over: (0.027, 0.615),
    bend: [0.366, 0.0, 0.69, 1.0],
};
/// What is left of its width and of its height, and how much nearer the middle its corners come than the
/// rest.
const CRUMPLED: (f64, f64) = (0.384, 0.467);
const CORNERS_IN: f64 = 0.583;
/// How far a point of the ball stands from where it would without a crease, in slide heights, and how far
/// the ball has turned, in radians, and sunk.
const CREASE: f64 = 0.082;
const BALL_TURNED: f64 = 0.134;
const BALL_SUNK: f64 = 0.03;
/// When the ball is let go, and how fast its fall quickens, in slide heights.
const LET_GO: f64 = 0.58;
const BALL_FALL: f64 = 4.76;
/// The light the ball has lost, and how much its creases change it.
const BALL_SHADE: f64 = 0.05;
const CREASE_SHADE: f64 = 0.04;
/// How finely the sheet is cut.
pub(super) const CRUMPLE_STEPS: (u32, u32) = (24, 16);

/// Two numbers from -1/2 to 1/2 for the `index`th point, spread evenly over the points: the steps are the
/// powers of the root of x^3 = x + 1.
fn crease(index: f64) -> (f64, f64) {
    let part = |step: f64| {
        let at = index * step + 0.5;
        at - libm::floor(at) - 0.5
    };
    (part(0.754_877_666_246_692_7), part(0.569_840_290_998_053_2))
}

/// The point of the sheet's net nearest the place `(s, t)`.
fn index(s: f64, t: f64) -> f64 {
    let (across, down) = CRUMPLE_STEPS;
    (t * f64::from(down)).round() * f64::from(across + 1) + (s * f64::from(across)).round()
}

pub(super) fn crumpled(aspect: f64, u: f64) -> impl Fn(f64, f64) -> Spot {
    let drawn = CRUMPLING.at(u);
    let fallen = (u - LET_GO).max(0.0);
    let down = BALL_SUNK * drawn + BALL_FALL * fallen * fallen;
    let (sin, cos) = libm::sincos(BALL_TURNED * drawn);
    move |s, t| {
        let (across, below) = (2.0 * s - 1.0, 2.0 * t - 1.0);
        let corner = 1.0 - CORNERS_IN * drawn * across * across * below * below;
        let (aside, under) = crease(index(s, t));
        let x = (s - 0.5) * aspect * (1.0 - (1.0 - CRUMPLED.0) * drawn) * corner
            + CREASE * drawn * aside;
        let y = (t - 0.5) * (1.0 - (1.0 - CRUMPLED.1) * drawn) * corner + CREASE * drawn * under;
        Spot {
            on: (s, t),
            at: Point3::new(x * cos - y * sin, x * sin + y * cos + down, 0.0),
        }
    }
}

/// The light on a piece of the ball.
pub(super) fn crumpled_light(u: f64, facet: &Facet) -> f64 {
    let (aside, _) = crease(index(facet.on.0, facet.on.1));
    1.0 - CRUMPLING.at(u) * (BALL_SHADE + CREASE_SHADE * aside)
}
