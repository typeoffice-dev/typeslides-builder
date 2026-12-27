//! Motion paths (`p:animMotion@path`): their steps flattened into points, the point a progress
//! along the path reaches, and when the target reaches each point the path goes through.

use typeslides_model::motion::{MotionPath, PathPoint, PathStep};

use crate::time::unease;
use crate::timeline::Pair;

/// How many straight pieces a cubic is cut into: a path PowerPoint draws spans the slide at
/// most, and 32 pieces keep a quarter circle within a thousandth of the slide of its curve.
const CUBIC_PIECES: usize = 32;

/// The most points a path is followed through, two thousand curves: every position of its play goes
/// along all of them. The longest path of the decks measured has two.
const MAX_POINTS: usize = 1 << 16;

/// The points of `path`, curves flattened; `None` when it does not read, and for one of more than
/// [`MAX_POINTS`].
pub(crate) fn motion_points(path: &str) -> Option<Vec<Pair>> {
    flattened(&MotionPath::parse(path).ok()?).map(|(points, _)| points)
}

/// The points of `path`, curves flattened, and for each of its steps how many of them it and the
/// ones before it take; `None` for a path of more than [`MAX_POINTS`].
fn flattened(path: &MotionPath) -> Option<(Vec<Pair>, Vec<usize>)> {
    let pair = |p: PathPoint| Pair { x: p.x, y: p.y };
    let mut start = pair(PathPoint::default());
    let mut points = Vec::new();
    let mut taken = Vec::with_capacity(path.steps.len());
    for step in &path.steps {
        if points.len() > MAX_POINTS {
            return None;
        }
        match *step {
            PathStep::Start(p) => {
                start = pair(p);
                points.push(start);
            }
            PathStep::Line(p) => points.push(pair(p)),
            PathStep::Curve([c1, c2, end]) => {
                if points.is_empty() {
                    points.push(start);
                }
                let at = points.last().copied().unwrap_or(start);
                for i in 1..=CUBIC_PIECES {
                    let t = i as f64 / CUBIC_PIECES as f64;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    points.push(Pair {
                        x: a * at.x + b * c1.x + c * c2.x + d * end.x,
                        y: a * at.y + b * c1.y + c * c2.y + d * end.y,
                    });
                }
            }
            PathStep::Close => points.push(start),
        }
        taken.push(points.len());
    }
    (points.len() <= MAX_POINTS).then_some((points, taken))
}

/// The line `path` is drawn as: its points with its curves in straight pieces, in shares of the
/// slide's width and height.
#[must_use]
pub fn path_line(path: &MotionPath) -> Vec<PathPoint> {
    let point = |p: &Pair| PathPoint { x: p.x, y: p.y };
    let (points, _) = flattened(path).unwrap_or_default();
    points.iter().map(point).collect()
}

/// When the target reaches each point `path` goes through ([`MotionPath::points`]), as a share of a
/// pass that spends `accel` of itself speeding up and `decel` slowing down: the target goes by the
/// [`length`] of the path.
#[must_use]
pub fn path_moments(path: &MotionPath, (accel, decel): (f64, f64)) -> Vec<f64> {
    let Some((points, taken)) = flattened(path) else {
        return vec![0.0; path.reached_by().len()];
    };
    // How long the path is up to each of its flattened points.
    let mut long = 0.0;
    let mut lengths = Vec::with_capacity(points.len());
    for (i, p) in points.iter().enumerate() {
        if let Some(before) = i.checked_sub(1).map(|i| points[i]) {
            long += length(before, *p);
        }
        lengths.push(long);
    }
    let share = |step: usize| {
        let at = taken[step].checked_sub(1).and_then(|i| lengths.get(i));
        at.filter(|_| long > 0.0).map_or(0.0, |at| at / long)
    };
    let reached = path.reached_by().into_iter().map(share);
    reached
        .map(|share| match share {
            share if share <= 0.0 => 0.0,
            share if share >= 1.0 => 1.0,
            share => unease(share, accel, decel),
        })
        .collect()
}

/// How long the stretch from `a` to `b` counts: by the path's own numbers, as if the slide were as
/// wide as high (PowerPoint 16.114, `testing/powerpoint-probes/time-dials`).
fn length(a: Pair, b: Pair) -> f64 {
    libm::hypot(b.x - a.x, b.y - a.y)
}

/// The point `progress` (at most 1) of the way along `points` by [`length`]. Below 0, where a play is
/// taken back before its start, the path's first stretch goes on straight.
pub(crate) fn along(points: &[Pair], progress: f64) -> Pair {
    let Some(&first) = points.first() else {
        return Pair { x: 0.0, y: 0.0 };
    };
    let total: f64 = points.windows(2).map(|w| length(w[0], w[1])).sum();
    if total <= 0.0 {
        return first;
    }
    let mut left = progress.min(1.0) * total;
    for w in points.windows(2) {
        let len = length(w[0], w[1]);
        if left <= len && len > 0.0 {
            let t = left / len;
            return Pair {
                x: w[0].x + (w[1].x - w[0].x) * t,
                y: w[0].y + (w[1].y - w[0].y) * t,
            };
        }
        left -= len;
    }
    *points.last().unwrap_or(&first)
}

/// How the point moves where it comes to the end of `points`: along its last stretch, by the whole
/// length of the path, in the path's units ([`along`]).
pub(crate) fn leaving(points: &[Pair]) -> Pair {
    let total: f64 = points.windows(2).map(|w| length(w[0], w[1])).sum();
    let last = points.windows(2).rev().find(|w| length(w[0], w[1]) > 0.0);
    last.map_or(Pair { x: 0.0, y: 0.0 }, |w| {
        let by = total / length(w[0], w[1]);
        Pair {
            x: (w[1].x - w[0].x) * by,
            y: (w[1].y - w[0].y) * by,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_and_is_followed_by_length() {
        let points = motion_points("M 0 0 L 0.25 0 E").expect("reads");
        assert_eq!(points.len(), 2);
        let half = along(&points, 0.5);
        assert!((half.x - 0.125).abs() < 1e-12 && half.y == 0.0);
    }

    #[test]
    fn relative_commands_curves_and_closes_read() {
        let points = motion_points("m 0 0 l 0.1 0 l 0 0.1 z").expect("reads");
        assert_eq!(points.last(), points.first());
        let curve = motion_points("M 0 0 C 0 0.1 0.1 0.1 0.1 0 E").expect("reads");
        assert_eq!(curve.len(), CUBIC_PIECES + 1);
        assert!((curve[CUBIC_PIECES].x - 0.1).abs() < 1e-12);
        assert!(motion_points("M 0 L 1 1").is_none());
        assert!(motion_points("Q 0 0").is_none());
    }

    #[test]
    fn a_path_of_more_points_than_a_play_follows_does_not_read() {
        let curves = |count: usize| format!("M 0 0 {}", "C 0 1 1 1 1 0 ".repeat(count));
        let most = (MAX_POINTS - 1) / CUBIC_PIECES;
        let points = motion_points(&curves(most)).expect("reads");
        assert_eq!(points.len(), most * CUBIC_PIECES + 1);
        assert!(motion_points(&curves(most + 1)).is_none());
    }

    #[test]
    fn a_width_of_the_slide_counts_as_long_as_a_height() {
        // The square of PowerPoint 16.114's movie, on a slide of 16 by 9, turned down after 0.45 of
        // the 0.53 of its way, and came down at the speed of the whole way.
        let points = motion_points("M 0 0 L 0.45 0 L 0.45 0.08 E").expect("reads");
        let at = along(&points, 0.45 / 0.53);
        assert!((at.x - 0.45).abs() < 1e-12 && at.y.abs() < 1e-12);
        let on = leaving(&points);
        assert!(on.x.abs() < 1e-12 && (on.y - 0.53).abs() < 1e-12);
    }

    #[test]
    fn a_play_taken_back_before_its_start_goes_on_straight() {
        let points = motion_points("M 0 0 L 0.5 0 L 0.5 0.5").expect("reads");
        let at = along(&points, -0.25);
        assert!((at.x + 0.25).abs() < 1e-12 && at.y.abs() < 1e-12);
    }

    #[test]
    fn a_point_is_reached_by_the_length_of_the_path_and_the_speed_of_the_pass() {
        // Three quarters of the way by the path's own numbers, on a slide of any shape.
        let path = MotionPath::parse("M 0 0 L 0.6 0 L 0.6 0.2 E").expect("reads");
        let even = path_moments(&path, (0.0, 0.0));
        assert!((even[1] - 0.75).abs() < 1e-12, "{even:?}");
        assert_eq!((even[0], even[2]), (0.0, 1.0));
        let slowed = path_moments(&path, (0.0, 1.0));
        assert!(slowed[1] < 0.75 && slowed[2] == 1.0, "{slowed:?}");
        // The play stands on the point at that moment.
        let points = motion_points("M 0 0 L 0.6 0 L 0.6 0.2 E").expect("reads");
        let at = along(&points, even[1]);
        assert!((at.x - 0.6).abs() < 1e-12 && at.y.abs() < 1e-12);
        assert_eq!(path_line(&path).len(), points.len());
    }
}
