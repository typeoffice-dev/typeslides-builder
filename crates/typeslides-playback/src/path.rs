//! Motion paths (`p:animMotion@path`): their steps flattened into points, and the point a
//! progress along the path reaches.

use typeslides_model::motion::{MotionPath, PathPoint, PathStep};

use crate::timeline::Pair;

/// How many straight pieces a cubic is cut into: a path PowerPoint draws spans the slide at
/// most, and 32 pieces keep a quarter circle within a thousandth of the slide of its curve.
const CUBIC_PIECES: usize = 32;

/// The points of `path`, curves flattened; `None` when it does not read.
pub(crate) fn motion_points(path: &str) -> Option<Vec<Pair>> {
    let pair = |p: PathPoint| Pair { x: p.x, y: p.y };
    let mut start = pair(PathPoint::default());
    let mut points = Vec::new();
    for step in MotionPath::parse(path).ok()?.steps {
        match step {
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
    }
    Some(points)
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
}
