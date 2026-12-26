//! The sheets that bend along an arc: the one that unrolls over the outgoing slide and the one peeled off
//! from a corner.

use std::f64::consts::PI;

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

impl Curl {
    /// How far the place `(s, t)` of the slide lies from its middle along the curl's direction and
    /// across it.
    fn along(&self, aspect: f64, s: f64, t: f64) -> (f64, f64) {
        let (sin, cos) = libm::sincos(self.direction.to_radians());
        let (x, y) = ((s - 0.5) * aspect, t - 0.5);
        (x * cos + y * sin, y * cos - x * sin)
    }

    pub(super) fn spot(&self, aspect: f64, s: f64, t: f64) -> Spot {
        let (sin, cos) = libm::sincos(self.direction.to_radians());
        let (d, side) = self.along(aspect, s, t);
        let past = (d - self.flat).max(0.0);
        let bent = (past / self.radius).min(self.turn.to_radians());
        let straight = past - self.radius * bent;
        let (up, level) = libm::sincos(bent);
        let e = d.min(self.flat) + self.radius * up + straight * level;
        Spot {
            on: (s, t),
            at: Point3::new(
                e * cos - side * sin,
                e * sin + side * cos,
                self.radius * (1.0 - level) + straight * up,
            ),
        }
    }

    /// Puts what lies farther along the sheet, which the arc lays over the rest, later.
    pub(super) fn sort(&self, aspect: f64, facets: &mut [Facet]) {
        let along = |f: &Facet| self.along(aspect, f.on.0, f.on.1).0;
        facets.sort_by(|p, q| along(p).total_cmp(&along(q)));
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

/// The way the sheet is peeled, clockwise from the right, and how far its arc turns it, in degrees.
const PEEL_DIRECTION: f64 = 44.0;
const PEEL_TURN: f64 = 164.0;
/// The line where the sheet leaves the flat goes from the lower right corner to the upper left past the
/// other one: how far, in shares of the way from the slide's middle to a corner, and its course.
const PEEL_WAY: f64 = 2.2;
const PEEL: Ease = Ease {
    over: (0.049, 0.951),
    bend: [0.413, 0.085, 1.0, 1.0],
};
/// The radius of the arc at its ends and what it gains halfway, between the two times it does.
const PEEL_RADIUS: f64 = 0.043;
const PEEL_WIDENING: f64 = 0.192;
const PEEL_WIDER: (f64, f64) = (0.393, 0.791);

pub(super) fn peel(aspect: f64, u: f64) -> Curl {
    let (sin, cos) = libm::sincos(PEEL_DIRECTION.to_radians());
    let corner = (aspect * cos + sin) / 2.0;
    let (from, to) = PEEL_WIDER;
    let wider = libm::sin(PI * ((u - from) / (to - from)).clamp(0.0, 1.0));
    let gained = PEEL_WIDENING * wider;
    Curl {
        direction: PEEL_DIRECTION,
        // The arc widens towards the flat part.
        flat: corner * (1.0 - PEEL_WAY * PEEL.at(u)) - gained,
        radius: PEEL_RADIUS + gained,
        turn: PEEL_TURN,
    }
}
