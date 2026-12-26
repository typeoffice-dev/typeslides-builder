//! Curves stated by a few numbers, for the courses PowerPoint 16.114's movies show that no plainer
//! formula gives (`docs/design/playback.md`, 「덮기, 당기기와 빗의 진행」, 「카드의 진행」). Each is fitted
//! once, by least squares, to the places read from the movies' frames
//! (`testing/powerpoint-probes/transition-geometry`).

use std::f64::consts::PI;

/// The CSS timing curve through `(x1, y1)` and `(x2, y2)` at `x`: its parameter found by
/// bisection, which gives the same value on every target.
fn cubic_bezier([x1, y1, x2, y2]: [f64; 4], x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let at = |p1: f64, p2: f64, s: f64| {
        let r = 1.0 - s;
        3.0 * r * r * s * p1 + 3.0 * r * s * s * p2 + s * s * s
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// A way from 0 to 1 along the CSS timing curve `bend` over the part `over` of the length, at rest
/// before and after it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ease {
    pub over: (f64, f64),
    pub bend: [f64; 4],
}

impl Ease {
    /// The share of the way done at `u` of the length.
    pub(crate) fn at(&self, u: f64) -> f64 {
        let (from, to) = self.over;
        cubic_bezier(self.bend, (u - from) / (to - from))
    }
}

/// A way out to `most` and back over the whole length: half a wave of the sine along the CSS timing
/// curve `bend`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Swing {
    pub most: f64,
    pub bend: [f64; 4],
}

impl Swing {
    pub(crate) fn at(&self, u: f64) -> f64 {
        self.most * libm::sin(PI * cubic_bezier(self.bend, u))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ease_rests_outside_its_part_and_a_straight_one_keeps_its_speed() {
        let straight = Ease {
            over: (0.2, 0.7),
            bend: [0.0, 0.0, 1.0, 1.0],
        };
        for (u, expected) in [(0.1, 0.0), (0.2, 0.0), (0.35, 0.3), (0.7, 1.0), (1.0, 1.0)] {
            assert!((straight.at(u) - expected).abs() < 1e-9, "at {u}");
        }
        let slow = Ease {
            over: (0.0, 1.0),
            bend: [0.42, 0.0, 0.58, 1.0],
        };
        assert!((slow.at(0.5) - 0.5).abs() < 1e-9 && slow.at(0.1) < 0.02);
    }

    #[test]
    fn a_swing_goes_out_and_comes_back() {
        let swing = Swing {
            most: 0.8,
            bend: [0.0, 0.0, 1.0, 1.0],
        };
        for (u, expected) in [(0.0, 0.0), (1.0 / 6.0, 0.4), (0.5, 0.8), (1.0, 0.0)] {
            assert!((swing.at(u) - expected).abs() < 1e-9, "at {u}");
        }
    }
}
