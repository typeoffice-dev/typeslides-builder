//! The axis time is drawn along (`docs/design/playback.md`, 「시간축」): a slide's steps, or a
//! show's slides, side by side. Inside what runs by itself the axis is real time; a wait for a
//! click has no length and takes a width of its own, so a place on the axis and a position of the
//! show answer each other piece by piece.
//!
//! [`Segment`] is one slide's part. [`ShowAxis`] holds the parts of a show in the order it plays
//! them, and an edit reads the edited slide's part anew: the others keep theirs, and where each
//! starts is summed when it is asked.

mod media;
mod show;
mod sums;

pub use media::{MediaRun, Stretch};
pub use show::ShowAxis;

/// The widths an axis gives time and what has none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisScale {
    /// One second.
    pub second: f64,
    /// The wait for a click.
    pub wait: f64,
    /// The least width of a transition.
    pub transition: f64,
    /// The least width of a slide, the transition into it left out.
    pub slide: f64,
    /// The gap between two slides no click separates.
    pub gap: f64,
}

impl AxisScale {
    fn width(&self, ms: f64) -> f64 {
        ms * self.second / 1000.0
    }
}

/// What a piece of the axis stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceKind {
    /// The transition into the slide.
    Transition,
    /// A step's effects running.
    Run,
    /// The wait for the click that ends a step: as long as it was recorded, or of no length.
    Wait,
    /// The time after a step's effects before the show goes on by itself: what is left of the
    /// slide's own (`advTm`), or the delay of a step that starts without a click.
    Rest,
    /// Width without time: a slide filled up to its least width, the gap to the next one.
    Pad,
}

/// A stretch of a slide's part of the axis. Its time runs evenly over its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub kind: PieceKind,
    /// The step it belongs to; 0 for the transition.
    pub step: usize,
    /// Its left edge, from the left edge of the slide's part.
    pub x: f64,
    pub width: f64,
    /// The time at its left edge, in ms from the start of its step or of the transition.
    pub from: f64,
    /// Its time in ms; 0 for what has none.
    pub length: f64,
    /// The time since the transition ended at its left edge, in ms, a wait of no recorded length
    /// left out.
    pub shown: f64,
}

impl Piece {
    fn right(&self) -> f64 {
        self.x + self.width
    }

    /// The share of the piece left of `x`, 0 to 1.
    fn share(&self, x: f64) -> f64 {
        if self.width > 0.0 {
            ((x - self.x) / self.width).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// Where the time a view plays leads on a slide's part of the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Passed {
    /// To this time of this step.
    To { step: usize, t: f64 },
    /// To this time of this step, where the show waits for a click, or came from one.
    Stopped { step: usize, t: f64 },
    /// Off the slide, past its last step or before its first, with this much of the time left, in
    /// ms.
    Left(f64),
}

/// One slide's part of an axis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    /// The slide, by its place in the deck.
    pub slide: usize,
    /// Whether the show passes over it: it is drawn, and time played does not stop at it.
    pub hidden: bool,
    /// From left to right, without a gap between two of them, and so in the order of their steps.
    pub pieces: Vec<Piece>,
    /// From where to where the slide itself is drawn: the transition into it comes before, the
    /// wait or the gap to the next slide after.
    pub body: (f64, f64),
    /// When its last step has played, in ms since the transition ended: the least time after which
    /// the slide can be left by itself.
    pub settles: f64,
}

impl Segment {
    /// The steps of one slide alone. Each lasts as long as it reaches in ms
    /// ([`StepClips::reach`](crate::StepClips::reach)); the wait for a click stands before one that
    /// does not start by itself ([`StepClips::after`](crate::StepClips::after)), and after the last.
    #[must_use]
    pub fn of_steps(
        slide: usize,
        steps: impl IntoIterator<Item = (f64, Option<f64>)>,
        scale: &AxisScale,
    ) -> Self {
        let mut segment = Self {
            slide,
            ..Self::default()
        };
        let mut steps = steps.into_iter().enumerate().peekable();
        while let Some((step, (reach, _))) = steps.next() {
            segment.run(step, reach, scale);
            segment.body.1 = segment.width();
            segment.settles += reach;
            match steps.peek().and_then(|(_, (_, after))| *after) {
                Some(after) => {
                    segment.rest(step, after, scale);
                    segment.settles += after;
                }
                None => segment.push(PieceKind::Wait, step, 0.0, scale.wait),
            }
        }
        segment
    }

    /// Its width.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.pieces.last().map_or(0.0, Piece::right)
    }

    /// Its time in ms, a wait of no recorded length left out.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.pieces.iter().map(|p| p.length).sum()
    }

    /// The piece at `x` from its left edge and the time there, in ms from the start of the piece's
    /// step or of the transition; the nearest end for a place outside it.
    #[must_use]
    pub fn at(&self, x: f64) -> Option<(&Piece, f64)> {
        let piece = self
            .pieces
            .iter()
            .rev()
            .find(|p| p.x <= x && p.width > 0.0)
            .or_else(|| self.pieces.first())?;
        Some((piece, piece.from + piece.length * piece.share(x)))
    }

    /// Where the time `t` ms into step `step` stands, from its left edge: a time past the step's
    /// own stands where the step ends. None for a step it does not hold.
    #[must_use]
    pub fn x(&self, step: usize, t: f64) -> Option<f64> {
        let mut last = None;
        for piece in self.timed(step) {
            let into = t - piece.from;
            if into <= piece.length {
                let share = if piece.length > 0.0 {
                    into.max(0.0) / piece.length
                } else {
                    0.0
                };
                return Some(piece.x + piece.width * share);
            }
            last = Some(if piece.length > 0.0 {
                piece.right()
            } else {
                piece.x
            });
        }
        last
    }

    /// How long the show stands in step `step` before it goes on or waits for a click, in ms.
    #[must_use]
    pub fn step_length(&self, step: usize) -> f64 {
        self.timed(step).map(|p| p.length).sum()
    }

    /// Where `ms` more of played time lead from the time `t` of step `step`, back for a time under
    /// 0. A wait for a click stops it on either side.
    #[must_use]
    pub fn passed(&self, step: usize, t: f64, ms: f64) -> Passed {
        let (mut step, mut to) = (step, t + ms);
        while to < 0.0 {
            // What a click started is not run back past it: the wait before it stands between.
            let Some(before) = step.checked_sub(1) else {
                return Passed::Left(to);
            };
            if self.waits(before) {
                return Passed::Stopped { step, t: 0.0 };
            }
            step = before;
            to += self.step_length(step);
        }
        loop {
            let length = self.step_length(step);
            if self.waits(step) && to >= length {
                return Passed::Stopped { step, t: length };
            }
            if to < length {
                return Passed::To { step, t: to };
            }
            to -= length;
            step += 1;
            if self.timed(step).next().is_none() {
                return Passed::Left(to);
            }
        }
    }

    /// Whether a click nobody recorded ends step `step`.
    #[must_use]
    pub fn waits(&self, step: usize) -> bool {
        self.pieces_of(step).iter().any(show::breaks)
    }

    /// The pieces step `step` spends time in.
    fn timed(&self, step: usize) -> impl Iterator<Item = &Piece> {
        let pieces = self.pieces_of(step).iter();
        pieces.filter(|p| !matches!(p.kind, PieceKind::Transition | PieceKind::Pad))
    }

    /// The pieces that belong to step `step`, found without passing those of the steps before it: a
    /// view played for a while goes over many steps one after another.
    fn pieces_of(&self, step: usize) -> &[Piece] {
        let first = self.pieces.partition_point(|p| p.step < step);
        let rest = &self.pieces[first..];
        &rest[..rest.partition_point(|p| p.step == step)]
    }

    /// Its time before its last wait of no recorded length; `None` when it has no such wait.
    fn break_at(&self) -> Option<f64> {
        let last = self.pieces.iter().rposition(show::breaks)?;
        Some(self.pieces[..last].iter().map(|p| p.length).sum())
    }

    /// Adds a piece of `length` ms of `step` at the right end.
    fn push(&mut self, kind: PieceKind, step: usize, length: f64, width: f64) {
        let (x, from, shown) = self.pieces.last().map_or((0.0, 0.0, 0.0), |before| {
            let (from, shown) = if before.kind == PieceKind::Transition {
                (0.0, 0.0)
            } else if before.step == step {
                (before.from + before.length, before.shown + before.length)
            } else {
                (0.0, before.shown + before.length)
            };
            (before.right(), from, shown)
        });
        self.pieces.push(Piece {
            kind,
            step,
            x,
            width,
            from,
            length,
            shown,
        });
    }

    fn run(&mut self, step: usize, length: f64, scale: &AxisScale) {
        self.push(PieceKind::Run, step, length, scale.width(length));
    }

    /// Adds the time after step `step` before the show goes on by itself, when there is any.
    fn rest(&mut self, step: usize, length: f64, scale: &AxisScale) {
        if length > 0.0 {
            self.push(PieceKind::Rest, step, length, scale.width(length));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALE: AxisScale = AxisScale {
        second: 240.0,
        wait: 28.0,
        transition: 36.0,
        slide: 144.0,
        gap: 4.0,
    };

    /// A slide where nothing starts by itself, then a click of 2550 ms and one of 1650 ms.
    fn steps() -> Segment {
        Segment::of_steps(2, [0.0, 2550.0, 1650.0].map(|reach| (reach, None)), &SCALE)
    }

    #[test]
    fn each_step_counts_from_its_own_start_behind_a_wait() {
        let segment = steps();
        assert_eq!(segment.x(0, 0.0), Some(0.0));
        assert_eq!(segment.x(1, 0.0), Some(28.0));
        assert_eq!(segment.x(1, 1000.0), Some(268.0));
        assert_eq!(segment.x(2, 500.0), Some(28.0 + 612.0 + 28.0 + 120.0));
        assert_eq!(segment.x(3, 0.0), None);
        assert_eq!(segment.width(), 3.0 * 28.0 + 612.0 + 396.0);
        assert_eq!(segment.length(), 4200.0);
    }

    #[test]
    fn a_place_and_a_time_answer_each_other() {
        let segment = steps();
        for (step, t) in [(1, 0.0), (1, 733.0), (1, 2549.0), (2, 0.0), (2, 1650.0)] {
            let x = segment.x(step, t).expect("a place");
            let (piece, at) = segment.at(x).expect("a piece");
            // The end of a step is where its wait starts.
            assert_eq!(piece.step, step, "{t}");
            assert!((at - t).abs() < 1e-9, "{t} came back as {at}");
        }
    }

    #[test]
    fn a_step_that_starts_by_itself_follows_the_one_before_it_without_a_wait() {
        let steps = [
            (0.0, None),
            (1000.0, None),
            (500.0, Some(250.0)),
            (0.0, Some(0.0)),
        ];
        let segment = Segment::of_steps(0, steps, &SCALE);
        let kinds: Vec<(PieceKind, usize)> =
            segment.pieces.iter().map(|p| (p.kind, p.step)).collect();
        assert_eq!(
            kinds,
            [
                (PieceKind::Run, 0),
                (PieceKind::Wait, 0),
                (PieceKind::Run, 1),
                (PieceKind::Rest, 1),
                (PieceKind::Run, 2),
                (PieceKind::Run, 3),
                (PieceKind::Wait, 3),
            ]
        );
        assert_eq!(segment.x(2, 0.0), Some(28.0 + 240.0 + 60.0));
        let to = |step, t| Passed::To { step, t };
        assert_eq!(segment.passed(1, 900.0, 200.0), to(1, 1100.0));
        assert_eq!(segment.passed(1, 900.0, 400.0), to(2, 50.0));
        assert_eq!(segment.passed(2, 50.0, -100.0), to(1, 1200.0));
    }

    #[test]
    fn a_wait_stands_at_the_end_of_its_step() {
        let segment = steps();
        let end = segment.x(1, 2550.0).expect("the end");
        let (piece, at) = segment.at(end + 14.0).expect("a piece");
        assert_eq!((piece.kind, piece.step, at), (PieceKind::Wait, 1, 2550.0));
        // A time past the step's last effect is not drawn past its end.
        assert_eq!(segment.x(1, 9000.0), Some(end));
    }

    #[test]
    fn time_played_stops_where_a_click_is_awaited() {
        let segment = steps();
        let to = |step, t| Passed::To { step, t };
        let stopped = |step, t| Passed::Stopped { step, t };
        assert_eq!(segment.passed(1, 100.0, 40.0), to(1, 140.0));
        assert_eq!(segment.passed(1, 2540.0, 40.0), stopped(1, 2550.0));
        assert_eq!(segment.passed(1, 2550.0, 40.0), stopped(1, 2550.0));
        // Nothing starts with the slide: its first step waits at once.
        assert_eq!(segment.passed(0, 0.0, 40.0), stopped(0, 0.0));
        assert_eq!(segment.passed(2, 1650.0, -650.0), to(2, 1000.0));
        assert_eq!(segment.passed(2, 100.0, -400.0), stopped(2, 0.0));
        assert_eq!(segment.passed(0, 0.0, -10.0), Passed::Left(-10.0));
    }

    #[test]
    fn time_played_goes_over_very_many_steps_and_back() {
        const STEPS: usize = 50_000;
        let segment = Segment::of_steps(0, vec![(1.0, Some(1.0)); STEPS], &SCALE);
        assert_eq!(segment.pieces.len(), 2 * STEPS);
        let to = |step, t| Passed::To { step, t };
        let last = STEPS - 1;
        let whole = 2.0 * last as f64;
        assert_eq!(segment.passed(0, 0.0, whole), to(last, 0.0));
        assert_eq!(segment.passed(last, 0.0, -whole), to(0, 0.0));
        let x = segment.x(last, 0.0).expect("a place");
        assert!((x - whole * 0.24).abs() < 1e-3, "{x}");
    }

    #[test]
    fn a_place_outside_stands_at_the_nearest_end() {
        let segment = steps();
        let (first, t) = segment.at(-50.0).expect("a piece");
        assert_eq!((first.kind, first.step, t), (PieceKind::Run, 0, 0.0));
        let (last, t) = segment.at(1e6).expect("a piece");
        assert_eq!((last.kind, last.step, t), (PieceKind::Wait, 2, 1650.0));
        assert!(Segment::default().at(0.0).is_none());
    }
}
