//! The outline between two outlines (`docs/design/playback.md`, 「모핑」): two paths of the same
//! elements move point for point; two of different elements are each walked into the same
//! number of points along their length, and the points move from one to the other.

use typecore_draw::{Path, PathBuilder, PathEl, Point};

/// The points each closed or open figure is walked into when two outlines differ.
pub(crate) const POINTS: usize = 128;

/// The most elements an outline may have for a morph to walk it: past this the two outlines
/// are faded into each other instead, so one frame's work stays bounded.
pub(crate) const MOST_ELEMENTS: usize = 4096;

/// The most points a frame's walked outlines hold together, across every pair of the morph:
/// past it the further pairs of different outlines cross over instead.
pub(crate) const MOST_POINTS: usize = 64 * POINTS;

/// `from` and `into` at `q`: point for point when their elements match, else walked, each
/// walked figure taking [`POINTS`] of `budget`. `None` when either is past [`MOST_ELEMENTS`],
/// the figures do not pair or the walk would take more than is left of `budget`.
pub(crate) fn between(
    from: &Path,
    into: &Path,
    q: f64,
    budget: &mut usize,
) -> Option<(Path, bool)> {
    let (a, b) = (from.elements(), into.elements());
    if a.len() > MOST_ELEMENTS || b.len() > MOST_ELEMENTS {
        return None;
    }
    if same_elements(a, b) {
        let els = a.iter().zip(b).map(|(x, y)| lerp_el(*x, *y, q)).collect();
        return Path::new(els).ok().map(|p| (p, false));
    }
    let fa = figures(a);
    let fb = figures(b);
    if fa.is_empty() || fa.len() != fb.len() {
        return None;
    }
    let points = fa.len().checked_mul(POINTS)?;
    if points > *budget {
        return None;
    }
    *budget -= points;
    let mut out = PathBuilder::new();
    for ((pa, closed_a), (pb, closed_b)) in fa.iter().zip(&fb) {
        let wa = walk(pa, *closed_a);
        // Each walk starts at its figure's first point: PowerPoint 16.114 pairs the two
        // outlines start to start, without turning one to the other
        // (`testing/vrt/cases/playback-morph`, slide 4: a rectangle's top left corner moves to
        // the ellipse's left end, and the shape twists between).
        let wb = walk(pb, *closed_b);
        for (k, (x, y)) in wa.iter().zip(&wb).enumerate() {
            let p = lerp(*x, *y, q);
            if k == 0 {
                out.move_to(p.x, p.y);
            } else {
                out.line_to(p.x, p.y);
            }
        }
        if *closed_a || *closed_b {
            out.close();
        }
    }
    out.finish().ok().map(|p| (p, true))
}

fn lerp(a: Point, b: Point, q: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * q, a.y + (b.y - a.y) * q)
}

fn same_elements(a: &[PathEl], b: &[PathEl]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            matches!(
                (x, y),
                (PathEl::MoveTo(_), PathEl::MoveTo(_))
                    | (PathEl::LineTo(_), PathEl::LineTo(_))
                    | (PathEl::QuadTo(..), PathEl::QuadTo(..))
                    | (PathEl::CubicTo(..), PathEl::CubicTo(..))
                    | (PathEl::Close, PathEl::Close)
            )
        })
}

fn lerp_el(a: PathEl, b: PathEl, q: f64) -> PathEl {
    match (a, b) {
        (PathEl::MoveTo(x), PathEl::MoveTo(y)) => PathEl::MoveTo(lerp(x, y, q)),
        (PathEl::LineTo(x), PathEl::LineTo(y)) => PathEl::LineTo(lerp(x, y, q)),
        (PathEl::QuadTo(c, x), PathEl::QuadTo(d, y)) => {
            PathEl::QuadTo(lerp(c, d, q), lerp(x, y, q))
        }
        (PathEl::CubicTo(c1, c2, x), PathEl::CubicTo(d1, d2, y)) => {
            PathEl::CubicTo(lerp(c1, d1, q), lerp(c2, d2, q), lerp(x, y, q))
        }
        (other, _) => other,
    }
}

/// The steps a curve is flattened into before an outline is walked.
const CURVE_STEPS: usize = 16;

/// Each figure of `els` flattened to its points, and whether it is closed.
fn figures(els: &[PathEl]) -> Vec<(Vec<Point>, bool)> {
    let mut out: Vec<(Vec<Point>, bool)> = Vec::new();
    let mut pen = Point::new(0.0, 0.0);
    for el in els {
        match *el {
            PathEl::MoveTo(p) => {
                out.push((vec![p], false));
                pen = p;
            }
            PathEl::LineTo(p) => {
                push(&mut out, pen, p);
                pen = p;
            }
            PathEl::QuadTo(c, p) => {
                for k in 1..=CURVE_STEPS {
                    let s = k as f64 / CURVE_STEPS as f64;
                    let r = 1.0 - s;
                    let q = Point::new(
                        r * r * pen.x + 2.0 * r * s * c.x + s * s * p.x,
                        r * r * pen.y + 2.0 * r * s * c.y + s * s * p.y,
                    );
                    push(&mut out, pen, q);
                }
                pen = p;
            }
            PathEl::CubicTo(c1, c2, p) => {
                let start = pen;
                for k in 1..=CURVE_STEPS {
                    let s = k as f64 / CURVE_STEPS as f64;
                    let r = 1.0 - s;
                    let q = Point::new(
                        r * r * r * start.x
                            + 3.0 * r * r * s * c1.x
                            + 3.0 * r * s * s * c2.x
                            + s * s * s * p.x,
                        r * r * r * start.y
                            + 3.0 * r * r * s * c1.y
                            + 3.0 * r * s * s * c2.y
                            + s * s * s * p.y,
                    );
                    push(&mut out, start, q);
                }
                pen = p;
            }
            PathEl::Close => {
                if let Some(last) = out.last_mut() {
                    last.1 = true;
                    if let Some(first) = last.0.first() {
                        pen = *first;
                    }
                }
            }
        }
    }
    out.retain(|(pts, _)| pts.len() > 1);
    out
}

fn push(out: &mut Vec<(Vec<Point>, bool)>, pen: Point, p: Point) {
    match out.last_mut() {
        Some(last) => last.0.push(p),
        None => out.push((vec![pen, p], false)),
    }
}

/// `pts` walked into [`POINTS`] points evenly spaced along its length, from its first point.
fn walk(pts: &[Point], closed: bool) -> Vec<Point> {
    let mut ring: Vec<Point> = pts.to_vec();
    if closed && let Some(first) = pts.first() {
        ring.push(*first);
    }
    let lengths: Vec<f64> = ring
        .windows(2)
        .map(|w| libm::hypot(w[1].x - w[0].x, w[1].y - w[0].y))
        .collect();
    let total: f64 = lengths.iter().sum();
    let count = if closed { POINTS } else { POINTS + 1 };
    if total <= 0.0 {
        return vec![ring[0]; count];
    }
    let mut out = Vec::with_capacity(count);
    let mut seg = 0;
    let mut before = 0.0;
    for k in 0..count {
        let at = total * k as f64 / POINTS as f64;
        while seg + 1 < lengths.len() && before + lengths[seg] < at {
            before += lengths[seg];
            seg += 1;
        }
        let len = lengths[seg];
        let s = if len > 0.0 {
            ((at - before) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push(lerp(ring[seg], ring[seg + 1], s));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(start: usize) -> Path {
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let mut b = PathBuilder::new();
        for k in 0..4 {
            let (x, y) = corners[(start + k) % 4];
            if k == 0 {
                b.move_to(x, y);
            } else {
                b.line_to(x, y);
            }
        }
        b.close();
        b.finish().expect("a square")
    }

    fn triangle() -> Path {
        let mut b = PathBuilder::new();
        b.move_to(0.0, 0.0);
        b.line_to(1.0, 0.0);
        b.line_to(0.0, 1.0);
        b.close();
        b.finish().expect("a triangle")
    }

    #[test]
    fn two_outlines_are_walked_from_their_first_points() {
        // A square started at its bottom right corner morphs into a triangle started at the
        // top left: half way, the first point stands half way between the two first points.
        let mut budget = MOST_POINTS;
        let (half, walked) =
            between(&square(2), &triangle(), 0.5, &mut budget).expect("the outlines pair");
        assert!(walked);
        let PathEl::MoveTo(first) = half.elements()[0] else {
            panic!("a figure starts with a move");
        };
        assert!(
            (first.x - 0.5).abs() < 1e-9 && (first.y - 0.5).abs() < 1e-9,
            "{first:?}"
        );
    }
}
