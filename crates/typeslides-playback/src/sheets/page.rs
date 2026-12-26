//! The sheets of the page curls: one drawn off over a rise, and half a slide turned at a hinge as a page.

use std::f64::consts::PI;

use typecore_draw::{Clip, EdgeMode, FillRule, Group, Item, Path, Point, Rect};

use crate::ease::Ease;
use crate::error::PlaybackError;
use crate::flip::unkeyed;
use crate::solid::Point3;

use super::{LIGHT_EDGE_ON, Spot, Stage, light, steps};

/// How far the sheet of `pageCurlSingle` goes to the left, in slide widths, and its course.
const SLIDE_OFF_WAY: f64 = 1.315;
const SLIDE_OFF: Ease = Ease {
    over: (0.307, 1.048),
    bend: [0.345, 0.0, 0.747, 1.0],
};
/// The rise the sheet goes up: its height at most and the course to it, how far left of the slide's
/// middle it stands halfway, in slide widths, and how gently it slopes.
const RISE: f64 = 0.5;
const RISE_MIDDLE: f64 = 0.169;
const RISE_SLOPE: f64 = 0.138;
const RAISE: Ease = Ease {
    over: (0.1, 0.964),
    bend: [0.488, 0.0, 0.231, 1.0],
};
/// How finely that sheet is cut across, and followed along its rise.
pub(super) const SLIDING: u32 = 48;

/// The sheet drawn off to the left over a rise that keeps its place: `z = most / (1 + e^((x - middle) /
/// RISE_SLOPE))`.
pub(super) fn slide_off(aspect: f64, u: f64) -> impl Fn(f64, f64) -> Spot {
    let right = aspect * (0.5 - SLIDE_OFF_WAY * SLIDE_OFF.at(u));
    let most = RISE * RAISE.at(u);
    let rise = move |x: f64| most / (1.0 + libm::exp((x + RISE_MIDDLE * aspect) / RISE_SLOPE));
    // Where each step along the sheet from its right edge stands: steps of its own length, each half
    // taken on the slope at the middle of the step.
    let step = aspect / f64::from(SLIDING);
    let mut places = vec![Point3::new(right, 0.0, rise(right))];
    let mut x = right;
    for _ in 0..SLIDING {
        let slope = |x: f64| (rise(x - 1e-4) - rise(x + 1e-4)) / 2e-4;
        let half = x - step / 2.0 / libm::hypot(1.0, slope(x));
        x -= step / libm::hypot(1.0, slope(half));
        places.push(Point3::new(x, 0.0, rise(x)));
    }
    move |s, t| {
        // A step of the grid, the last one at the left edge.
        let place =
            places[(((1.0 - s) * f64::from(SLIDING)).round() as usize).min(places.len() - 1)];
        Spot {
            on: (s, t),
            at: Point3::new(place.x, t - 0.5, place.z),
        }
    }
}

/// How far the page at its hinge has turned, a share of half a turn; the rest of it follows later, by
/// [`PAGE_LAG`] of the length at its edge.
const PAGE: Ease = Ease {
    over: (0.0, 0.574),
    bend: [0.255, 0.0, 0.672, 1.0],
};
const PAGE_LAG: f64 = 0.199;
/// How far the page's edge droops at most, in degrees, and until when.
const PAGE_DROOP: f64 = 140.0;
const PAGE_DROOPS: f64 = 0.681;
/// How finely the page is cut across.
pub(super) const PAGE_STEPS: u32 = 48;

/// The angle the page has turned at the share `s` of its width from the hinge, in degrees.
fn page_angle(u: f64, s: f64) -> f64 {
    let late = u - PAGE_LAG * s;
    180.0 * PAGE.at(late) - PAGE_DROOP * s * libm::sin(PI * (late / PAGE_DROOPS).clamp(0.0, 1.0))
}

/// Where the page's points stand, by the grid's steps from the hinge.
pub(super) fn page_places(aspect: f64, u: f64) -> Vec<Point3> {
    let step = aspect / 2.0 / f64::from(PAGE_STEPS);
    let mut at = Point3::new(0.0, 0.0, 0.0);
    let mut places = vec![at];
    for i in 0..PAGE_STEPS {
        let s = (f64::from(i) + 0.5) / f64::from(PAGE_STEPS);
        let (sin, cos) = libm::sincos(page_angle(u, s).to_radians());
        at = Point3::new(at.x + step * cos, 0.0, at.z + step * sin);
        places.push(at);
    }
    places
}

/// `a` turned as a page over `b`: its right half hinged at the slide's middle, the left half of `b` on
/// its back.
pub(super) fn page(
    stage: &Stage,
    a: &[Item],
    b: &[Item],
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let places = page_places(stage.aspect(), u);
    let facets = stage.facets(&steps(PAGE_STEPS), &steps(2), |s, t| {
        let place = places[((s * f64::from(PAGE_STEPS)).round() as usize).min(places.len() - 1)];
        Spot {
            on: (0.5 + s / 2.0, t),
            at: Point3::new(place.x, t - 0.5, place.z),
        }
    });
    let r = stage.bounds;
    let middle = r.x + r.width / 2.0;
    let mut right = Group::new(b.to_vec());
    right.clip = Some(Clip {
        path: Path::rect(Rect::new(middle, r.y, r.width / 2.0, r.height))?,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    let mut out = vec![Item::Group(Group::new(a.to_vec())), Item::Group(right)];
    // The part nearer the hinge turns first and lies below what follows it.
    for run in facets.chunk_by(|p, q| p.front == q.front) {
        let front = run.first().is_some_and(|f| f.front);
        let cells = run
            .iter()
            .map(|f| {
                let mut cell = f.cell(light(LIGHT_EDGE_ON, f.lean.abs()));
                if !front {
                    cell.from = cell.from.map(|p| Point::new(2.0 * middle - p.x, p.y));
                }
                cell
            })
            .collect();
        let slide = if front { a } else { b };
        out.extend(stage.laid(unkeyed(Group::new(slide.to_vec())), cells)?);
    }
    Ok(out)
}
