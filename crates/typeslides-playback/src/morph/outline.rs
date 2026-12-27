//! The outline between two outlines (`docs/design/playback.md`, 「모핑」): the lines and curves of
//! both are paired in their order from the first point on, and where their numbers differ each
//! is cut where a piece of the other ends. What is measured here is on PowerPoint 16.114's movies
//! (`testing/powerpoint-probes/morph-content`).

use typecore_draw::{Affine, Path, PathBuilder, PathEl, Point};

use super::figure::{Figure, NEAR, Piece, lerp, region};

/// The steps an outline is divided into to find where it is cut, shared out among its pieces.
const STEPS: usize = 60;

/// The steps the pieces of an outline share that its author left open: the way back from its last
/// point to its first takes the rest.
const OPEN_STEPS: usize = 39;

/// The most elements an outline may have for a morph to meet it: past this the two outlines
/// are faded into each other instead, so one frame's work stays bounded.
pub(crate) const MOST_ELEMENTS: usize = 4096;

/// The most pieces of outlines that are cut a frame holds together, across every pair of the
/// morph: past it the further pairs of different outlines cross over instead.
pub(crate) const MOST_PIECES: usize = 8192;

/// Two outlines at one share of the way from the one to the other.
#[derive(Debug)]
pub(crate) struct Met {
    /// The outline there, with a hole or a closing line that only one of the two has.
    pub path: Path,
    pub less: Option<Less>,
    /// Whether the two outlines are one in their boxes, so that nothing of it changes on the way.
    pub still: bool,
}

impl Met {
    /// The outline mapped by `to`.
    pub(super) fn transformed(self, to: Affine) -> Self {
        let less = self.less.map(|less| Less {
            part: match less.part {
                Part::Outline(path) => Part::Outline(path.transformed(to)),
                Part::Line(path) => Part::Line(path.transformed(to)),
            },
            ..less
        });
        Self {
            path: self.path.transformed(to),
            less,
            still: self.still,
        }
    }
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
    let whole = |path, still| Met {
        path,
        less: None,
        still,
    };
    let (a, b) = (from.elements(), into.elements());
    if alike(a, b) {
        return Ok(whole(into.clone(), true));
    }
    let (Some(ra), Some(rb)) = (region(a), region(b)) else {
        return Err(Unmet::Apart);
    };
    if a.len() > MOST_ELEMENTS || b.len() > MOST_ELEMENTS {
        return Err(Unmet::TooMany);
    }
    if same_elements(a, b) && ra.hole.is_none() {
        let els = a.iter().zip(b).map(|(x, y)| lerp_el(*x, *y, q)).collect();
        return Path::new(els)
            .map(|path| whole(path, false))
            .map_err(|_| Unmet::Apart);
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
        still: false,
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
