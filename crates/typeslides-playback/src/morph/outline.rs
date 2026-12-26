//! The outline between two outlines (`docs/design/playback.md`, 「모핑」): the lines and curves of
//! both are paired in their order from the first point on, and where their numbers differ each
//! is cut where a piece of the other ends. What is measured here is on PowerPoint 16.114's movies
//! (`testing/powerpoint-probes/morph-content`).

use typecore_draw::{Path, PathBuilder, PathEl, Point};

/// The steps an outline is divided into to find where it is cut, shared out among its pieces.
const STEPS: usize = 60;

/// The steps the pieces of an outline share that its author left open: the way back from its last
/// point to its first takes the rest.
const OPEN_STEPS: usize = 39;

/// How near its first point a figure ends for no line to close it, and how near each other the
/// points of two outlines lie for the two to be one, in the box of the element.
const NEAR: f64 = 1e-6;

/// The most elements an outline may have for a morph to meet it: past this the two outlines
/// are faded into each other instead, so one frame's work stays bounded.
pub(crate) const MOST_ELEMENTS: usize = 4096;

/// The most pieces of outlines that are cut a frame holds together, across every pair of the
/// morph: past it the further pairs of different outlines cross over instead.
pub(crate) const MOST_PIECES: usize = 8192;

/// The size a hole opens from in an outline of at most [`FEW`] straight sides and in any other, in
/// sizes of that outline: fitted to a triangle, rectangles, a cut rectangle, an octagon and an
/// ellipse.
const OPENS_FROM: [f64; 2] = [0.45, 0.1];
const FEW: usize = 4;

/// Two outlines at one share of the way from the one to the other.
#[derive(Debug)]
pub(crate) struct Met {
    /// The outline there, with a hole or a closing line that only one of the two has.
    pub path: Path,
    pub less: Option<Less>,
}

/// What one of the two drawings has less of than the outline they meet in.
#[derive(Debug)]
pub(crate) struct Less {
    /// Whether it is the outgoing one.
    pub outgoing: bool,
    pub part: Part,
}

/// What a drawing has of the outline two drawings meet in.
#[derive(Debug)]
pub(crate) enum Part {
    /// All of it but the hole.
    Outline(Path),
    /// All of it, but its line ends at the last point and does not follow the way back.
    Line(Path),
}

/// Why a morph does not meet two outlines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unmet {
    /// PowerPoint fades them into each other: only an outline of one figure, or of one around a
    /// hole, moves.
    Apart,
    /// One of them has more than [`MOST_ELEMENTS`], or the frame has cut as many pieces as it may.
    TooMany,
}

/// `from` and `into` at `q`, the pieces of outlines that are cut taken from `budget`.
pub(crate) fn between(from: &Path, into: &Path, q: f64, budget: &mut usize) -> Result<Met, Unmet> {
    let whole = |path| Met { path, less: None };
    let (a, b) = (from.elements(), into.elements());
    if alike(a, b) {
        return Ok(whole(into.clone()));
    }
    let (Some(ra), Some(rb)) = (region(a), region(b)) else {
        return Err(Unmet::Apart);
    };
    if a.len() > MOST_ELEMENTS || b.len() > MOST_ELEMENTS {
        return Err(Unmet::TooMany);
    }
    if same_elements(a, b) && ra.hole.is_none() {
        let els = a.iter().zip(b).map(|(x, y)| lerp_el(*x, *y, q)).collect();
        return Path::new(els).map(whole).map_err(|_| Unmet::Apart);
    }
    *budget = budget
        .checked_sub(ra.pieces() + rb.pieces())
        .ok_or(Unmet::TooMany)?;
    let (open_a, open_b) = (!ra.outer.closed, !rb.outer.closed);
    let outer = paired(&ra.outer.placed(), &rb.outer.placed());
    // The way back of an outline both leave open is no part of it.
    let outer = if open_a && open_b {
        along_the_line(&outer)
    } else {
        &outer
    };
    let hole = match (&ra.hole, &rb.hole) {
        (None, None) => None,
        (Some(x), Some(y)) => Some(paired(&x.placed(), &y.placed())),
        (None, Some(y)) if ra.outer.closed => {
            Some(paired(&ra.outer.opening().placed(), &y.placed()))
        }
        (Some(x), None) if rb.outer.closed => {
            Some(paired(&x.placed(), &rb.outer.opening().placed()))
        }
        _ => return Err(Unmet::Apart),
    };
    let finish = |b: PathBuilder| b.finish().map_err(|_| Unmet::Apart);
    let mut path = PathBuilder::new();
    write(&mut path, outer, q, !(open_a && open_b));
    if let Some(hole) = &hole {
        write(&mut path, hole, q, true);
    }
    let less = if ra.hole.is_some() != rb.hole.is_some() {
        let mut only = PathBuilder::new();
        write(&mut only, outer, q, true);
        Some(Less {
            outgoing: ra.hole.is_none(),
            part: Part::Outline(finish(only)?),
        })
    } else if open_a != open_b {
        let mut line = PathBuilder::new();
        write(&mut line, along_the_line(outer), q, false);
        Some(Less {
            outgoing: open_a,
            part: Part::Line(finish(line)?),
        })
    } else {
        None
    };
    Ok(Met {
        path: finish(path)?,
        less,
    })
}

/// Adds the figure `pairs` make at `q` to `path`.
fn write(path: &mut PathBuilder, pairs: &[Pair], q: f64, close: bool) {
    for (i, Pair { from, into, .. }) in pairs.iter().enumerate() {
        let [start, c1, c2, end] = from.at(into, q);
        if i == 0 {
            path.move_to(start.x, start.y);
        }
        if from.straight && into.straight {
            path.line_to(end.x, end.y);
        } else {
            path.cubic_to(c1, c2, end);
        }
    }
    if close {
        path.close();
    }
}

/// The pairs before the way back of an outline that is left open.
fn along_the_line(pairs: &[Pair]) -> &[Pair] {
    let end = pairs
        .iter()
        .take_while(|pair| pair.until <= OPEN_STEPS as f64)
        .count();
    pairs.get(..end).unwrap_or(pairs)
}

/// Whether two outlines are one, drawn of the same elements.
fn alike(a: &[PathEl], b: &[PathEl]) -> bool {
    let near = |p: Point, q: Point| (p.x - q.x).abs().max((p.y - q.y).abs()) <= NEAR;
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| match (*x, *y) {
            (PathEl::MoveTo(p), PathEl::MoveTo(q)) | (PathEl::LineTo(p), PathEl::LineTo(q)) => {
                near(p, q)
            }
            (PathEl::QuadTo(c, p), PathEl::QuadTo(d, q)) => near(c, d) && near(p, q),
            (PathEl::CubicTo(c1, c2, p), PathEl::CubicTo(d1, d2, q)) => {
                near(c1, d1) && near(c2, d2) && near(p, q)
            }
            (PathEl::Close, PathEl::Close) => true,
            _ => false,
        })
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

/// A line or a curve of an outline, a line with its handles at its thirds.
#[derive(Clone, Copy)]
struct Piece {
    points: [Point; 4],
    straight: bool,
}

impl Piece {
    fn line(a: Point, b: Point) -> Self {
        Self {
            points: [a, lerp(a, b, 1.0 / 3.0), lerp(a, b, 2.0 / 3.0), b],
            straight: true,
        }
    }

    /// The curve of one handle as the curve of two it equals.
    fn quad(a: Point, c: Point, b: Point) -> Self {
        Self {
            points: [a, lerp(a, c, 2.0 / 3.0), lerp(b, c, 2.0 / 3.0), b],
            straight: false,
        }
    }

    /// The part between `from` and `to`, shares of the piece.
    fn part(&self, from: f64, to: f64) -> Self {
        let at = |x: f64, y: f64, z: f64| {
            let [a, b, c, d] = self.points;
            let (ab, bc, cd) = (lerp(a, b, x), lerp(b, c, x), lerp(c, d, x));
            lerp(lerp(ab, bc, y), lerp(bc, cd, y), z)
        };
        Self {
            points: [
                at(from, from, from),
                at(from, from, to),
                at(from, to, to),
                at(to, to, to),
            ],
            straight: self.straight,
        }
    }

    /// The piece the other way round.
    fn back(&self) -> Self {
        let [a, b, c, d] = self.points;
        Self {
            points: [d, c, b, a],
            straight: self.straight,
        }
    }

    /// The points on the way from this piece to `into` at `q`.
    fn at(&self, into: &Self, q: f64) -> [Point; 4] {
        std::array::from_fn(|k| lerp(self.points[k], into.points[k], q))
    }
}

/// One figure of a path: its pieces from its first point on, the line that closes it one of them.
struct Figure {
    first: Point,
    pieces: Vec<Piece>,
    closed: bool,
}

/// A piece with the steps it takes of an outline's.
struct Placed {
    piece: Piece,
    from: f64,
    until: f64,
}

/// A piece of one outline with the piece of the other it moves into, up to step `until`.
struct Pair {
    from: Piece,
    into: Piece,
    until: f64,
}

impl Figure {
    /// The figure's pieces at their steps, the way back of an open one last.
    fn placed(&self) -> Vec<Placed> {
        let steps = if self.closed { STEPS } else { OPEN_STEPS };
        let count = self.pieces.len();
        let mut out: Vec<Placed> = self
            .pieces
            .iter()
            .enumerate()
            .map(|(i, piece)| Placed {
                piece: *piece,
                from: start(i, count, steps),
                until: start(i + 1, count, steps),
            })
            .collect();
        if !self.closed {
            let last = self.pieces.last().map_or(self.first, |p| p.points[3]);
            out.push(Placed {
                piece: Piece::line(last, self.first),
                from: OPEN_STEPS as f64,
                until: STEPS as f64,
            });
        }
        out
    }

    /// The points the figure passes, two of each piece.
    fn passed(&self) -> impl Iterator<Item = Point> {
        self.pieces.iter().flat_map(|piece| {
            let [a, b, c, d] = piece.points;
            let half = |a: f64, b: f64, c: f64, d: f64| (a + 3.0 * (b + c) + d) / 8.0;
            [
                a,
                Point::new(half(a.x, b.x, c.x, d.x), half(a.y, b.y, c.y, d.y)),
            ]
        })
    }

    /// The area the figure surrounds, its sign the way round it goes.
    fn area(&self) -> f64 {
        let mut points = self.passed();
        let Some(first) = points.next() else {
            return 0.0;
        };
        let (mut area, mut pen) = (0.0, first);
        for p in points.chain([first]) {
            area += (pen.x * p.y - p.x * pen.y) / 2.0;
            pen = p;
        }
        area
    }

    /// The least and the greatest of the points the figure passes.
    fn bounds(&self) -> (Point, Point) {
        self.passed()
            .fold((self.first, self.first), |(low, high), p| {
                (
                    Point::new(low.x.min(p.x), low.y.min(p.y)),
                    Point::new(high.x.max(p.x), high.y.max(p.y)),
                )
            })
    }

    /// The figure a hole opens from within this one: this one the other way round, small about its
    /// middle.
    fn opening(&self) -> Self {
        let (low, high) = self.bounds();
        let middle = lerp(low, high, 0.5);
        let plain = self.pieces.len() <= FEW && self.pieces.iter().all(|p| p.straight);
        let size = OPENS_FROM[usize::from(!plain)];
        let small = |p: Point| lerp(middle, p, size);
        Self {
            first: small(self.first),
            pieces: self
                .pieces
                .iter()
                .rev()
                .map(|piece| Piece {
                    points: piece.back().points.map(small),
                    straight: piece.straight,
                })
                .collect(),
            closed: true,
        }
    }
}

/// An outline a morph moves: one figure, or one around a hole that goes the other way round.
struct Region {
    outer: Figure,
    hole: Option<Figure>,
}

impl Region {
    fn pieces(&self) -> usize {
        self.outer.pieces.len() + self.hole.as_ref().map_or(0, |hole| hole.pieces.len())
    }
}

/// The region of `els`; `None` for more figures than one around a hole, or none.
fn region(els: &[PathEl]) -> Option<Region> {
    let mut figures = figures(els).into_iter();
    match (figures.next(), figures.next(), figures.next()) {
        (Some(outer), None, _) => Some(Region { outer, hole: None }),
        (Some(a), Some(b), None) if a.closed && b.closed => {
            let (x, y) = (a.area(), b.area());
            let (outer, hole) = if x.abs() >= y.abs() { (a, b) } else { (b, a) };
            let ((low, high), (inner_low, inner_high)) = (outer.bounds(), hole.bounds());
            let within = low.x <= inner_low.x + NEAR
                && low.y <= inner_low.y + NEAR
                && high.x >= inner_high.x - NEAR
                && high.y >= inner_high.y - NEAR;
            (x * y < 0.0 && within).then_some(Region {
                outer,
                hole: Some(hole),
            })
        }
        _ => None,
    }
}

/// The figures of `els` that draw something.
fn figures(els: &[PathEl]) -> Vec<Figure> {
    let mut out: Vec<Figure> = Vec::new();
    let mut pen = Point::new(0.0, 0.0);
    for el in els {
        let (piece, end) = match *el {
            PathEl::MoveTo(p) => {
                out.push(figure(p));
                pen = p;
                continue;
            }
            PathEl::Close => {
                if let Some(last) = out.last_mut() {
                    let far = (pen.x - last.first.x)
                        .abs()
                        .max((pen.y - last.first.y).abs());
                    if far > NEAR {
                        last.pieces.push(Piece::line(pen, last.first));
                    }
                    last.closed = true;
                    pen = last.first;
                }
                continue;
            }
            PathEl::LineTo(p) => (Piece::line(pen, p), p),
            PathEl::QuadTo(c, p) => (Piece::quad(pen, c, p), p),
            PathEl::CubicTo(c1, c2, p) => (
                Piece {
                    points: [pen, c1, c2, p],
                    straight: false,
                },
                p,
            ),
        };
        // What follows a closed figure without a move starts at the point it closed at.
        if out.last().is_none_or(|last| last.closed) {
            out.push(figure(pen));
        }
        if let Some(last) = out.last_mut() {
            last.pieces.push(piece);
        }
        pen = end;
    }
    out.retain(|figure| !figure.pieces.is_empty());
    out
}

fn figure(first: Point) -> Figure {
    Figure {
        first,
        pieces: Vec::new(),
        closed: false,
    }
}

/// Where piece `i` of `count` that share `steps` starts: at a whole step, the pieces that start at
/// one step sharing it evenly.
fn start(i: usize, count: usize, steps: usize) -> f64 {
    let step = i * steps / count;
    let first = |step: usize| (step * count).div_ceil(steps);
    let (from, to) = (first(step), first(step + 1));
    step as f64 + (i - from) as f64 / (to - from).max(1) as f64
}

/// The pieces of two figures paired one to one: each cut where a piece of the other ends.
fn paired(a: &[Placed], b: &[Placed]) -> Vec<Pair> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    let mut from = 0.0;
    while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
        let until = x.until.min(y.until);
        let part = |of: &Placed| {
            let share = |at: f64| (at - of.from) / (of.until - of.from);
            of.piece.part(share(from), share(until))
        };
        out.push(Pair {
            from: part(x),
            into: part(y),
            until,
        });
        i += usize::from(x.until <= until);
        j += usize::from(y.until <= until);
        from = until;
    }
    out
}

#[cfg(test)]
#[path = "outline_tests.rs"]
mod tests;
