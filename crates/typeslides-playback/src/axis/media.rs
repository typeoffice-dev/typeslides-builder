//! Media over an axis (`docs/design/playback.md`, 「시간축」): where a sound that starts at a time
//! of a slide plays along the slides it goes on through.
//!
//! A medium plays on in real time while the show waits for a click. A wait nobody recorded has no
//! length, so from the first one on where the medium stands is not known: its times are told up to
//! there, and it is drawn on to the end of its last slide.

use super::show::{ShowAxis, breaks};
use super::{Piece, PieceKind, Segment};

/// A stretch of an axis a medium plays over. Its time runs evenly over its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub x: f64,
    pub width: f64,
    /// How long the medium has played at its left edge, and how long it plays over it, in ms.
    pub from: f64,
    pub length: f64,
}

/// Where a medium plays on an axis.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaRun {
    /// Where it starts, and where it stops.
    pub from: f64,
    pub to: f64,
    /// Whether it stops there because it has played out, and not because its last slide ends.
    pub ended: bool,
    /// The stretches asked for whose times are known, from left to right.
    pub stretches: Vec<Stretch>,
    /// The first wait of no recorded length: its left edge and how long the medium has played
    /// there, in ms.
    pub unknown: Option<(f64, f64)>,
    /// The middles of the waits of no recorded length it plays through, among the pieces asked
    /// for.
    pub waits: Vec<f64>,
}

/// Why the times of a medium are told no further.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stop {
    /// It has played out here.
    Ended(f64),
    /// A wait of no recorded length starts here, this many ms into the medium.
    Unknown(f64, f64),
}

/// The walk of a medium over the pieces of an axis.
#[derive(Debug, Default)]
struct Walk {
    /// How long it has played, in ms.
    played: f64,
    /// How long it plays, in ms; `None` for one that goes on until it is stopped.
    lasts: Option<f64>,
    stop: Option<Stop>,
    stretches: Vec<Stretch>,
    waits: Vec<f64>,
}

impl Walk {
    fn new(played: f64, lasts: Option<f64>) -> Self {
        Self {
            played,
            lasts,
            ..Self::default()
        }
    }

    /// Goes over `piece` of the part whose left edge is at `left`, from the time `after` ms into
    /// it.
    fn over(&mut self, piece: &Piece, left: f64, after: f64) {
        if breaks(piece) {
            let x = left + piece.x;
            if self.stop.is_none() {
                self.stop = Some(Stop::Unknown(x, self.played));
            }
            if !matches!(self.stop, Some(Stop::Ended(_))) {
                self.waits.push(x + piece.width / 2.0);
            }
            return;
        }
        let length = piece.length - after;
        if self.stop.is_some() || length <= 0.0 {
            return;
        }
        let a_ms = piece.width / piece.length;
        let x = left + piece.x + after * a_ms;
        let plays = self
            .lasts
            .map_or(length, |lasts| (lasts - self.played).min(length));
        if plays > 0.0 {
            self.stretches.push(Stretch {
                x,
                width: plays * a_ms,
                from: self.played,
                length: plays,
            });
            self.played += plays;
        }
        if self.lasts.is_some_and(|lasts| self.played >= lasts) {
            self.stop = Some(Stop::Ended(x + plays.max(0.0) * a_ms));
        }
    }

    /// Goes over the part `segment` from its left edge, `left`.
    fn through(&mut self, segment: &Segment, left: f64) {
        for piece in &segment.pieces {
            self.over(piece, left, 0.0);
        }
    }

    /// Goes over the part `segment` from the time `t` of step `step` on.
    fn started(&mut self, segment: &Segment, left: f64, step: usize, t: f64) {
        for piece in &segment.pieces {
            if matches!(piece.kind, PieceKind::Transition) || piece.step < step {
                continue;
            }
            let after = match piece.step == step {
                true => (t - piece.from).max(0.0),
                false => 0.0,
            };
            // What of the step had passed before the medium started, the wait for the click that
            // ends the step left out.
            if after > 0.0 && after >= piece.length && !breaks(piece) {
                continue;
            }
            self.over(piece, left, after);
        }
    }

    /// The run from `from`, its last slide ending at `edge`.
    fn run(self, from: f64, edge: f64) -> MediaRun {
        let (to, ended, unknown) = match self.stop {
            Some(Stop::Ended(x)) => (x, true, None),
            Some(Stop::Unknown(x, played)) => (edge, false, Some((x, played))),
            None => (edge, false, None),
        };
        MediaRun {
            from,
            to: to.max(from),
            ended,
            stretches: self.stretches,
            unknown,
            waits: self.waits,
        }
    }
}

impl Segment {
    /// Where a medium plays on this part alone that starts at the time `t` ms of step `step` and
    /// plays `lasts` ms, or until it is stopped. `None` for a step the part does not hold.
    #[must_use]
    pub fn media(&self, step: usize, t: f64, lasts: Option<f64>) -> Option<MediaRun> {
        let from = self.x(step, t)?;
        let mut walk = Walk::new(0.0, lasts);
        walk.started(self, 0.0, step, t);
        Some(walk.run(from, self.media_edge()))
    }

    /// Where the slide is left: the gap to the next one is no part of it.
    fn media_edge(&self) -> f64 {
        let last = (self.pieces.iter().rev()).find(|p| p.kind != PieceKind::Pad);
        last.map_or(0.0, Piece::right).max(self.body.1)
    }
}

impl ShowAxis {
    /// Where a medium plays that starts at the time `t` ms of step `step` of the part at `place`,
    /// plays `lasts` ms, or until it is stopped, and stops at the end of the `slides`th slide the
    /// show plays, its own the first. The stretches and the waits are those of the parts that show
    /// between the two places of `sight`. `None` when the part does not hold the step.
    ///
    /// The slides between are not passed one by one: the time they take is a sum the axis keeps,
    /// so what it costs follows the sight and not the length of the show.
    #[must_use]
    pub fn media(
        &self,
        place: usize,
        (step, t): (usize, f64),
        lasts: Option<f64>,
        slides: u32,
        sight: (f64, f64),
    ) -> Option<MediaRun> {
        let segment = self.segments.get(place)?;
        let left = self.left(place);
        let from = left + segment.x(step, t)?;
        let last = self.spanned(place, slides);
        let mut first = Walk::new(0.0, lasts);
        first.started(segment, left, step, t);
        // How long it has played as the part at `at`, a later one, starts.
        let played = |at: usize| first.played + self.time_between(place + 1, at);
        // The part its times are told no further in: where it plays out, or where a wait comes.
        let ends = lasts.and_then(|lasts| {
            let (mut under, mut over) = (place + 1, last + 1);
            while under < over {
                let middle = usize::midpoint(under, over);
                match played(middle + 1) < lasts {
                    true => under = middle + 1,
                    false => over = middle,
                }
            }
            (under <= last).then_some(under)
        });
        let waits = (self.breaks.range(place + 1..=last.max(place + 1)))
            .find(|at| **at <= last && !self.hidden.contains(at))
            .copied();
        let stop = first.stop.or_else(|| {
            let at = ends.into_iter().chain(waits).min()?;
            let mut walk = Walk::new(played(at), lasts);
            walk.through(&self.segments[at], self.left(at));
            walk.stop
        });
        let edge = self.left(last) + self.segments[last].media_edge();
        let mut seen = Walk::new(0.0, lasts);
        for (at, left, segment) in self.visible(sight.0, sight.1) {
            if at < place || self.hidden.contains(&at) && at != place {
                continue;
            }
            if at > last {
                break;
            }
            if at == place {
                seen.started(segment, left, step, t);
                continue;
            }
            // Before the place its times are told no further, each part starts at a time known.
            match stop {
                Some(Stop::Ended(x)) if x <= left => break,
                Some(Stop::Unknown(x, _)) if x < left => seen.stop = stop,
                _ => seen.played = played(at),
            }
            seen.through(segment, left);
        }
        seen.stop = stop;
        Some(seen.run(from, edge))
    }

    /// Where each slide the show plays from the part at `place` on is left, in order: the ends of a
    /// medium that starts there and plays through one slide, two, and so on.
    pub fn ends_from(&self, place: usize) -> impl Iterator<Item = f64> {
        (self.segments.iter().enumerate())
            .skip(place)
            .filter(move |(at, segment)| *at == place || !segment.hidden)
            .map(|(at, segment)| self.left(at) + segment.media_edge())
    }

    /// The place of the last slide a medium of `slides` slides plays through from the part at
    /// `place`: the ones the show passes over are not counted.
    fn spanned(&self, place: usize, slides: u32) -> usize {
        let end = self.segments.len() - 1;
        let more = usize::try_from(slides.saturating_sub(1)).unwrap_or(usize::MAX);
        let mut last = place.saturating_add(more);
        for over in self.hidden.range(place + 1..) {
            if *over > last {
                break;
            }
            last = last.saturating_add(1);
        }
        let mut last = last.min(end);
        while last > place && self.hidden.contains(&last) {
            last -= 1;
        }
        last
    }

    /// The time from the start of the part at `from` to the start of the one at `to`, the slides
    /// the show passes over left out.
    fn time_between(&self, from: usize, to: usize) -> f64 {
        if to <= from {
            return 0.0;
        }
        let passed: f64 = (self.hidden.range(from..to))
            .map(|at| self.segments[*at].length())
            .sum();
        self.times.before(to) - self.times.before(from) - passed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AxisScale;

    const SCALE: AxisScale = AxisScale {
        second: 100.0,
        wait: 28.0,
        transition: 36.0,
        slide: 0.0,
        gap: 4.0,
    };

    /// A slide where nothing starts by itself, then a click of 2000 ms and one that starts by
    /// itself 500 ms after it and plays 1000 ms.
    fn slide() -> Segment {
        let steps = [(0.0, None), (2000.0, None), (1000.0, Some(500.0))];
        Segment::of_steps(0, steps, &SCALE)
    }

    #[test]
    fn a_sound_plays_out_across_the_steps_that_follow_by_themselves() {
        let run = slide().media(1, 500.0, Some(2200.0)).expect("the step");
        assert_eq!((run.from, run.to, run.ended), (78.0, 298.0, true));
        let spans: Vec<_> = (run.stretches.iter().map(|s| (s.from, s.length))).collect();
        assert_eq!(spans, [(0.0, 1500.0), (1500.0, 500.0), (2000.0, 200.0)]);
        assert_eq!((run.unknown, run.waits), (None, Vec::new()));
    }

    #[test]
    fn a_wait_ends_what_is_known_and_not_the_sound() {
        let run = slide().media(0, 0.0, Some(1000.0)).expect("the step");
        assert_eq!((run.from, run.to, run.ended), (0.0, 406.0, false));
        assert_eq!(run.unknown, Some((0.0, 0.0)));
        assert_eq!(run.waits, [14.0, 392.0]);
        assert!(run.stretches.is_empty());
    }

    #[test]
    fn a_step_the_slide_does_not_have_plays_nothing() {
        assert_eq!(slide().media(7, 0.0, None), None);
    }
}
