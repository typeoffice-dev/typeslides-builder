//! The parts of a show's slides side by side, in the order it plays them.

use std::collections::{BTreeMap, BTreeSet};

use super::sums::Sums;
use super::{AxisScale, Passed, Piece, PieceKind, Segment};
use crate::show::{Position, ShowPlan};
use crate::summary::SlideSummary;

/// The axis of a show.
///
/// Drawn as the slides state it, a wait for a click is a break: the time before it and the time
/// after it do not add up. Drawn `recorded`, the clicks the slides recorded take their recorded
/// time, every width is real time, and the axis runs on from the start of the show but for the
/// clicks nobody recorded. A show that leaves its times aside (`useTimings`) waits for a click
/// after every slide and has nothing recorded.
#[derive(Clone, Debug, PartialEq)]
pub struct ShowAxis {
    scale: AxisScale,
    recorded: bool,
    /// Whether the show moves on the slides' own times.
    timed: bool,
    pub(super) segments: Vec<Segment>,
    /// The places in the order of each slide, by its place in the deck.
    places: BTreeMap<usize, Vec<usize>>,
    widths: Sums,
    pub(super) times: Sums,
    /// The places whose slide holds a wait of no recorded length, or has one after it.
    pub(super) breaks: BTreeSet<usize>,
    /// The places whose slide the show passes over.
    pub(super) hidden: BTreeSet<usize>,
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
            recorded: recorded && plan.uses_timings(),
            timed: plan.uses_timings(),
            segments: Vec::with_capacity(order.len()),
            places: BTreeMap::new(),
            widths: Sums::default(),
            times: Sums::default(),
            breaks: BTreeSet::new(),
            hidden: BTreeSet::new(),
        };
        for (place, &slide) in order.iter().enumerate() {
            let Some(summary) = plan.slide(slide) else {
                continue;
            };
            let segment = out.read(summary, slide, place + 1 == order.len());
            if segment.break_at().is_some() {
                out.breaks.insert(place);
            }
            if segment.hidden {
                out.hidden.insert(place);
            }
            out.segments.push(segment);
            out.places.entry(slide).or_default().push(place);
        }
        out.widths = Sums::new(out.segments.iter().map(Segment::width));
        out.times = Sums::new(out.segments.iter().map(Segment::length));
        out
    }

    /// Whether the slides of `order` the show plays hold the times a rehearsal records: a click
    /// recorded on one of them, or no slide among them that waits for one. An axis of real time is
    /// drawn for such slides while the show uses its timings.
    #[must_use]
    pub fn records(plan: &ShowPlan, order: impl IntoIterator<Item = usize>) -> bool {
        let mut clicked = false;
        let mut waits = false;
        let mut any = false;
        let played = order.into_iter().filter_map(|slide| plan.slide(slide));
        for summary in played.filter(|summary| !summary.hidden) {
            let steps = summary.step_ends.len().saturating_sub(1);
            let clicks = (0..steps)
                .filter(|step| summary.follows(*step).is_none())
                .count();
            clicked |= clicks > 0 && !summary.recorded.is_empty();
            waits |= summary.recorded.len() < clicks || summary.advance_after.is_none();
            any = true;
        }
        plan.uses_timings() && any && (clicked || !waits)
    }

    /// Whether it is drawn in recorded time.
    #[must_use]
    pub fn recorded(&self) -> bool {
        self.recorded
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
            if segment.hidden {
                self.hidden.insert(place);
            } else {
                self.hidden.remove(&place);
            }
            self.segments[place] = segment;
        }
    }

    /// The slides' parts, in order.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The places in the order of the slide at `slide` of the deck: none for one the order leaves
    /// out, several for one a custom show repeats.
    #[must_use]
    pub fn places(&self, slide: usize) -> &[usize] {
        self.places.get(&slide).map_or(&[], Vec::as_slice)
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

    /// The time the ruler shows where the position `at` stands on the part at `place`, in ms as
    /// [`ShowAxis::ruled`] counts it; `None` where [`ShowAxis::x`] has no place for it.
    #[must_use]
    pub fn clock_at(&self, place: usize, at: &Position) -> Option<f64> {
        let shown = self.segments.get(place)?.slide;
        let (into, t) = match *at {
            Position::Transition { slide, t, .. } if slide == shown => (None, f64::from(t)),
            Position::Step { slide, step, t, .. } if slide == shown => (Some(step), f64::from(t)),
            Position::Transition { .. } | Position::Step { .. } | Position::End => return None,
        };
        let mut end = None;
        for (clock, piece) in self.ruled(place) {
            let of = match piece.kind {
                PieceKind::Transition => None,
                PieceKind::Run | PieceKind::Wait | PieceKind::Rest => Some(piece.step),
                PieceKind::Pad => continue,
            };
            if of != into {
                continue;
            }
            let past = (t - piece.from).max(0.0);
            if past <= piece.length {
                return Some(clock + past);
            }
            // A time past the step's own stands where the step ends.
            end = Some(clock + piece.length);
        }
        end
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
            PieceKind::Transition => self.entering(place, t),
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

    /// Where `ms` more of played time lead from the position `at` of the part at `place`, back for
    /// a time under 0, with the place the show then stands at and whether it stopped there: at a
    /// click it waits for, or at an end of the axis. The slides the show passes over are left out.
    /// `None` when `at` is not a position of that part.
    #[must_use]
    pub fn passed(&self, place: usize, at: &Position, ms: i64) -> Option<(usize, Position, bool)> {
        let mut segment = self.segments.get(place)?;
        let (mut place, mut ms) = (place, ms as f64);
        let mut spot = match *at {
            Position::Transition { slide, t, .. } if slide == segment.slide => Spot::Into(t.into()),
            Position::Step { slide, step, t, .. } if slide == segment.slide => {
                Spot::At(step, t.into())
            }
            Position::Transition { .. } | Position::Step { .. } | Position::End => return None,
        };
        loop {
            // The transition first: it plays before the slide's steps.
            if let Spot::Into(t) = spot {
                let to = t + ms;
                let length = segment.entered();
                if to >= length {
                    (spot, ms) = (Spot::At(0, 0.0), to - length);
                } else if to >= 0.0 {
                    return Some((place, self.entering(place, to), false));
                } else {
                    let Some(before) = self.shown_before(place) else {
                        return Some((place, self.entering(place, 0.0), true));
                    };
                    segment = &self.segments[before];
                    if segment.leaves_on_click() {
                        return Some((place, self.entering(place, 0.0), true));
                    }
                    (place, ms) = (before, to);
                    spot = segment.settled();
                    continue;
                }
            }
            let Spot::At(step, t) = spot else {
                continue;
            };
            match segment.passed(step, t, ms) {
                Passed::To { step, t } => return Some((place, segment.position(step, t), false)),
                Passed::Stopped { step, t } => {
                    return Some((place, segment.position(step, t), true));
                }
                Passed::Left(left) if left < 0.0 => {
                    if segment.entered() > 0.0 {
                        (spot, ms) = (Spot::Into(segment.entered()), left);
                        continue;
                    }
                    let Some(before) = self.shown_before(place) else {
                        return Some((place, segment.position(0, 0.0), true));
                    };
                    if self.segments[before].leaves_on_click() {
                        return Some((place, segment.position(0, 0.0), true));
                    }
                    segment = &self.segments[before];
                    (place, spot, ms) = (before, segment.settled(), left);
                }
                Passed::Left(left) => {
                    let Some(after) = self.shown_after(place) else {
                        let last = segment.last_step();
                        let end = segment.position(last, segment.step_length(last));
                        return Some((place, end, true));
                    };
                    segment = &self.segments[after];
                    (place, spot, ms) = (after, segment.start(), left);
                }
            }
        }
    }

    /// The position the click takes the show to that it waits for at `at` of the part at `place`:
    /// the next step, or the next slide the show plays. `None` past the last slide.
    #[must_use]
    pub fn clicked(&self, place: usize, at: &Position) -> Option<(usize, Position)> {
        let segment = self.segments.get(place)?;
        let next = match *at {
            Position::Transition { .. } => 0,
            Position::Step { step, .. } => step + 1,
            Position::End => return None,
        };
        if next <= segment.last_step() {
            return Some((place, segment.position(next, 0.0)));
        }
        let after = self.shown_after(place)?;
        Some((after, self.start(after)))
    }

    /// The position the show stood at before the one that starts at `at` of the part at `place`:
    /// the end of the step before, or of the slide the show plays before. `None` at the start of
    /// the show.
    #[must_use]
    pub fn before(&self, place: usize, at: &Position) -> Option<(usize, Position)> {
        let segment = self.segments.get(place)?;
        let step = match *at {
            Position::Step { step, .. } => step.checked_sub(1),
            Position::Transition { .. } => None,
            Position::End => return None,
        };
        if let Some(step) = step {
            return Some((place, segment.position(step, segment.step_length(step))));
        }
        let before = self.shown_before(place)?;
        let segment = &self.segments[before];
        let last = segment.last_step();
        Some((before, segment.position(last, segment.step_length(last))))
    }

    /// The position the show enters the part at `place` at: the start of its transition, or of its
    /// first step.
    #[must_use]
    pub fn start(&self, place: usize) -> Position {
        let segment = &self.segments[place];
        match segment.start() {
            Spot::Into(t) => self.entering(place, t),
            Spot::At(step, t) => segment.position(step, t),
        }
    }

    fn shown_after(&self, place: usize) -> Option<usize> {
        let after = self.segments.get(place + 1..)?;
        Some(place + 1 + after.iter().position(|s| !s.hidden)?)
    }

    fn shown_before(&self, place: usize) -> Option<usize> {
        self.segments[..place].iter().rposition(|s| !s.hidden)
    }

    /// The position `t` ms into the transition of the part at `place`.
    fn entering(&self, place: usize, t: f64) -> Position {
        Position::Transition {
            slide: self.segments[place].slide,
            from: self
                .shown_before(place)
                .map(|before| self.segments[before].slide),
            t: whole(t),
        }
    }

    /// The part of slide `slide`, whose summary is `summary`; `last` for the last of the show.
    fn read(&self, summary: &SlideSummary, slide: usize, last: bool) -> Segment {
        let (scale, recorded) = (&self.scale, self.recorded);
        let after = summary.advance_after.filter(|_| self.timed);
        let mut out = Segment {
            slide,
            hidden: summary.hidden,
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
        let mut clicks = summary.recorded.iter().filter(|_| recorded).peekable();
        for step in 0..steps {
            let ending = step + 1 == steps;
            let holds = f64::from(summary.holds(step));
            let mut runs = f64::from(summary.reach(step));
            // A slide that leaves by itself leaves what plays without an end.
            if let Some(after) = after.filter(|_| ending) {
                runs = runs.min((f64::from(after) - shown).max(holds));
            }
            // How long the next step waits before it starts by itself.
            let follows = summary.follows(step).map(f64::from);
            let clicked = clicks
                .next_if(|at| {
                    let due = follows.map(|after| shown + runs + after);
                    !ending && due.is_none_or(|due| f64::from(**at) < due)
                })
                .map(|at| f64::from(*at));
            // A click recorded before the effects had ended cut them short.
            let run = clicked.map_or(runs, |at| runs.min((at - shown).max(0.0)));
            out.run(step, run, scale);
            out.settles = shown + holds.min(run);
            shown += run;
            if ending {
                break;
            }
            match (clicked, follows) {
                // A click that came while the effects still played was not waited for.
                (Some(at), _) if at <= shown => {}
                (Some(at), _) => {
                    out.push(PieceKind::Wait, step, at - shown, scale.width(at - shown));
                    shown = at;
                }
                (None, Some(after)) => {
                    out.rest(step, after, scale);
                    shown += after;
                }
                (None, None) => out.push(PieceKind::Wait, step, 0.0, scale.wait),
            }
        }
        let step = steps - 1;
        if let Some(rest) = after.map(|after| f64::from(after) - shown) {
            out.rest(step, rest, scale);
        }
        let drawn = out.width() - left;
        if !recorded && drawn < scale.slide {
            out.push(PieceKind::Pad, step, 0.0, scale.slide - drawn);
        }
        out.body = (left, out.width());
        if !last {
            if after.is_none() {
                out.push(PieceKind::Wait, step, 0.0, scale.wait);
            } else if !recorded {
                out.push(PieceKind::Pad, step, 0.0, scale.gap);
            }
        }
        out
    }
}

/// Where played time stands on a slide's part.
#[derive(Clone, Copy, Debug)]
enum Spot {
    /// This many ms into its transition.
    Into(f64),
    /// This many ms into this step.
    At(usize, f64),
}

impl Segment {
    /// How long the transition into it takes, in ms.
    fn entered(&self) -> f64 {
        let first = self.pieces.first();
        first.map_or(0.0, |p| match p.kind {
            PieceKind::Transition => p.length,
            _ => 0.0,
        })
    }

    /// Where the show enters it.
    fn start(&self) -> Spot {
        match self.entered() > 0.0 {
            true => Spot::Into(0.0),
            false => Spot::At(0, 0.0),
        }
    }

    /// Where the show leaves it.
    fn settled(&self) -> Spot {
        let last = self.last_step();
        Spot::At(last, self.step_length(last))
    }

    fn last_step(&self) -> usize {
        self.pieces.last().map_or(0, |p| p.step)
    }

    /// Whether the show waits for a click before it leaves it.
    fn leaves_on_click(&self) -> bool {
        self.waits(self.last_step())
    }

    /// The position `t` ms into step `step`.
    fn position(&self, step: usize, t: f64) -> Position {
        let first = self.timed(step).next();
        Position::Step {
            slide: self.slide,
            step,
            t: whole(t),
            shown: whole(first.map_or(0.0, |p| p.shown) + t),
        }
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
