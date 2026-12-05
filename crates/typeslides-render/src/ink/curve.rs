//! The curve a stroke with `fitToCurve` is drawn along.
//!
//! PowerPoint 16.114 (`docs/design/viewer.md` 「잉크 기능과 PowerPoint 왕복」, measured on
//! `testing/powerpoint-probes/ink-brushes`, `fit` and `fit2`) replaces the polyline through a stroke's samples by a chain of cubic Bezier segments fitted
//! to them, and draws that chain:
//!
//! 1. The samples are taken to device pixels and cut to whole numbers, consecutive repeats
//!    dropped; `u` is the chord length along them.
//! 2. **Corners.** A point is a corner where the turn `1 - cos(angle)` between the points a
//!    window's chord distance behind and ahead of it exceeds 0.8; the window is
//!    `0.75 L² / (E n)` (at least 1) for the stroke's length `L`, the L1 size of its box `E` and
//!    its `n` points. Turns under 0.035 let the scan jump a window ahead.
//! 3. **Segments.** From a corner a segment grows one point at a time while the fourth divided
//!    difference of five of its points (the first, the last, the middle and the points a
//!    quarter in from each end) over the chord length, scaled by the fourth power of the span,
//!    stays under `0.03 E`; it ends at the first point that fails, at the next corner, or at
//!    the last point. Each segment is the cubic that least squares puts through its points on
//!    chord-length parameters, with unit tangents estimated from neighbours half of `0.03 E`
//!    away, and falls back to a third of the span for both handles when the system is
//!    degenerate. A run of three points is a cubic built from the middle point alone.
//!
//! The fit is a function of the device scale: whole-number truncation and the two minimum
//! windows are in pixels. It runs here at [`FIT_DENSITY`] device pixels to the frame's pixel,
//! the density the measurements against PowerPoint were taken at (pictures at about 330 dpi,
//! and the fit changes little from 200 dpi up).

use std::cell::Cell;
use std::cmp::{max, min};

use typecore_units::float::det_powi;

/// Device pixels to a frame pixel (96 dpi) the fit is computed at: 384 dpi.
pub(crate) const FIT_DENSITY: f64 = 4.0;

/// One sample of a fitted stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sample {
    pub x: f64,
    pub y: f64,
    /// The pressure fraction along the stroke, where the points carry one.
    pub pressure: Option<f64>,
}

/// The most pieces a Bezier segment is drawn in.
const MAX_PIECES: usize = 128;

/// The farthest apart two samples of a drawn segment are, in the frame's pixels.
const PIECE_PX: f64 = 2.0;

/// The most points a corner scan looks across on either side of a point; a window past it is cut
/// there. Windows of handwriting are a few points.
const MAX_WINDOW_POINTS: usize = 1024;

/// The most points a stroke is fitted from (after the part's thinning); a longer stroke is drawn
/// from its points as they are.
pub(crate) const MAX_FIT_POINTS: usize = 4096;

/// The steps a fit may take for each point of the stroke (a step is one window looked up, one
/// point grown into a segment or one point of a least-squares sum; a fit takes about six a
/// point). A fit that would take more is given up.
const STEPS_PER_POINT: u64 = 32;

/// A stroke fitted: the curve's samples, and the steps the fit took.
#[derive(Debug)]
pub(crate) struct Fit {
    pub samples: Vec<Sample>,
    /// What the tests count the work by.
    #[cfg_attr(not(test), allow(dead_code))]
    pub steps: u64,
}

/// `points` (x, y, pressure) in frame pixels, drawn along their fitted curve: the curve sampled
/// at most [`PIECE_PX`] apart, each sample with the pressure the stroke has at its place, and
/// at most `max_samples` samples, but never fewer than one a segment of the chain (a segment is
/// at least four points of the stroke, bar corners). `None` when the points leave fewer than
/// two distinct device pixels, when there are more than [`MAX_FIT_POINTS`] of them, or when the
/// fit takes more than [`STEPS_PER_POINT`] steps a point (the stroke is drawn as it is).
pub(crate) fn fit(
    points: &[(f64, f64, Option<f64>)],
    density: f64,
    max_samples: usize,
) -> Option<Fit> {
    if !(2..=MAX_FIT_POINTS).contains(&points.len()) || !(density.is_finite() && density > 0.0) {
        return None;
    }
    let stroke = Stroke::new(points, density)?;
    let corners = stroke.corners()?;
    let chain = stroke.chain(&corners)?;
    let samples = chain.samples(&stroke, density, max_samples);
    Some(Fit {
        samples,
        steps: stroke.steps.get(),
    })
}

/// A point of the stroke in device pixels.
#[derive(Clone, Copy, Debug)]
struct Pt {
    x: f64,
    y: f64,
}

impl Pt {
    fn sub(self, o: Pt) -> Pt {
        Pt {
            x: self.x - o.x,
            y: self.y - o.y,
        }
    }

    fn add(self, o: Pt) -> Pt {
        Pt {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }

    fn mul(self, s: f64) -> Pt {
        Pt {
            x: self.x * s,
            y: self.y * s,
        }
    }

    fn dot(self, o: Pt) -> f64 {
        self.x * o.x + self.y * o.y
    }

    fn len(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    fn unit(self) -> Pt {
        let len = self.len();
        if len < 1.192_092_9e-6 {
            self
        } else {
            self.mul(1.0 / len)
        }
    }
}

/// The stroke after the device truncation: its distinct points, the chord length to each, and
/// the pressure each carries (the greatest of the repeats it stands for).
struct Stroke {
    pts: Vec<Pt>,
    u: Vec<f64>,
    pressure: Vec<Option<f64>>,
    /// The steps the fit has taken, and the most it may take.
    steps: Cell<u64>,
    limit: u64,
}

/// Largest coordinate in device pixels the fit works with; beyond it a point is clamped.
const MAX_DEVICE: f64 = 1.0e9;

impl Stroke {
    fn new(points: &[(f64, f64, Option<f64>)], density: f64) -> Option<Self> {
        let mut pts: Vec<Pt> = Vec::new();
        let mut pressure: Vec<Option<f64>> = Vec::new();
        for &(x, y, p) in points {
            if !(x.is_finite() && y.is_finite()) {
                continue;
            }
            let at = Pt {
                x: (x * density).clamp(-MAX_DEVICE, MAX_DEVICE).trunc(),
                y: (y * density).clamp(-MAX_DEVICE, MAX_DEVICE).trunc(),
            };
            match pts.last() {
                Some(last) if last.x == at.x && last.y == at.y => {
                    if let Some(slot) = pressure.last_mut() {
                        *slot = match (*slot, p) {
                            (Some(a), Some(b)) => Some(a.max(b)),
                            (a, b) => a.or(b),
                        };
                    }
                }
                _ => {
                    pts.push(at);
                    pressure.push(p);
                }
            }
        }
        if pts.len() < 2 {
            return None;
        }
        let mut u = Vec::with_capacity(pts.len());
        u.push(0.0);
        for i in 1..pts.len() {
            u.push(u[i - 1] + pts[i].sub(pts[i - 1]).len());
        }
        let limit = STEPS_PER_POINT * pts.len() as u64 + 4096;
        Some(Self {
            pts,
            u,
            pressure,
            steps: Cell::new(0),
            limit,
        })
    }

    fn n(&self) -> usize {
        self.pts.len()
    }

    /// Takes `k` steps; whether the fit is still within its steps.
    fn spend(&self, k: u64) -> bool {
        let steps = self.steps.get() + k;
        self.steps.set(steps);
        steps <= self.limit
    }

    /// The L1 size of the box around the points.
    fn extent(&self) -> f64 {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in &self.pts {
            x0 = x0.min(p.x);
            x1 = x1.max(p.x);
            y0 = y0.min(p.y);
            y1 = y1.max(p.y);
        }
        (y1 - y0).abs() + (x1 - x0).abs()
    }

    /// `1 - cos` of the turn at `i` between the chords from `lo` and to `hi`; 0 for a chord
    /// of no length.
    fn turn(&self, lo: usize, i: usize, hi: usize) -> f64 {
        let a = self.pts[i].sub(self.pts[lo]);
        let b = self.pts[hi].sub(self.pts[i]);
        let d = a.len() * b.len();
        if d < 1.0e-9 { 0.0 } else { 1.0 - a.dot(b) / d }
    }

    /// The window around `i` of chord length `tol`: whether `i` has a point that far ahead, the
    /// first point that far behind it (not before `prev`), and the first ahead. Both ends are
    /// found by binary search on the chord lengths, which only grow, and cut at
    /// [`MAX_WINDOW_POINTS`] from `i`.
    fn window(&self, i: i64, prev: i64, tol: f64) -> (bool, usize, usize) {
        let n = self.n();
        let ok = (0..n as i64).contains(&i);
        let at = if ok { i as usize } else { n - 1 };
        // The first point ahead at chord distance `tol`: the points before it are nearer.
        let ahead = at + 1 + self.u[(at + 1).min(n)..].partition_point(|&u| u - self.u[at] < tol);
        let ahead = min(ahead, at + MAX_WINDOW_POINTS);
        let (hi, reaches) = if ahead >= n {
            (n - 1, false)
        } else {
            (ahead, ok)
        };
        // The nearest point behind at chord distance `tol`, or the one before `prev`, or the cut.
        let far = self.u[..at].partition_point(|&u| self.u[at] - u >= tol);
        let by_chord = far as i64 - 1;
        let k = min(
            at as i64 - 1,
            max(
                max(prev - 1, by_chord),
                at as i64 - MAX_WINDOW_POINTS as i64,
            ),
        );
        (reaches, max(k, 0) as usize, hi)
    }

    /// The indices the stroke is cut at, first and last point among them.
    fn corners(&self) -> Option<Vec<usize>> {
        let n = self.n();
        let extent = self.extent();
        let length = self.u[n - 1];
        let tol = if extent > 0.0 {
            (0.75 * length * length / (extent * n as f64)).max(1.0)
        } else {
            1.0
        };
        let mut corners = vec![0];
        let (ok, _, hi) = self.window(0, 0, tol);
        if !ok {
            corners.push(hi);
        }
        let mut i = hi as i64;
        let mut prev = 0_i64;
        let (mut ok, mut lo, mut hi) = self.window(i, prev, tol);
        while ok {
            if !self.spend(1) {
                return None;
            }
            let turn = self.turn(lo, i as usize, hi);
            let next;
            if turn <= 0.8 {
                next = if turn >= 0.035 { i + 1 } else { hi as i64 };
            } else {
                let mut best = i;
                let mut sharpest = turn;
                let (reaches, _, hi2) = self.window(hi as i64, prev, tol);
                if !reaches {
                    break;
                }
                let mut k = lo as i64 + 1;
                while k <= hi2 as i64 {
                    if !self.spend(1) {
                        return None;
                    }
                    let (found, lo3, hi3) = self.window(k, prev, tol);
                    if !found {
                        break;
                    }
                    let candidate = self.turn(lo3, k as usize, hi3);
                    if sharpest < candidate {
                        sharpest = candidate;
                        best = k;
                    }
                    k += 1;
                }
                corners.push(best as usize);
                prev = best;
                next = hi2 as i64 + 1;
            }
            i = next;
            (ok, lo, hi) = self.window(i, prev, tol);
        }
        corners.push(n - 1);
        Some(corners)
    }

    /// The neighbours of every point, a chord distance `w` away: the first point ahead (the last
    /// point where none is) and the last point behind (the first where none is).
    fn neighbours(&self, w: f64) -> (Vec<usize>, Vec<usize>) {
        let n = self.n();
        let mut lo = vec![0; n];
        let mut hi = vec![n - 1; n];
        let mut ahead = 0;
        let mut behind = 0;
        for k in 0..n {
            ahead = max(ahead, k + 1);
            while ahead < n && self.u[ahead] - self.u[k] < w {
                ahead += 1;
            }
            hi[k] = min(ahead, n - 1);
            while behind + 1 < k + 1 && self.u[k] - self.u[behind + 1] >= w {
                behind += 1;
            }
            lo[k] = if k > 0 && self.u[k] - self.u[behind] >= w {
                behind
            } else {
                0
            };
        }
        (lo, hi)
    }

    /// The chain of Bezier segments through the stroke.
    fn chain(&self, corners: &[usize]) -> Option<Chain> {
        let n = self.n();
        let mut chain = Chain {
            ctrl: vec![self.pts[0]],
            knots: vec![self.u[0]],
        };
        match n {
            2 => {
                let [c1, c2] = line_handles(self.pts[0], self.pts[1]);
                chain.push(c1, c2, self.pts[1], self.u[1]);
                return Some(chain);
            }
            3 => {
                let [c1, c2] = self.three(0);
                chain.push(c1, c2, self.pts[2], self.u[2]);
                return Some(chain);
            }
            _ => {}
        }
        let tol = 0.03 * self.extent();
        if !self.spend(n as u64) {
            return None;
        }
        let (lo, hi) = self.neighbours(f64::max(1.0, tol * 0.5));
        let next_corner = |i: usize| {
            let at = corners.partition_point(|&c| c <= i);
            corners.get(at).copied().unwrap_or(n - 1)
        };
        let last = n - 1;
        let (mut start, mut limit, mut prev_limit) = (0, 0, 0);
        let mut at_corner = true;
        let mut tangent_right = Pt { x: 0.0, y: 0.0 };
        loop {
            let tangent_left = if at_corner {
                let upper = next_corner(start);
                let t = self.tangent(&lo, &hi, start, limit, upper, false, true);
                prev_limit = limit;
                limit = upper;
                t
            } else {
                tangent_right.mul(-1.0)
            };
            let mut end = start + 3;
            let mut done;
            loop {
                if !self.spend(1) {
                    return None;
                }
                end += 1;
                done = last <= end;
                if end < last {
                    at_corner = end >= limit;
                    if end < limit {
                        let d = (end - start) >> 2;
                        let idx = [start, start + d, (start + end) >> 1, end - d, end];
                        if self.fits(&idx, tol * tol) {
                            continue;
                        }
                    } else {
                        end = limit;
                    }
                } else {
                    end = last;
                    at_corner = true;
                }
                break;
            }
            tangent_right = self.tangent(&lo, &hi, end, prev_limit, limit, true, at_corner);
            if !self.spend((end - start) as u64) {
                return None;
            }
            let [c1, c2] = self.segment(start, end, tangent_left, tangent_right);
            chain.push(c1, c2, self.pts[end], self.u[end]);
            start = end;
            if done {
                break;
            }
        }
        Some(chain)
    }

    /// Whether the five points `idx` lie on one cubic of the chord length within `tol2`
    /// (squared): the 4th divided difference, scaled by the span to the 4th.
    fn fits(&self, idx: &[usize; 5], tol2: f64) -> bool {
        let us = idx.map(|k| self.u[k]);
        let span = us[4] - us[0];
        let (mut rx, mut ry) = (0.0, 0.0);
        for a in 0..5 {
            let mut den = 1.0;
            for (b, ub) in us.iter().enumerate() {
                if a != b {
                    den *= us[a] - ub;
                }
            }
            let w = det_powi(span, 4) / den;
            rx += w * self.pts[idx[a]].x;
            ry += w * self.pts[idx[a]].y;
        }
        rx * rx + ry * ry < tol2
    }

    /// The unit tangent at `i` for a segment between corners `a` and `b`: at a corner, a
    /// one-sided estimate forward (`end` false) or backward; inside a run, one that leans on
    /// both sides and points backward.
    #[allow(clippy::too_many_arguments)]
    fn tangent(
        &self,
        lo: &[usize],
        hi: &[usize],
        i: usize,
        a: usize,
        b: usize,
        end: bool,
        at_corner: bool,
    ) -> Pt {
        let p = &self.pts;
        let v = if at_corner && !end {
            let (h1, h2) = if hi[i] <= b {
                (hi[i], min(b, hi[hi[i]]))
            } else {
                ((b + i) / 2, b)
            };
            p[h2].mul(0.5).add(p[h1]).sub(p[i].mul(1.5))
        } else if at_corner {
            let (l1, l2) = if a <= lo[i] {
                (lo[i], max(a, lo[lo[i]]))
            } else {
                ((a + i) / 2, a)
            };
            p[l2].mul(0.5).add(p[l1]).sub(p[i].mul(1.5))
        } else {
            let (l1, l2) = if lo[i] < a {
                ((a + i) / 2, a)
            } else {
                (lo[i], max(a, lo[lo[i]]))
            };
            let h1 = min(b, hi[i]);
            p[l2].mul(0.5).add(p[i]).add(p[l1]).sub(p[h1].mul(2.5))
        };
        v.unit()
    }

    /// The two inner control points of the segment from point `s` to point `e`.
    fn segment(&self, s: usize, e: usize, left: Pt, right: Pt) -> [Pt; 2] {
        let (p0, p3) = (self.pts[s], self.pts[e]);
        match e - s {
            1 => return line_handles(p0, p3),
            2 => return self.three(s),
            _ => {}
        }
        let span = self.u[e] - self.u[s];
        let (mut c00, mut c01, mut c11) = (0.0, 0.0, 0.0);
        let (mut x0, mut x1) = (0.0, 0.0);
        for i in s + 1..e {
            let t = (self.u[i] - self.u[s]) / span;
            let m = 1.0 - t;
            let (b0, b1, b2, b3) = (m * m * m, 3.0 * t * m * m, 3.0 * t * t * m, t * t * t);
            let (a1, a2) = (left.mul(b1), right.mul(b2));
            c00 += a1.dot(a1);
            c01 += a1.dot(a2);
            c11 += a2.dot(a2);
            let tmp = self.pts[i].sub(p0.mul(b0 + b1).add(p3.mul(b2 + b3)));
            x0 += a1.dot(tmp);
            x1 += a2.dot(tmp);
        }
        let det = c00 * c11 - c01 * c01;
        let num_left = x0 * c11 - x1 * c01;
        let num_right = c00 * x1 - c01 * x0;
        let third = span / 3.0;
        let (alpha_left, alpha_right) =
            if det.abs() <= num_left.abs() * 1e-9 || det.abs() <= num_right.abs() * 1e-9 {
                (third, third)
            } else {
                let (l, r) = (num_left / det, num_right / det);
                if l > 1e-6 && r > 1e-6 {
                    (l, r)
                } else {
                    (third, third)
                }
            };
        [p0.add(left.mul(alpha_left)), p3.add(right.mul(alpha_right))]
    }

    /// The handles of the segment over the three points from `s`: PowerPoint builds them from the
    /// middle point and the parameter it sits at, the first handle from the middle point twice.
    fn three(&self, s: usize) -> [Pt; 2] {
        let (p0, m, p3) = (self.pts[s], self.pts[s + 1], self.pts[s + 2]);
        let t = (self.u[s + 1] - self.u[s]) / (self.u[s + 2] - self.u[s]);
        if t < 0.001 || 1.0 - t < 0.001 {
            return line_handles(p0, p3);
        }
        let k = 1.0 / (t * (1.0 - t));
        let first = p0
            .mul(1.0 - (1.0 - t) / t)
            .add(m.mul(k))
            .sub(m.mul(t / (1.0 - t)))
            .mul(1.0 / 3.0);
        let second = p3
            .mul(1.0 - t / (1.0 - t))
            .add(m.mul(k).sub(p0.mul((1.0 - t) / t)))
            .mul(1.0 / 3.0);
        [first, second]
    }
}

/// The handles of a Bezier segment that is a straight line, at its thirds.
fn line_handles(p0: Pt, p3: Pt) -> [Pt; 2] {
    [
        p3.add(p0.mul(2.0)).mul(1.0 / 3.0),
        p0.add(p3.mul(2.0)).mul(1.0 / 3.0),
    ]
}

/// The chain of cubic segments: control points `p0 c1 c2 p3 c1 c2 p3 ...` and the chord length
/// at each segment's ends.
struct Chain {
    ctrl: Vec<Pt>,
    knots: Vec<f64>,
}

impl Chain {
    fn push(&mut self, c1: Pt, c2: Pt, end: Pt, knot: f64) {
        self.ctrl.extend([c1, c2, end]);
        self.knots.push(knot);
    }

    /// The chain sampled, in the frame's pixels (`density` device pixels to one), with the
    /// pressure the stroke has at each chord length.
    fn samples(&self, stroke: &Stroke, density: f64, max_samples: usize) -> Vec<Sample> {
        let segments = self.knots.len() - 1;
        let ideal: Vec<usize> = (0..segments)
            .map(|s| {
                let p = &self.ctrl[3 * s..3 * s + 4];
                let polygon = p[1].sub(p[0]).len() + p[2].sub(p[1]).len() + p[3].sub(p[2]).len();
                ((polygon / density / PIECE_PX).ceil() as usize).clamp(1, MAX_PIECES)
            })
            .collect();
        // Pieces are shared out in proportion to what each segment would take when they
        // would not fit; each keeps one, so the samples stay within the budget and the segments.
        let want: usize = ideal.iter().sum();
        let budget = max(max_samples.saturating_sub(1), segments);
        let mut out = Vec::with_capacity(min(want, budget) + segments + 1);
        let mut cursor = 0;
        for (s, &wanted) in ideal.iter().enumerate() {
            let p = &self.ctrl[3 * s..3 * s + 4];
            let pieces = if want > budget {
                max(1, wanted * budget / want)
            } else {
                wanted
            };
            let last = s + 1 == segments;
            let count = if last { pieces + 1 } else { pieces };
            for j in 0..count {
                let t = j as f64 / pieces as f64;
                let m = 1.0 - t;
                let (b0, b1, b2, b3) = (m * m * m, 3.0 * m * m * t, 3.0 * m * t * t, t * t * t);
                let at = p[0]
                    .mul(b0)
                    .add(p[1].mul(b1))
                    .add(p[2].mul(b2))
                    .add(p[3].mul(b3));
                let u = self.knots[s] + t * (self.knots[s + 1] - self.knots[s]);
                out.push(Sample {
                    x: at.x / density,
                    y: at.y / density,
                    pressure: stroke.pressure_at(u, &mut cursor),
                });
            }
        }
        out
    }
}

impl Stroke {
    /// The pressure at chord length `u`: between the two points around it. `cursor` is the
    /// point the last call stopped at; `u` only grows between calls.
    fn pressure_at(&self, u: f64, cursor: &mut usize) -> Option<f64> {
        while *cursor + 2 < self.n() && self.u[*cursor + 1] <= u {
            *cursor += 1;
        }
        let i = *cursor;
        let (a, b) = (self.pressure[i]?, self.pressure[i + 1]?);
        let span = self.u[i + 1] - self.u[i];
        let t = if span > 0.0 {
            ((u - self.u[i]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some(a + (b - a) * t)
    }
}

#[cfg(test)]
mod tests;
