//! The parts of a show's slides side by side, in the order it plays them.

use std::collections::{BTreeMap, BTreeSet};

use super::sums::Sums;
use super::{AxisScale, Piece, PieceKind, Segment};
use crate::show::{Position, ShowPlan, SlideSummary};

/// The axis of a show.
///
/// Drawn as the slides state it, a wait for a click is a break: the time before it and the time
/// after it do not add up. Drawn `recorded`, the clicks the slides recorded take their recorded
/// time, every width is real time, and the axis runs on from the start of the show but for the
/// clicks nobody recorded.
#[derive(Clone, Debug, PartialEq)]
pub struct ShowAxis {
    scale: AxisScale,
    recorded: bool,
    segments: Vec<Segment>,
    /// The places in the order of each slide, by its place in the deck.
    places: BTreeMap<usize, Vec<usize>>,
    widths: Sums,
    times: Sums,
    /// The places whose slide holds a wait of no recorded length, or has one after it.
    breaks: BTreeSet<usize>,
}

impl ShowAxis {
    /// The axis of the slides `order` names by their places in the deck, as `plan` plays them.
    /// `order` is the caller's: every slide of the deck, the hidden ones among them, or a custom
    /// show's.
    #[must_use]
    pub fn new(
        plan: &ShowPlan,
        order: impl IntoIterator<Item = usize>,
        scale: AxisScale,
        recorded: bool,
    ) -> Self {
        let order: Vec<usize> = order
            .into_iter()
            .filter(|slide| plan.slide(*slide).is_some())
            .collect();
        let mut out = Self {
            scale,
            recorded,
            segments: Vec::with_capacity(order.len()),
            places: BTreeMap::new(),
            widths: Sums::default(),
            times: Sums::default(),
            breaks: BTreeSet::new(),
        };
        for (place, &slide) in order.iter().enumerate() {
            let Some(summary) = plan.slide(slide) else {
                continue;
            };
            let segment = out.read(summary, slide, place + 1 == order.len());
            if segment.break_at().is_some() {
                out.breaks.insert(place);
            }
            out.segments.push(segment);
            out.places.entry(slide).or_default().push(place);
        }
        out.widths = Sums::new(out.segments.iter().map(Segment::width));
        out.times = Sums::new(out.segments.iter().map(Segment::length));
        out
    }

    /// Reads slide `slide` anew after an edit to it: the parts of the other slides stay as they
    /// are.
    pub fn update(&mut self, plan: &ShowPlan, slide: usize) {
        let Some(summary) = plan.slide(slide) else {
            return;
        };
        for place in self.places.get(&slide).cloned().unwrap_or_default() {
            let segment = self.read(summary, slide, place + 1 == self.segments.len());
            let before = &self.segments[place];
            self.widths.add(place, segment.width() - before.width());
            self.times.add(place, segment.length() - before.length());
            if segment.break_at().is_some() {
                self.breaks.insert(place);
            } else {
                self.breaks.remove(&place);
            }
            self.segments[place] = segment;
        }
    }

    /// The slides' parts, in order.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The width of the whole axis.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.widths.before(self.segments.len())
    }

    /// The left edge of the part at `place` of the order.
    #[must_use]
    pub fn left(&self, place: usize) -> f64 {
        self.widths.before(place)
    }

    /// The parts that show between `from` and `to`, each with its place in the order and its left
    /// edge: what a view draws, found without passing the parts before it.
    pub fn visible(&self, from: f64, to: f64) -> impl Iterator<Item = (usize, f64, &Segment)> {
        let first = self.widths.within(from.max(0.0));
        let mut x = self.widths.before(first);
        self.segments
            .iter()
            .enumerate()
            .skip(first)
            .map(move |(place, segment)| {
                let left = x;
                x += segment.width();
                (place, left, segment)
            })
            .take_while(move |(_, left, _)| *left < to)
    }

    /// The pieces of the part at `place`, each with the time the ruler shows at its left edge: ms
    /// since the last wait of no recorded length, or since the start of the show.
    pub fn ruled(&self, place: usize) -> impl Iterator<Item = (f64, &Piece)> {
        let mut clock = self.clock(place);
        self.segments
            .get(place)
            .into_iter()
            .flat_map(|segment| &segment.pieces)
            .map(move |piece| {
                let at = clock;
                clock = if breaks(piece) {
                    0.0
                } else {
                    at + piece.length
                };
                (at, piece)
            })
    }

    /// The ruler's time at the left edge of the part at `place`.
    fn clock(&self, place: usize) -> f64 {
        let at = self.times.before(place);
        match self.breaks.range(..place).next_back() {
            Some(&broken) => {
                let ended = self.segments[broken].break_at().unwrap_or(0.0);
                at - self.times.before(broken) - ended
            }
            None => at,
        }
    }

    /// The show's position at `x`, and the place in the order it stands at. In a wait the show
    /// stands at the end of the step before it; past the last slide, at its end.
    #[must_use]
    pub fn at(&self, x: f64) -> Option<(usize, Position)> {
        let last = self.segments.len().checked_sub(1)?;
        let place = self.widths.within(x.max(0.0)).min(last);
        let segment = &self.segments[place];
        let (piece, t) = segment.at(x - self.widths.before(place))?;
        let slide = segment.slide;
        let at = match piece.kind {
            PieceKind::Transition => Position::Transition {
                slide,
                from: place
                    .checked_sub(1)
                    .map(|before| self.segments[before].slide),
                t: whole(t),
            },
            PieceKind::Run | PieceKind::Wait | PieceKind::Rest | PieceKind::Pad => Position::Step {
                slide,
                step: piece.step,
                t: whole(t),
                shown: whole(piece.shown + t - piece.from),
            },
        };
        Some((place, at))
    }

    /// Where the position `at` stands on the part at `place` of the order; `None` when that part is
    /// another slide's, or the position is past the show's end.
    #[must_use]
    pub fn x(&self, place: usize, at: &Position) -> Option<f64> {
        let segment = self.segments.get(place)?;
        let inside = match *at {
            Position::Transition { slide, t, .. } if slide == segment.slide => {
                let piece = segment
                    .pieces
                    .first()
                    .filter(|p| p.kind == PieceKind::Transition)?;
                let share = if piece.length > 0.0 {
                    (f64::from(t) / piece.length).min(1.0)
                } else {
                    0.0
                };
                piece.x + piece.width * share
            }
            Position::Step { slide, step, t, .. } if slide == segment.slide => {
                segment.x(step, f64::from(t))?
            }
            Position::Transition { .. } | Position::Step { .. } | Position::End => return None,
        };
        Some(self.widths.before(place) + inside)
    }

    /// The part of slide `slide`, whose summary is `summary`; `last` for the last of the show.
    fn read(&self, summary: &SlideSummary, slide: usize, last: bool) -> Segment {
        let (scale, recorded) = (&self.scale, self.recorded);
        let mut out = Segment {
            slide,
            ..Segment::default()
        };
        if let Some(transition) = summary.transition {
            let length = f64::from(transition.duration);
            let width = scale.width(length);
            let least = if recorded { 0.0 } else { scale.transition };
            out.push(PieceKind::Transition, 0, length, width.max(least));
        }
        let left = out.width();
        let steps = summary.step_ends.len().max(1);
        // The time since the transition ended, a wait of no recorded length left out.
        let mut shown = 0.0;
        for step in 0..steps {
            let ends = summary.step_ends.get(step).copied().flatten();
            let clicked = (recorded && step + 1 < steps)
                .then(|| summary.recorded.get(step).copied())
                .flatten()
                .map(f64::from);
            // A click recorded before the effects had ended cut them short.
            let runs = ends.map_or(0.0, f64::from);
            let run = clicked.map_or(runs, |at| runs.min((at - shown).max(0.0)));
            out.run(step, run, scale);
            shown += run;
            if step + 1 == steps {
                break;
            }
            match clicked {
                // A click that came while the effects still played was not waited for.
                Some(at) if at <= shown => {}
                Some(at) => {
                    out.push(PieceKind::Wait, step, at - shown, scale.width(at - shown));
                    shown = at;
                }
                None => out.push(PieceKind::Wait, step, 0.0, scale.wait),
            }
        }
        out.settles = shown;
        let step = steps - 1;
        if let Some(rest) = summary.advance_after.map(|after| f64::from(after) - shown)
            && rest > 0.0
        {
            out.push(PieceKind::Rest, step, rest, scale.width(rest));
        }
        let drawn = out.width() - left;
        if !recorded && drawn < scale.slide {
            out.push(PieceKind::Pad, step, 0.0, scale.slide - drawn);
        }
        out.body = (left, out.width());
        if !last {
            if summary.advance_after.is_none() {
                out.push(PieceKind::Wait, step, 0.0, scale.wait);
            } else if !recorded {
                out.push(PieceKind::Pad, step, 0.0, scale.gap);
            }
        }
        out
    }
}

/// Whether the time before `piece` and the time after it do not add up.
pub(super) fn breaks(piece: &Piece) -> bool {
    piece.kind == PieceKind::Wait && piece.length <= 0.0
}

/// `ms` as a whole time of the show, a sum of fractions just under one counted as it.
fn whole(ms: f64) -> u32 {
    (ms + 1e-6) as u32
}
