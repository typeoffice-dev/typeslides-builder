//! The sheet folded into an airplane.

use std::f64::consts::PI;

use typecore_draw::{Point, WarpCell};

use crate::ease::Ease;
use crate::solid::Point3;

use super::{LIGHT_EDGE_ON, Spot, Stage, light, steps};

/// The airplane: the cuts from the middle of the upper edge to the lower one, and the folds of the
/// keel between them, both by how far from the middle they reach the lower edge, in slide widths.
const CUT: f64 = 0.39;
const KEEL: f64 = 0.15;

/// The corner pieces: how long they grow faster and how much.
const ASIDE_QUICKENS: f64 = 0.093;
const ASIDE_PACE: f64 = 11.3;

/// How far a corner piece beyond a cut has gone aside at `u`, in slide widths: ever faster at first,
/// then at one speed.
fn aside(u: f64) -> f64 {
    let quickening = u.min(ASIDE_QUICKENS);
    ASIDE_PACE * quickening * (2.0 * u - quickening)
}

/// The turn of the airplane, and the folding of its keel and wings.
const AIRPLANE_TURN: Ease = Ease {
    over: (0.045, 0.594),
    bend: [0.359, 0.0, 0.377, 1.0],
};
const AIRPLANE_FOLD: Ease = Ease {
    over: (0.164, 0.769),
    bend: [0.015, 0.35, 0.116, 1.0],
};
/// How far its keel and its wings are folded in the end, in radians, and how it is turned, about the line
/// along this and by its length.
const KEEL_FOLDED: f64 = 1.187;
const WINGS_FOLDED: f64 = 1.079;
const AIRPLANE_TURNED: Point3 = Point3::new(0.675, -0.551, 0.598);
/// The point it turns about, below the middle of the slide's upper edge.
const AIRPLANE_PIVOT: Point3 = Point3::new(0.0, 0.678, 0.0);
/// How far that point drifts before it flies off, on half a wave of the cosine.
const AIRPLANE_DRIFT: Point3 = Point3::new(-0.484, 0.234, -0.107);
/// The part of the length after which it flies off, ever faster, and how far it would come in a whole
/// length.
const AIRPLANE_OFF: f64 = 0.79;
const AIRPLANE_FLIGHT: Point3 = Point3::new(96.7, -86.3, -48.0);

/// Where the folded sheet stands, for a point `s` of the way from the left cut to the right one (-1
/// to 1) and `t` down the slide.
pub(super) fn airplane(aspect: f64, u: f64) -> impl Fn(f64, f64) -> Spot {
    let folded = AIRPLANE_FOLD.at(u);
    let (keel_sin, keel_cos) = libm::sincos(KEEL_FOLDED * folded);
    let (wing_sin, wing_cos) = libm::sincos(WINGS_FOLDED * folded);
    // The fold between the keel and a wing, as an angle from the middle line at the upper edge.
    let fold = libm::atan(KEEL * aspect);
    let turn = AIRPLANE_TURNED.times(AIRPLANE_TURN.at(u));
    let way = (1.0 - libm::cos(PI * (u / AIRPLANE_OFF).clamp(0.0, 1.0))) / 2.0;
    let since = (u - AIRPLANE_OFF).max(0.0);
    let moved = AIRPLANE_DRIFT
        .times(way)
        .plus(AIRPLANE_FLIGHT.times(since * since));
    // A direction in the plane of the right half of the keel, by its angle from the middle line.
    let in_keel = move |angle: f64| {
        let (sin, cos) = libm::sincos(angle);
        Point3::new(sin * keel_cos, cos, sin * keel_sin)
    };
    move |s, t| {
        let on = (0.5 + s * CUT * t, t);
        let (x, y) = ((s * CUT * t * aspect).abs(), t);
        let (far, angle) = (libm::hypot(x, y), libm::atan2(x, y));
        let along = in_keel(angle.min(fold));
        let direction = if angle > fold {
            let across = in_keel(fold + PI / 2.0);
            let raised = along.cross(across);
            let (sin, cos) = libm::sincos(angle - fold);
            along
                .times(cos)
                .plus(across.times(sin * wing_cos))
                .plus(raised.times(sin * wing_sin))
        } else {
            along
        };
        let mut at = direction.times(far);
        if s < 0.0 {
            at.x = -at.x;
        }
        let at = at
            .minus(AIRPLANE_PIVOT)
            .turned_by(turn)
            .plus(AIRPLANE_PIVOT)
            .plus(moved)
            .minus(Point3::new(0.0, 0.5, 0.0));
        Spot { on, at }
    }
}

/// The cells of the airplane, the farther first, and over them those of the two corner pieces.
pub(super) fn airplane_cells(stage: &Stage, u: f64) -> Vec<WarpCell> {
    let fold = KEEL / CUT;
    let part = |from: f64, to: f64| steps(4).into_iter().map(move |s| from + (to - from) * s);
    let across: Vec<f64> = part(-1.0, -fold)
        .chain(part(-fold, fold).skip(1))
        .chain(part(fold, 1.0).skip(1))
        .collect();
    let mut facets = stage.facets(&across, &steps(8), airplane(stage.aspect(), u));
    facets.sort_by(|p, q| p.near.total_cmp(&q.near));
    let mut cells: Vec<WarpCell> = facets
        .iter()
        .map(|f| f.cell(light(LIGHT_EDGE_ON, f.lean.abs())))
        .collect();
    let (r, gone) = (stage.bounds, aside(u) * stage.bounds.width);
    let at = |s: f64, t: f64| Point::new(r.x + s * r.width, r.y + t * r.height);
    for (edge, way) in [(0.0, -1.0), (1.0, 1.0)] {
        let corners = [
            at(edge, 0.0),
            at(0.5, 0.0),
            at(0.5 + way * CUT, 1.0),
            at(edge, 1.0),
        ];
        for from in [
            [corners[0], corners[1], corners[2]],
            [corners[0], corners[2], corners[3]],
        ] {
            cells.push(WarpCell {
                from,
                to: from.map(|p| Point::new(p.x + way * gone, p.y)),
                shade: 0.0,
            });
        }
    }
    cells
}
