//! The sheet folded along its diagonal into a bird.

use std::f64::consts::PI;

use typecore_draw::WarpCell;

use crate::ease::Ease;
use crate::solid::Point3;

use super::{Facet, Spot, Stage, steps};

/// The part of the slide folded behind at either side, in slide widths, and how that is done.
const SIDES: f64 = 0.2;
const SIDES_FOLD: Ease = Ease {
    over: (0.055, 0.09),
    bend: [0.0, 0.0, 1.0, 1.0],
};
/// How what is left is folded along its diagonal, from the lower left corner to the upper right one: the
/// body of the bird, its tail to the left.
const BIRD_FOLD: Ease = Ease {
    over: (0.057, 0.178),
    bend: [0.378, 0.0, 0.585, 1.0],
};
/// How far the upper and the lower wing are folded away from the viewer, in radians, how far the head is
/// tilted to the viewer, and how far the bird is moved away, in slide heights.
const WING_UP: f64 = 1.203;
const WING_DOWN: f64 = 0.84;
const HEAD_NEAR: f64 = 0.07;
const BIRD_AWAY: f64 = 0.477;
/// The one stroke of the lower wing, in radians, from the start of the fold on, how long it takes, and how
/// far the body leans with it and back.
const STROKE: f64 = 1.287;
const STROKE_LENGTH: f64 = 0.635;
const LEAN: f64 = 0.579;
/// The flight: when it sets out to the right and when it rises, which power of the time it follows, and how
/// far it would come in a whole length, in slide heights.
const OFF_AT: f64 = 0.406;
const OFF_POWER: f64 = 1.853;
const OFF: Point3 = Point3::new(13.7, 0.0, -11.1);
const RISE_AT: f64 = 0.566;
const RISE_POWER: f64 = 1.666;
const RISE: f64 = 10.3;
/// The light the folded sheet has lost.
const BIRD_SHADE: f64 = 0.15;
/// How finely a wing is cut along the body and away from it.
const WING_STEPS: (u32, u32) = (8, 8);

/// The places of the points of the folded sheet at `u`: `x` and `y` are a point's place on the slide, in
/// slide heights from its middle.
fn folded(aspect: f64, u: f64) -> impl Fn(f64, f64) -> Point3 {
    let done = BIRD_FOLD.at(u);
    let stroke = ((u - BIRD_FOLD.over.0) / STROKE_LENGTH).clamp(0.0, 1.0);
    let struck = STROKE * (1.0 - libm::cos(PI * stroke)) / 2.0;
    let wings = [WING_UP * done, WING_DOWN * done - struck].map(libm::sincos);
    // Along the body to the head and across it to the upper wing, on the slide and as they stand.
    let half = (0.5 - SIDES) * aspect;
    let long = libm::hypot(half, 0.5);
    let along = (half / long, -0.5 / long);
    let lean = libm::sincos(LEAN * libm::sin(PI * stroke));
    let turned =
        |(x, y): (f64, f64)| Point3::new(x * lean.1 - y * lean.0, x * lean.0 + y * lean.1, 0.0);
    let (flat, across) = (turned(along), turned((along.1, -along.0)));
    let (sin, cos) = libm::sincos(HEAD_NEAR * done);
    let body = flat.times(cos).plus(Point3::new(0.0, 0.0, sin));
    let away = flat.times(sin).plus(Point3::new(0.0, 0.0, -cos));
    let power = |from: f64, power: f64| libm::pow((u - from).max(0.0), power);
    let moved = OFF.times(power(OFF_AT, OFF_POWER)).plus(Point3::new(
        0.0,
        -RISE * power(RISE_AT, RISE_POWER),
        -BIRD_AWAY * done,
    ));
    move |x, y| {
        let (s, n) = (x * along.0 + y * along.1, x * along.1 - y * along.0);
        let (sin, cos) = wings[usize::from(n < 0.0)];
        body.times(s)
            .plus(across.times(n * cos))
            .plus(away.times(n.abs() * sin))
            .plus(moved)
    }
}

/// The wing above the body or the one `below` it: a point `s` along the body and `t` of
/// the way from it to the wing's tip.
pub(super) fn wing(aspect: f64, below: bool, u: f64) -> impl Fn(f64, f64) -> Spot {
    let place = folded(aspect, u);
    let tip = if below {
        (1.0 - SIDES, 1.0)
    } else {
        (SIDES, 0.0)
    };
    move |s, t| {
        // From the head to the tail along the upper wing, so that both run clockwise on the slide.
        let s = if below { s } else { 1.0 - s };
        let root = (SIDES + s * (1.0 - 2.0 * SIDES), 1.0 - s);
        let on = (root.0 + (tip.0 - root.0) * t, root.1 + (tip.1 - root.1) * t);
        Spot {
            on,
            at: place((on.0 - 0.5) * aspect, on.1 - 0.5),
        }
    }
}

/// A side of the slide as it is folded behind: `s` of the way over the slide from its left edge or from the
/// fold.
fn side(aspect: f64, right: bool, u: f64) -> impl Fn(f64, f64) -> Spot {
    let place = folded(aspect, u);
    let (sin, cos) = libm::sincos(PI * SIDES_FOLD.at(u));
    let (from, fold, way) = if right {
        (1.0 - SIDES, 1.0 - SIDES, 1.0)
    } else {
        (0.0, SIDES, -1.0)
    };
    move |s, t| {
        let on = (from + SIDES * s, t);
        let far = (on.0 - fold).abs() * aspect;
        let hinge = place((fold - 0.5) * aspect, t - 0.5);
        Spot {
            on,
            at: hinge.plus(Point3::new(way * far * cos, 0.0, -far * sin)),
        }
    }
}

/// The cells of the bird at `u`: the sides while they are being folded, and over them the wings.
pub(super) fn bird(stage: &Stage, u: f64) -> Vec<WarpCell> {
    let aspect = stage.aspect();
    let mut facets: Vec<Facet> = Vec::new();
    if u < SIDES_FOLD.over.1 {
        for right in [false, true] {
            facets.extend(stage.facets(&steps(2), &steps(8), side(aspect, right, u)));
        }
    }
    let (along, out) = WING_STEPS;
    let mut wings: Vec<Facet> = [false, true]
        .into_iter()
        .flat_map(|below| stage.facets(&steps(along), &steps(out), wing(aspect, below, u)))
        .collect();
    wings.sort_by(|p, q| p.near.total_cmp(&q.near));
    facets.append(&mut wings);
    let light = 1.0 - BIRD_SHADE * BIRD_FOLD.at(u);
    facets.iter().map(|f| f.cell(light)).collect()
}
