//! An outline read as the figures it is made of, each its lines and curves in order
//! (`docs/design/playback.md`, 「모핑」).

use typecore_draw::{PathEl, Point};

/// How near its first point a figure ends for no line to close it, and how near each other the
/// points of two outlines lie for the two to be one, in the box of the element.
pub(super) const NEAR: f64 = 1e-6;

/// The size a hole opens from in an outline of at most [`FEW`] straight sides and in any other, in
/// sizes of that outline: fitted to a triangle, rectangles, a cut rectangle, an octagon and an
/// ellipse.
const OPENS_FROM: [f64; 2] = [0.45, 0.1];
const FEW: usize = 4;

/// The point `q` of the way from `a` to `b`.
pub(super) fn lerp(a: Point, b: Point, q: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * q, a.y + (b.y - a.y) * q)
}

/// A line or a curve of an outline, a line with its handles at its thirds.
#[derive(Clone, Copy)]
pub(super) struct Piece {
    pub points: [Point; 4],
    pub straight: bool,
}

impl Piece {
    pub fn line(a: Point, b: Point) -> Self {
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
    pub fn part(&self, from: f64, to: f64) -> Self {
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
    pub fn at(&self, into: &Self, q: f64) -> [Point; 4] {
        std::array::from_fn(|k| lerp(self.points[k], into.points[k], q))
    }
}

/// One figure of a path: its pieces from its first point on, the line that closes it one of them.
pub(super) struct Figure {
    pub first: Point,
    pub pieces: Vec<Piece>,
    pub closed: bool,
}

impl Figure {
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
    pub fn bounds(&self) -> (Point, Point) {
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
    pub fn opening(&self) -> Self {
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
pub(super) struct Region {
    pub outer: Figure,
    pub hole: Option<Figure>,
}

impl Region {
    pub fn pieces(&self) -> usize {
        self.outer.pieces.len() + self.hole.as_ref().map_or(0, |hole| hole.pieces.len())
    }
}

/// The region of `els`; `None` for more figures than one around a hole, or none.
pub(super) fn region(els: &[PathEl]) -> Option<Region> {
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
pub(super) fn figures(els: &[PathEl]) -> Vec<Figure> {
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
