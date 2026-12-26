//! The sheets that curl: the one that unrolls over the outgoing slide along an arc and the one peeled off
//! from a corner by a bend that sets in softly.

use crate::ease::Ease;
use crate::solid::Point3;

use super::{Facet, Spot};

/// A sheet flat up to a line, bent along an arc towards the viewer beyond it, and straight again past
/// the arc.
#[derive(Clone, Copy, Debug)]
pub(super) struct Curl {
    /// The direction across the line, from the flat part to the bent one, clockwise from the right,
    /// in degrees.
    direction: f64,
    /// How far from the slide's middle that way the flat part ends, in slide heights.
    flat: f64,
    radius: f64,
    /// How far the arc turns the sheet, in degrees.
    turn: f64,
}

/// How far the place `(s, t)` of the slide lies from its middle along `direction`, in degrees clockwise
/// from the right, and across it.
fn along(direction: f64, aspect: f64, s: f64, t: f64) -> (f64, f64) {
    let (sin, cos) = libm::sincos(direction.to_radians());
    let (x, y) = ((s - 0.5) * aspect, t - 0.5);
    (x * cos + y * sin, y * cos - x * sin)
}

/// Where a point stands that is `far` along `direction`, `side` across it and `up` from the slide.
fn standing(direction: f64, far: f64, side: f64, up: f64) -> Point3 {
    let (sin, cos) = libm::sincos(direction.to_radians());
    Point3::new(far * cos - side * sin, far * sin + side * cos, up)
}

/// Puts what lies farther along the sheet, which a curl lays over the rest, later.
fn sort(direction: f64, aspect: f64, facets: &mut [Facet]) {
    let far = |f: &Facet| along(direction, aspect, f.on.0, f.on.1).0;
    facets.sort_by(|p, q| far(p).total_cmp(&far(q)));
}

impl Curl {
    pub(super) fn spot(&self, aspect: f64, s: f64, t: f64) -> Spot {
        let (d, side) = along(self.direction, aspect, s, t);
        let past = (d - self.flat).max(0.0);
        let bent = (past / self.radius).min(self.turn.to_radians());
        let straight = past - self.radius * bent;
        let (up, level) = libm::sincos(bent);
        let far = d.min(self.flat) + self.radius * up + straight * level;
        Spot {
            on: (s, t),
            at: standing(
                self.direction,
                far,
                side,
                self.radius * (1.0 - level) + straight * up,
            ),
        }
    }

    pub(super) fn sort(&self, aspect: f64, facets: &mut [Facet]) {
        sort(self.direction, aspect, facets);
    }
}

/// The part of the length before the draped slide comes into view.
pub(super) const DRAPE_SEEN: f64 = 0.315;

/// Where the draped slide's flat part ends as it comes into view, below the slide's middle, and how fast
/// that line goes down, in slide heights a length.
const DRAPE_LINE: f64 = -0.645;
const DRAPE_SPEED: f64 = 2.84;
/// The radius of its arc, and how the arc opens: from when, by how much and how suddenly.
const DRAPE_RADIUS: f64 = 0.197;
const DRAPE_OPENS: f64 = 0.299;
const DRAPE_OPENING: f64 = 101.0;
const DRAPE_SUDDEN: f64 = 4.03;
/// How far the arc turns the sheet as it comes into view, how much more a length and at most, in
/// degrees.
const DRAPE_TURN: f64 = 67.6;
const DRAPE_TURNING: f64 = 1296.0;
const DRAPE_TURN_MOST: f64 = 330.0;
/// How the line leans from the level as it comes into view, how much more a length and until when, in
/// degrees.
const DRAPE_LEAN: f64 = 0.29;
const DRAPE_LEANING: f64 = 19.1;
const DRAPE_LEANS_UNTIL: f64 = 0.46;

/// The incoming slide on its way down: the line goes down at a steady speed, the arc opens and turns
/// more of the sheet back.
pub(super) fn drape(u: f64) -> Curl {
    let seen = u - DRAPE_SEEN;
    Curl {
        direction: 90.0 + DRAPE_LEAN + DRAPE_LEANING * (u.min(DRAPE_LEANS_UNTIL) - DRAPE_SEEN),
        flat: DRAPE_LINE + DRAPE_SPEED * seen,
        radius: DRAPE_RADIUS + DRAPE_OPENING * libm::pow((u - DRAPE_OPENS).max(0.0), DRAPE_SUDDEN),
        turn: (DRAPE_TURN + DRAPE_TURNING * seen).min(DRAPE_TURN_MOST),
    }
}

/// The way the sheet is peeled at the start, clockwise from the right, and how that turns a length, in
/// degrees.
const PEEL_DIRECTION: f64 = 38.0;
const PEEL_DIRECTION_TURNS: f64 = 8.0;
/// The line where the sheet leaves the flat goes from the lower right corner past the upper left one: how
/// far, in shares of the corner's distance from the middle, and its course.
const PEEL_WAY: f64 = 2.5;
const PEEL: Ease = Ease {
    over: (0.011, 1.102),
    bend: [0.313, 0.161, 0.919, 1.0],
};
/// The length over which the sheet bends, in slide heights: how it grows a length and its least.
const PEEL_BEND_GROWS: f64 = 1.24;
const PEEL_BEND_LEAST: f64 = 0.05;
/// How far the bend turns the sheet at the start and how much less a length, in degrees.
const PEEL_TURN: f64 = 187.0;
const PEEL_TURN_LESS: f64 = 50.0;
/// How softly the bend sets in and ends, as the `x1` and `x2` of a CSS timing curve: each at the start and
/// how much less a length. Late in the peel most of the bend stands at its beginning.
const PEEL_SOFT: [(f64, f64); 2] = [(0.975, 1.557), (3.12, 3.78)];
/// The steps in which the bend is added up.
const PEEL_BEND_STEPS: usize = 64;

/// A sheet flat up to a line, bent towards the viewer over a length past it and straight beyond.
#[derive(Clone, Debug)]
pub(super) struct Peel {
    direction: f64,
    /// How far from the slide's middle that way the flat part ends, in slide heights.
    flat: f64,
    /// Over which length the sheet bends, in slide heights, and by which angle in the end, in radians.
    length: f64,
    turn: f64,
    /// How far on and up the sheet has come at every even step of the bend, in shares of its length.
    bend: Vec<(f64, f64)>,
}

/// The outgoing slide on its way off from the corner.
pub(super) fn peel(aspect: f64, u: f64) -> Peel {
    let direction = PEEL_DIRECTION + PEEL_DIRECTION_TURNS * u;
    let corner = along(direction, aspect, 1.0, 1.0).0;
    let turn = (PEEL_TURN - PEEL_TURN_LESS * u).to_radians();
    let [x1, x2] = PEEL_SOFT.map(|(start, less)| (start - less * u).clamp(0.0, 1.0));
    let ease = Ease {
        over: (0.0, 1.0),
        bend: [x1, 0.0, x2, 1.0],
    };
    let step = 1.0 / PEEL_BEND_STEPS as f64;
    let (mut on, mut up) = (0.0, 0.0);
    let mut bend = vec![(on, up)];
    for i in 0..PEEL_BEND_STEPS {
        let (sin, cos) = libm::sincos(turn * ease.at((i as f64 + 0.5) * step));
        on += cos * step;
        up += sin * step;
        bend.push((on, up));
    }
    Peel {
        direction,
        flat: corner * (1.0 - PEEL_WAY * PEEL.at(u)),
        length: (PEEL_BEND_GROWS * u).max(PEEL_BEND_LEAST),
        turn,
        bend,
    }
}

impl Peel {
    /// How far on and up the sheet has come `past` the line.
    fn bent(&self, past: f64) -> (f64, f64) {
        let at = (past / self.length).min(1.0) * PEEL_BEND_STEPS as f64;
        // The step the point stands in, the last one for the end of the bend.
        let step = (at as usize).min(PEEL_BEND_STEPS - 1);
        let (from, to) = (self.bend[step], self.bend[step + 1]);
        let share = at - step as f64;
        let straight = (past - self.length).max(0.0);
        let (sin, cos) = libm::sincos(self.turn);
        (
            self.length * (from.0 + (to.0 - from.0) * share) + straight * cos,
            self.length * (from.1 + (to.1 - from.1) * share) + straight * sin,
        )
    }

    pub(super) fn spot(&self, aspect: f64, s: f64, t: f64) -> Spot {
        let (d, side) = along(self.direction, aspect, s, t);
        let (on, up) = self.bent((d - self.flat).max(0.0));
        Spot {
            on: (s, t),
            at: standing(self.direction, d.min(self.flat) + on, side, up),
        }
    }

    pub(super) fn sort(&self, aspect: f64, facets: &mut [Facet]) {
        sort(self.direction, aspect, facets);
    }
}
