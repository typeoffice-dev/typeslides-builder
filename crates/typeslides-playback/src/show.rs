//! The show's plan (`docs/design/playback.md`, 「슬라이드의 진행」): the order slides play in
//! from the deck's show settings (`p:showPr`), each slide's steps and transition, and where an
//! input (a click, back, a jump, time passing) moves the show. Nothing here reads a clock: time
//! comes in as [`Input::Elapsed`].

use std::collections::BTreeSet;

use typecore_draw::Jump;
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typeslides_model::deck::{Deck, SLIDE_RELATIONSHIP, Slide, TAGS_RELATIONSHIP};
use typeslides_model::schema::p;
use typeslides_render::CUSTOM_SHOW;

use crate::clock::{CallPlace, MediaCall, TimedCall};
use crate::input::{Fired, TriggerEvent};
use crate::laser::time_offset;
use crate::settings::ShowSetup;
use crate::sound::sound_length;
use crate::state::TriggerAt;
use crate::targets::{holds, shape_text};
use crate::timeline::{self, Unplayed};
use crate::transition::Transition;
use crate::{NextChange, SlideTimeline, ms};

/// How the show runs (`p:present`, `p:browse`, `p:kiosk`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowKind {
    /// A speaker runs it: clicks move it.
    Present,
    /// Read in a window.
    Browse,
    /// Runs by itself and loops; clicks do not move it, and after `restart` ms without input
    /// it starts again from the first slide.
    Kiosk { restart: Option<u32> },
}

/// What the plan keeps of one slide.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideSummary {
    /// The slide's key.
    pub key: String,
    /// When each step settles, from its start; `None` for one that plays until ended.
    pub step_ends: Vec<Option<u32>>,
    /// The transition into the slide.
    pub transition: Option<Transition>,
    /// Whether a click moves past the slide's last step (`advClick`).
    pub advance_on_click: bool,
    /// How long after its transition the slide moves on by itself (`advTm`).
    pub advance_after: Option<u32>,
    /// Whether the show skips it (`p:sld@show="0"`).
    pub hidden: bool,
    /// Each trigger sequence's shape (`p:spTgt@spid`) and how many clicks it plays.
    pub triggers: Vec<(String, usize)>,
    /// The event each trigger sequence starts on, sequence for sequence with `triggers`.
    pub trigger_events: Vec<TriggerEvent>,
    /// When each click of each trigger sequence settles, from its start, sequence for sequence
    /// with `triggers`; `None` for a click that plays until ended.
    pub trigger_click_ends: Vec<Vec<Option<u32>>>,
    /// When each click was recorded (the slide's event list, else its `TIMING` tag), in ms after
    /// its transition ended: the `k`th time starts click step `k + 1` when the show uses timings.
    /// A record past the slide's last click step is not played.
    pub recorded: Vec<u32>,
    /// The recorded clicks on trigger shapes (`p14:triggerEvt type="onClick"` of the slide's event
    /// list): when, in ms after its transition ended, and on which shape (`p:cNvPr@id`), in time
    /// order. Each starts that shape's trigger sequence at its time when the show uses timings.
    pub recorded_triggers: Vec<(u32, String)>,
    /// The recorded media events of the slide's event list (`p14:playEvt`, `p14:pauseEvt`,
    /// `p14:resumeEvt`, `p14:stopEvt`, `p14:seekEvt`) as media calls, each placed in the click
    /// step the recorded clicks have started by its time and timed from that step's start.
    pub recorded_media: Vec<TimedCall>,
    /// What of the slide's show the plan reads and does not play.
    pub unplayed: Vec<Unplayed>,
}

impl SlideSummary {
    /// The summary of the slide at `index` of `deck`.
    #[must_use]
    pub fn of(deck: &Deck, index: usize) -> Option<Self> {
        let slide = deck.slides.get(index)?;
        // The steps' ends do not depend on colours: the palette is not read.
        let mut read = timeline::read(
            slide.slide.timing.as_deref(),
            &mut |spid| shape_text(deck, index, spid),
            None,
        );
        timeline::hold_for_sounds(&mut read, &|rel| sound_length(deck, index, rel));
        let t = slide.slide.transition.as_deref();
        let (mut recorded, mut unplayed) = match recorded_clicks(deck, slide) {
            Ok(times) => (times, Vec::new()),
            Err(what) => (Vec::new(), vec![Unplayed { target: None, what }]),
        };
        let mut recorded_triggers = Vec::new();
        let mut media = Vec::new();
        if let Some(Recorded {
            clicks,
            triggers,
            media: calls,
            unplayed: left,
        }) = event_clicks(slide)
        {
            unplayed.extend(left);
            recorded_triggers = triggers;
            media = calls;
            if !clicks.is_empty() {
                if !recorded.is_empty() {
                    unplayed.push(Unplayed {
                        target: None,
                        what: "a slide recording its clicks both in an event list and in a TIMING \
                               tag: the event list's are played",
                    });
                }
                recorded = clicks;
            }
        }
        Some(Self {
            key: slide.key.clone(),
            step_ends: read.steps.iter().map(|s| s.end.map(ms)).collect(),
            transition: Transition::of(t, &slide.key),
            advance_on_click: t.and_then(|t| t.adv_click).unwrap_or(true),
            advance_after: t
                .and_then(|t| t.adv_tm.as_deref())
                .and_then(|a| a.trim().parse::<u32>().ok()),
            hidden: slide.slide.show == Some(false),
            triggers: read
                .triggers
                .iter()
                .map(|t| (t.shape.clone(), t.clicks.len()))
                .collect(),
            trigger_events: read.triggers.iter().map(|t| t.event.clone()).collect(),
            trigger_click_ends: read
                .triggers
                .iter()
                .map(|t| t.clicks.iter().map(|c| c.end.map(ms)).collect())
                .collect(),
            // A click recorded past the slide's last click step starts nothing, so its media
            // events stay in the last step.
            recorded_media: placed(
                &media,
                &recorded[..recorded.len().min(read.steps.len().saturating_sub(1))],
            ),
            recorded,
            recorded_triggers,
            unplayed,
        })
    }

    /// When the click that ends `step` was recorded, if it was and the show uses timings.
    fn recorded_after(&self, step: usize, use_timings: bool) -> Option<u32> {
        if !use_timings || step + 1 >= self.steps() {
            return None;
        }
        self.recorded.get(step).copied()
    }

    fn steps(&self) -> usize {
        self.step_ends.len().max(1)
    }

    fn settles(&self, step: usize) -> u32 {
        self.step_ends.get(step).copied().flatten().unwrap_or(0)
    }
}

/// A place in the show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Position {
    /// Slide `slide` (its index in the deck) at step `step`, `t` ms into it, `shown` ms after
    /// its transition ended.
    Step {
        slide: usize,
        step: usize,
        t: u32,
        shown: u32,
    },
    /// The transition into slide `slide`, `t` ms in, from the slide the show left (`None`
    /// when it came from no slide).
    Transition {
        slide: usize,
        from: Option<usize>,
        t: u32,
    },
    /// After the last slide.
    End,
}

/// What moves the show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The next step or slide.
    Click,
    /// Undo the last click.
    Back,
    /// The slide at this index of the deck.
    Go(usize),
    /// A link's move.
    Jump(Jump),
    /// Time passed, in ms.
    Elapsed(u32),
}

/// Where a click, back or time passing takes the show from a slide: a place on that slide, or
/// off it forward or back, where the order the show follows says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    /// A place on the slide the show stands on, or the show's end.
    Within(Position),
    /// Off the slide to the one after it in the order.
    Leave(usize),
    /// Off the slide to the one before it in the order; the place the show's own order gives.
    Back(usize, Position),
}

/// The deck's show: its order, its settings and each slide's summary.
#[derive(Clone, Debug, PartialEq)]
pub struct ShowPlan {
    slides: Vec<SlideSummary>,
    order: Vec<usize>,
    /// Whether `order` lists a slide more than once.
    repeats: bool,
    looping: bool,
    use_timings: bool,
    animations: bool,
    kind: ShowKind,
    /// Each custom show's `id` and the slides it plays, by deck index, hidden ones left out
    /// unless `hidden_shown`.
    custom_shows: Vec<(u32, Vec<usize>)>,
    /// Whether the show plays the hidden slides too, in their places.
    hidden_shown: bool,
    /// Whether the show leaves the recorded times aside whatever `useTimings` says: a
    /// rehearsal records them anew.
    timings_ignored: bool,
    /// The hidden slides the show has stood on (a jump to one): stepping back passes through
    /// them as through the slides it plays, stepping on does not (PowerPoint 16.114).
    seen: Vec<usize>,
    /// What the settings and the custom shows were read from, so an edit to them alone is
    /// told from the deck ([`ShowPlan::settings_differ`]).
    read: SettingsRead,
}

impl ShowPlan {
    /// The show of `deck`: every slide's summary read once.
    #[must_use]
    pub fn new(deck: &Deck) -> Self {
        let slides: Vec<SlideSummary> = (0..deck.slides.len())
            .filter_map(|i| SlideSummary::of(deck, i))
            .collect();
        let mut plan = Self {
            slides,
            order: Vec::new(),
            repeats: false,
            looping: false,
            use_timings: true,
            animations: true,
            kind: ShowKind::Present,
            custom_shows: Vec::new(),
            hidden_shown: false,
            timings_ignored: false,
            seen: Vec::new(),
            read: SettingsRead::default(),
        };
        plan.update_settings(deck);
        plan
    }

    /// The show settings (`p:showPr`) and the custom shows (`p:custShowLst`) read again after
    /// an edit to them: the slides' summaries are kept.
    pub fn update_settings(&mut self, deck: &Deck) {
        let show = deck
            .presentation_properties
            .as_ref()
            .and_then(|p| p.show_pr.as_deref());
        let setup = ShowSetup::of(deck);
        self.kind = setup.kind;
        self.order = order(deck, show, &self.slides, self.hidden_shown);
        let mut seen = BTreeSet::new();
        self.repeats = !self.order.iter().all(|s| seen.insert(*s));
        self.looping = setup.looping || matches!(self.kind, ShowKind::Kiosk { .. });
        self.use_timings = setup.use_timings && !self.timings_ignored;
        self.animations = setup.animations;
        self.custom_shows = custom_shows(deck, &self.slides, self.hidden_shown);
        self.read = SettingsRead::of(deck);
    }

    /// Whether the show settings or the custom shows of `deck` differ from those the plan
    /// read: an edit to them marks no slide, so the plan reads them again
    /// ([`ShowPlan::update_settings`]) when this answers yes. Compares the show settings, the
    /// custom show list and the presentation's slide relationships the custom shows name
    /// their slides by.
    #[must_use]
    pub fn settings_differ(&self, deck: &Deck) -> bool {
        !self.read.same_as(deck)
    }

    /// Plays the hidden slides too, in their places (`shown`), or leaves them out as
    /// `p:sld@show="0"` asks; the order is read again from `deck`.
    pub fn set_hidden_shown(&mut self, deck: &Deck, shown: bool) {
        if self.hidden_shown != shown {
            self.hidden_shown = shown;
            self.update_settings(deck);
        }
    }

    /// Leaves the slides' recorded times (`advTm` and the recorded clicks) aside, or follows
    /// them again as the show settings say: 「예행 연습」 plays on clicks alone and ignores the
    /// times the deck holds (PowerPoint 16.114, measured).
    pub fn set_timings_ignored(&mut self, deck: &Deck, ignored: bool) {
        if self.timings_ignored != ignored {
            self.timings_ignored = ignored;
            self.update_settings(deck);
        }
    }

    /// Whether the show moves on the slides' recorded times (`advTm` and the recorded clicks)
    /// and plays what was recorded with them: the show settings use them (`useTimings`) and
    /// nothing set them aside ([`ShowPlan::set_timings_ignored`]).
    #[must_use]
    pub fn uses_timings(&self) -> bool {
        self.use_timings
    }

    /// Notes that the show stands on slide `slide`: a hidden one it reached by a jump is one
    /// the show steps back through from then on.
    pub fn mark_seen(&mut self, slide: usize) {
        let hidden = self.slides.get(slide).is_some_and(|s| s.hidden);
        if hidden && !self.seen.contains(&slide) && !self.order.contains(&slide) {
            self.seen.push(slide);
        }
    }

    /// Whether the show plays the hidden slides too.
    #[must_use]
    pub fn hidden_shown(&self) -> bool {
        self.hidden_shown
    }

    /// The summary of the slide at `index` read again after an edit to it: the other slides'
    /// summaries are kept.
    pub fn update(&mut self, deck: &Deck, index: usize) {
        if let (Some(slot), Some(summary)) =
            (self.slides.get_mut(index), SlideSummary::of(deck, index))
        {
            let hidden_changed = slot.hidden != summary.hidden;
            *slot = summary;
            if hidden_changed {
                let show = deck
                    .presentation_properties
                    .as_ref()
                    .and_then(|p| p.show_pr.as_deref());
                self.order = order(deck, show, &self.slides, self.hidden_shown);
                self.custom_shows = custom_shows(deck, &self.slides, self.hidden_shown);
            }
        }
    }

    /// The slides the show plays, by deck index, in order.
    #[must_use]
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    #[must_use]
    pub fn kind(&self) -> ShowKind {
        self.kind
    }

    /// The slides custom show `id` plays, by deck index, in order; `None` for a show the deck
    /// does not hold.
    #[must_use]
    pub fn custom_show(&self, id: u32) -> Option<&[usize]> {
        self.custom_shows
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, slides)| slides.as_slice())
    }

    /// The summary of the slide at `index` of the deck.
    #[must_use]
    pub fn slide(&self, index: usize) -> Option<&SlideSummary> {
        self.slides.get(index)
    }

    /// Whether the show plays effects and transitions (`showAnimation`); without, each step is
    /// drawn at its end.
    #[must_use]
    pub fn animations(&self) -> bool {
        self.animations
    }

    /// Whether the show starts again after its last slide.
    pub(crate) fn looping(&self) -> bool {
        self.looping
    }

    /// Whether the show's order lists a slide more than once.
    pub(crate) fn repeats(&self) -> bool {
        self.repeats
    }

    /// Where the show starts.
    #[must_use]
    pub fn start(&self) -> Position {
        match self.order.first() {
            Some(&first) => self.enter(first, None),
            None => Position::End,
        }
    }

    /// The show entering slide `slide` from `from`: its transition, or its first step. A show
    /// that starts, or comes from its end screen, enters by the transition too, from black, as
    /// PowerPoint 16.114's movie of a deck plays its first slide's transition.
    fn enter(&self, slide: usize, from: Option<usize>) -> Position {
        let has = self.slides.get(slide).and_then(|s| s.transition).is_some();
        if has && self.animations {
            Position::Transition { slide, from, t: 0 }
        } else {
            Position::Step {
                slide,
                step: 0,
                t: 0,
                shown: 0,
            }
        }
    }

    /// The slide after `slide` in the order; `None` past the end (unless the show loops).
    fn after(&self, slide: usize) -> Option<usize> {
        let at = self.order.iter().position(|&s| s == slide);
        match at {
            Some(i) if i + 1 < self.order.len() => Some(self.order[i + 1]),
            Some(_) if self.looping => self.order.first().copied(),
            Some(_) => None,
            // A slide outside the order (a hidden one jumped to): the next one in the deck that
            // the order holds.
            None => self.order.iter().copied().find(|&s| s > slide),
        }
    }

    fn before(&self, slide: usize) -> Option<usize> {
        // A hidden slide the show stood on comes back when stepping back past it.
        let seen = |after: usize| {
            self.seen
                .iter()
                .copied()
                .filter(|&s| s > after && s < slide)
                .max()
        };
        let Some(at) = self.order.iter().position(|&s| s == slide) else {
            // A slide outside the order (a hidden one jumped to): the one before it in the
            // deck that the order holds, or a hidden one seen between them.
            let held = self.order.iter().rev().copied().find(|&s| s < slide);
            return seen(held.unwrap_or(0))
                .or(held)
                .or_else(|| self.seen.iter().copied().filter(|&s| s < slide).max());
        };
        let passed = match at {
            0 => self.seen.iter().copied().filter(|&s| s < slide).max(),
            _ => seen(self.order[at - 1]),
        };
        if passed.is_some() {
            return passed;
        }
        if at > 0 {
            Some(self.order[at - 1])
        } else if self.looping {
            self.order.last().copied()
        } else {
            None
        }
    }

    /// The last step of `slide` at its end.
    fn last_of(&self, slide: usize) -> Position {
        let s = self.slides.get(slide);
        let step = s.map_or(0, |s| s.steps() - 1);
        Position::Step {
            slide,
            step,
            t: s.map_or(0, |s| s.settles(step)),
            shown: 0,
        }
    }

    pub(crate) fn leave(&self, slide: usize) -> Position {
        match self.after(slide) {
            Some(next) => self.enter(next, Some(slide)),
            None => Position::End,
        }
    }

    /// Where `input` moves the show from `at`.
    #[must_use]
    pub fn next(&self, at: &Position, input: Input) -> Position {
        match input {
            Input::Elapsed(_) | Input::Click | Input::Back => match self.moved(at, input) {
                Move::Within(to) | Move::Back(_, to) => to,
                Move::Leave(slide) => self.leave(slide),
            },
            Input::Go(index) => {
                if index >= self.slides.len() {
                    return at.clone();
                }
                let from = match at {
                    Position::Step { slide, .. } | Position::Transition { slide, .. } => {
                        Some(*slide)
                    }
                    Position::End => None,
                };
                self.enter(index, from)
            }
            Input::Jump(jump) => {
                let current = match at {
                    Position::Step { slide, .. } | Position::Transition { slide, .. } => {
                        Some(*slide)
                    }
                    Position::End => None,
                };
                let target = match jump {
                    Jump::Part(n) => Some(n.get() as usize - 1),
                    Jump::Next => return current.map_or(Position::End, |c| self.leave(c)),
                    Jump::Previous => current.and_then(|c| self.before(c)),
                    Jump::First => self.order.first().copied(),
                    Jump::Last => self.order.last().copied(),
                    Jump::End => return Position::End,
                    // Without a route there is no slide viewed before
                    // ([`ShowPlan::next_routed`] keeps one).
                    Jump::LastViewed => None,
                    Jump::Product {
                        kind: CUSTOM_SHOW,
                        id,
                        ..
                    } => self.custom_show(id).and_then(|s| s.first().copied()),
                    // A move of another product's kind is not the show's.
                    Jump::Product { .. } => None,
                };
                match target {
                    Some(t) => self.next(at, Input::Go(t)),
                    None => at.clone(),
                }
            }
        }
    }

    /// Where a click, back or `Elapsed` input takes the show from `at`: a place on the slide, or
    /// off it, which [`ShowPlan::next`] follows by the order and a route by its own list.
    pub(crate) fn moved(&self, at: &Position, input: Input) -> Move {
        match input {
            Input::Elapsed(dt) => self.elapse(at, dt),
            Input::Click => {
                if matches!(self.kind, ShowKind::Kiosk { .. }) {
                    return Move::Within(at.clone());
                }
                match *at {
                    Position::Transition { slide, .. } => Move::Within(Position::Step {
                        slide,
                        step: 0,
                        t: 0,
                        shown: 0,
                    }),
                    Position::Step {
                        slide, step, shown, ..
                    } => {
                        let Some(s) = self.slides.get(slide) else {
                            return Move::Within(Position::End);
                        };
                        if step + 1 < s.steps() {
                            Move::Within(Position::Step {
                                slide,
                                step: step + 1,
                                t: 0,
                                shown,
                            })
                        } else if s.advance_on_click {
                            Move::Leave(slide)
                        } else {
                            Move::Within(at.clone())
                        }
                    }
                    Position::End => Move::Within(Position::End),
                }
            }
            Input::Back => match *at {
                Position::Transition {
                    slide,
                    from: Some(from),
                    ..
                } => Move::Back(slide, self.last_of(from)),
                Position::Transition {
                    slide, from: None, ..
                } => Move::Within(self.last_of(slide)),
                Position::Step {
                    slide, step, shown, ..
                } if step > 0 => Move::Within(Position::Step {
                    slide,
                    step: step - 1,
                    t: self.slides.get(slide).map_or(0, |s| s.settles(step - 1)),
                    shown,
                }),
                Position::Step { slide, .. } => Move::Back(
                    slide,
                    match self.before(slide) {
                        Some(previous) => self.last_of(previous),
                        None => at.clone(),
                    },
                ),
                Position::End => Move::Within(match self.order.last() {
                    Some(&last) => self.last_of(last),
                    None => Position::End,
                }),
            },
            Input::Go(_) | Input::Jump(_) => Move::Within(self.next(at, input)),
        }
    }

    fn elapse(&self, at: &Position, dt: u32) -> Move {
        match *at {
            Position::Transition { slide, from, t } => {
                let duration = self
                    .slides
                    .get(slide)
                    .and_then(|s| s.transition)
                    .map_or(0, |t| t.duration);
                let t = t.saturating_add(dt);
                if t < duration {
                    return Move::Within(Position::Transition { slide, from, t });
                }
                let over = t - duration;
                self.elapse(
                    &Position::Step {
                        slide,
                        step: 0,
                        t: 0,
                        shown: 0,
                    },
                    over,
                )
            }
            Position::Step {
                slide,
                step,
                t,
                shown,
            } => {
                let (mut step, mut t, shown) =
                    (step, t.saturating_add(dt), shown.saturating_add(dt));
                let Some(s) = self.slides.get(slide) else {
                    return Move::Within(Position::End);
                };
                // Each recorded click reached starts its step at its time, as a click would.
                while let Some(at) = s.recorded_after(step, self.use_timings) {
                    if shown < at {
                        break;
                    }
                    step += 1;
                    t = shown - at;
                }
                let moved = Position::Step {
                    slide,
                    step,
                    t,
                    shown,
                };
                let last = step + 1 >= s.steps();
                let settled = !self.animations || t >= s.settles(step);
                match s.advance_after {
                    Some(after) if self.use_timings && last && settled && shown >= after => {
                        Move::Leave(slide)
                    }
                    _ => Move::Within(moved),
                }
            }
            Position::End => Move::Within(Position::End),
        }
    }

    /// When the show next changes after `at` with `timeline` the shown slide's: a viewer draws
    /// again only then.
    #[must_use]
    pub fn wake(&self, at: &Position, timeline: &SlideTimeline) -> NextChange {
        match *at {
            Position::Transition { .. } => NextChange::Moving,
            Position::End => NextChange::Settled,
            Position::Step {
                slide,
                step,
                t,
                shown,
            } => {
                let own = if self.animations {
                    timeline.next_change(&crate::At::step(step, t))
                } else {
                    NextChange::Settled
                };
                if own == NextChange::Moving {
                    return NextChange::Moving;
                }
                let Some(s) = self.slides.get(slide) else {
                    return own;
                };
                // A recorded click on a trigger shape still to come wakes the show at its time.
                let own = match s
                    .recorded_triggers
                    .iter()
                    .find(|(at, _)| self.use_timings && *at > shown)
                {
                    Some((at, _)) => {
                        let click = t.saturating_add(at - shown);
                        match own {
                            NextChange::At(a) => NextChange::At(a.min(click)),
                            NextChange::Settled => NextChange::At(click),
                            NextChange::Moving => NextChange::Moving,
                        }
                    }
                    None => own,
                };
                if let Some(at) = s.recorded_after(step, self.use_timings) {
                    let click = t.saturating_add(at.saturating_sub(shown));
                    return match own {
                        NextChange::At(a) => NextChange::At(a.min(click)),
                        _ => NextChange::At(click),
                    };
                }
                let advance = match s.advance_after {
                    Some(after) if self.use_timings && step + 1 >= s.steps() => {
                        let settles = if self.animations { s.settles(step) } else { 0 };
                        // The time into the step at which both the slide's time is up and the
                        // step has settled.
                        Some(settles.max(t.saturating_add(after.saturating_sub(shown))))
                    }
                    _ => None,
                };
                match (own, advance) {
                    (NextChange::At(a), Some(b)) => NextChange::At(a.min(b)),
                    (NextChange::At(a), None) => NextChange::At(a),
                    (_, Some(b)) => NextChange::At(b),
                    (other, None) => other,
                }
            }
        }
    }

    /// The recorded media events of slide `slide` as media calls of its click steps; none when the
    /// show leaves the recorded times aside.
    #[must_use]
    pub fn recorded_media(&self, slide: usize) -> &[TimedCall] {
        match (self.use_timings, self.slides.get(slide)) {
            (true, Some(s)) => &s.recorded_media,
            _ => &[],
        }
    }

    /// The recorded clicks on trigger shapes of slide `slide` whose time falls after `from` and no
    /// later than `to` ms after its transition ended, as clicks ([`Fired::click`]) with their
    /// times; none when the show leaves the recorded times aside.
    #[must_use]
    pub fn recorded_triggers(&self, slide: usize, from: u32, to: u32) -> Vec<(u32, Fired)> {
        if !self.use_timings {
            return Vec::new();
        }
        self.slides.get(slide).map_or_else(Vec::new, |s| {
            s.recorded_triggers
                .iter()
                .filter(|(at, _)| *at > from && *at <= to)
                .map(|(at, spid)| (*at, Fired::click(spid)))
                .collect()
        })
    }

    /// The trigger sequences played on slide `slide` after a click on the shape `spid`, those
    /// played before being `played` ([`ShowPlan::fire`] with a click).
    #[must_use]
    pub fn click_shape(
        &self,
        slide: usize,
        played: &[TriggerAt],
        spid: &str,
    ) -> Option<Vec<TriggerAt>> {
        self.started(slide, played, &Fired::click(spid))
    }

    /// The trigger sequences played on slide `slide` after the input `fired`, those played
    /// before being `played`: the input starts the sequence waiting for that event on that
    /// shape, or its next step when it has started, the step playing then ending at once; on its
    /// last step it ends that step at once if it still plays, and leaves it otherwise. `Ok(None)` when no trigger sequence of the slide waits for it, and the input is the
    /// show's own (a click moves the show on; a pointer event does nothing). The sequences a slide
    /// played end when the show leaves it.
    ///
    /// A media event (`onMediaBookmark`, `onStopAudio`) comes from the media clock
    /// ([`crate::MediaClock::advance`]).
    #[must_use]
    pub fn fire(
        &self,
        slide: usize,
        played: &[TriggerAt],
        fired: &Fired,
    ) -> Option<Vec<TriggerAt>> {
        self.started(slide, played, fired)
    }

    fn started(&self, slide: usize, played: &[TriggerAt], fired: &Fired) -> Option<Vec<TriggerAt>> {
        let summary = self.slides.get(slide)?;
        let sequence = summary
            .triggers
            .iter()
            .zip(&summary.trigger_events)
            .position(|((shape, _), event)| *shape == fired.spid && *event == fired.event)?;
        let clicks = summary.triggers[sequence].1;
        let mut out: Vec<TriggerAt> = played.to_vec();
        let click = match out.iter().position(|t| t.sequence == sequence) {
            Some(at) => {
                let next = out[at].click + 1;
                if next >= clicks {
                    // PowerPoint 16.114 ended a trigger's last click still playing when its shape
                    // was clicked again, and played nothing more (testing/vrt/cases/playback-triggers,
                    // trigger-again-last).
                    let end = summary
                        .trigger_click_ends
                        .get(sequence)
                        .and_then(|c| c.get(out[at].click))
                        .copied()
                        .flatten();
                    if let Some(end) = end {
                        out[at].t = out[at].t.max(end);
                    }
                    return Some(out);
                }
                out.remove(at);
                next
            }
            None => 0,
        };
        if clicks == 0 {
            return Some(out);
        }
        // The sequence started last goes last: its values win over the earlier ones'.
        out.push(TriggerAt {
            sequence,
            click,
            t: 0,
        });
        Some(out)
    }

    /// `played` after `dt` ms.
    #[must_use]
    pub fn elapse_triggers(played: &[TriggerAt], dt: u32) -> Vec<TriggerAt> {
        played
            .iter()
            .map(|t| TriggerAt {
                t: t.t.saturating_add(dt),
                ..t.clone()
            })
            .collect()
    }

    /// How long a kiosk show waits for input before it starts again; `None` for other shows.
    #[must_use]
    pub fn restart_after(&self) -> Option<u32> {
        match self.kind {
            ShowKind::Kiosk { restart } => restart,
            _ => None,
        }
    }
}

/// The tag a recording keeps a slide's click times in (`docs/design/playback.md`,
/// 「기록한 클릭 시간」).
const TIMING_TAG: &str = "TIMING";

/// The click times the slide's `TIMING` tag records, in ms after its transition ended; none
/// when it holds no such tag, and the reason when its value is not a list of seconds.
fn recorded_clicks(deck: &Deck, slide: &Slide) -> Result<Vec<u32>, &'static str> {
    let Some(r_id) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.cust_data_lst.as_deref())
        .and_then(|l| l.tags.as_deref())
        .and_then(|t| t.r_id.as_deref())
    else {
        return Ok(Vec::new());
    };
    let tags = slide
        .rels
        .iter()
        .find(|r| r.id == r_id && r.kind == TAGS_RELATIONSHIP)
        .and_then(|r| match r.target {
            RelTarget::Product(ProductTarget::Part(i)) => deck.tags.get(i),
            _ => None,
        });
    let Some(value) = tags.and_then(|l| {
        l.tag
            .iter()
            .find(|t| t.name.as_deref() == Some(TIMING_TAG))
            .and_then(|t| t.val.as_deref())
    }) else {
        return Ok(Vec::new());
    };
    timing_tag(value).ok_or("a TIMING tag whose value is not a list of seconds")
}

/// What a slide's recorded event list holds that the plan plays.
struct Recorded {
    /// The next-click times, in ms after the transition ended, in time order.
    clicks: Vec<u32>,
    /// The clicks on trigger shapes: time and `p:cNvPr@id`, in time order.
    triggers: Vec<(u32, String)>,
    /// The media events: time, the media object's `p:cNvPr@id` and the call, in time order.
    media: Vec<(u32, String, MediaCall)>,
    unplayed: Vec<Unplayed>,
}

/// The recorded media events `media` as media calls of the click steps the recorded clicks
/// `clicks` start: an event at `t` falls in the step of the last click recorded at or before
/// `t`, timed from that click.
fn placed(media: &[(u32, String, MediaCall)], clicks: &[u32]) -> Vec<TimedCall> {
    media
        .iter()
        .map(|(at, spid, call)| {
            let step = clicks.iter().filter(|c| **c <= *at).count();
            let from = if step == 0 { 0 } else { clicks[step - 1] };
            TimedCall {
                place: CallPlace::Step(step),
                at: f64::from(at - from),
                spid: spid.clone(),
                call: *call,
                length: None,
            }
        })
        .collect()
}

/// What a slide's recorded event list (`p14:showEvtLst` in its extension list, [MS-PPTX]
/// 2.3.3.16, 2.3.3.31) holds, times in ms after its transition ended, with what of the list the
/// plan does not play; `None` for a slide without one. A record of the next click
/// (`p14:triggerEvt type="onNext"`) starts the next click step at its time, as PowerPoint 16.114's
/// movie replayed one (`testing/powerpoint-probes/narration`); the movie left out one whose `objId`
/// names nothing on the slide (`testing/powerpoint-probes/time-dials`). A click on a shape
/// (`type="onClick"`, its `objId`) starts that shape's trigger sequence at its time, as the movie
/// replayed one 1 s into a slide (`testing/powerpoint-probes/recorded-triggers`), and a media
/// record calls its object at its time; a null record marks a time and starts nothing. A
/// previous-slide record is reported.
fn event_clicks(slide: &Slide) -> Option<Recorded> {
    use typeslides_model::schema::p14::ShowEventRecordListChoiceChoice as E;
    let list = slide
        .slide
        .ext_lst
        .as_deref()?
        .ext
        .iter()
        .find_map(|e| e.show_evt_lst.as_deref())?;
    let tree = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref());
    let mut clicks = Vec::new();
    let mut triggers = Vec::new();
    let mut media = Vec::new();
    let mut unplayed = Vec::new();
    let mut report = |what: &'static str| {
        let u = Unplayed { target: None, what };
        if !unplayed.contains(&u) {
            unplayed.push(u);
        }
    };
    for record in &list.choice {
        match record {
            E::TriggerEvt(t) => {
                let at = t.time.as_deref().and_then(time_offset);
                match (&t.type_, at, t.obj_id) {
                    (Some(p::TLTriggerEvent::OnNext), Some(at), Some(id)) => {
                        if tree.is_some_and(|tree| holds(tree, id)) {
                            clicks.push(ms_of(at));
                        }
                    }
                    (Some(p::TLTriggerEvent::OnClick), Some(at), Some(id)) => {
                        triggers.push((ms_of(at), id.to_string()));
                    }
                    (Some(p::TLTriggerEvent::OnNext | p::TLTriggerEvent::OnClick), ..) => {
                        report("a recorded click whose time or shape does not read");
                    }
                    _ => report("a recorded event other than a click (the previous slide)"),
                }
            }
            E::NullEvt(_) => {}
            E::PlayEvt(r) | E::StopEvt(r) | E::PauseEvt(r) | E::ResumeEvt(r) => {
                let call = match record {
                    E::PlayEvt(_) => MediaCall::PlayFrom(0.0),
                    E::StopEvt(_) => MediaCall::Stop,
                    E::PauseEvt(_) => MediaCall::Pause,
                    _ => MediaCall::Resume,
                };
                match (r.time.as_deref().and_then(time_offset), r.obj_id) {
                    (Some(at), Some(id)) => media.push((ms_of(at), id.to_string(), call)),
                    _ => report("a recorded media event whose time or object does not read"),
                }
            }
            E::SeekEvt(r) => {
                let to = r.seek.as_deref().and_then(time_offset);
                match (r.time.as_deref().and_then(time_offset), r.obj_id, to) {
                    (Some(at), Some(id), Some(to)) => {
                        media.push((ms_of(at), id.to_string(), MediaCall::Seek(to)));
                    }
                    _ => report("a recorded media event whose time or object does not read"),
                }
            }
        }
    }
    clicks.sort_unstable();
    triggers.sort_by_key(|(at, _)| *at);
    media.sort_by_key(|(at, _, _)| *at);
    Some(Recorded {
        clicks,
        triggers,
        media,
        unplayed,
    })
}

/// A recorded time in whole ms, within `u32`.
fn ms_of(at: f64) -> u32 {
    at.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The click times a `TIMING` value (`|3.1|3`: seconds since the slide's start, then since the
/// click before) records, in ms since the slide's start; `None` when it is not that form.
pub(crate) fn timing_tag(value: &str) -> Option<Vec<u32>> {
    let mut cells = value.split('|');
    if !cells.next()?.is_empty() {
        return None;
    }
    let mut at = 0u32;
    cells
        .map(|cell| {
            at = at.checked_add(seconds_ms(cell.trim())?)?;
            Some(at)
        })
        .collect()
}

/// A decimal count of seconds in ms, rounded half up at the fourth decimal.
fn seconds_ms(cell: &str) -> Option<u32> {
    let (whole, fraction) = cell.split_once('.').unwrap_or((cell, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(fraction) {
        return None;
    }
    let whole: u32 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let mut ms = 0u32;
    let mut scale = 100u32;
    for b in fraction.bytes().take(3) {
        ms += u32::from(b - b'0') * scale;
        scale /= 10;
    }
    if fraction.as_bytes().get(3).is_some_and(|&b| b >= b'5') {
        ms += 1;
    }
    whole.checked_mul(1000)?.checked_add(ms)
}

/// The slides the show plays: the range or custom show `p:showPr` names, else every slide,
/// leaving out hidden ones unless `hidden_shown`.
fn order(
    deck: &Deck,
    show: Option<&p::ShowProperties>,
    slides: &[SlideSummary],
    hidden_shown: bool,
) -> Vec<usize> {
    let all: Vec<usize> = (0..slides.len()).collect();
    let chosen = match show.and_then(|s| s.choice_2.as_ref()) {
        Some(p::ShowPropertiesChoice2Choice::SldRg(r)) => {
            let first = r.st.unwrap_or(1).max(1) as usize;
            let last = r.end.unwrap_or(slides.len() as i64).max(0) as usize;
            all.iter()
                .copied()
                .filter(|&i| i + 1 >= first && i < last)
                .collect()
        }
        Some(p::ShowPropertiesChoice2Choice::CustShow(c)) => {
            custom_show(deck, c.id).map_or(all, |(_, s)| s)
        }
        Some(p::ShowPropertiesChoice2Choice::SldAll(_)) | None => all,
    };
    chosen
        .into_iter()
        .filter(|&i| slides.get(i).is_some_and(|s| hidden_shown || !s.hidden))
        .collect()
}

/// The show settings, the custom shows and the slide relationships they name their slides by,
/// as a plan read them.
#[derive(Clone, Debug, Default, PartialEq)]
struct SettingsRead {
    show: Option<Box<p::ShowProperties>>,
    custom_shows: Option<Box<p::CustomShowList>>,
    slide_rels: Vec<Relationship>,
}

impl SettingsRead {
    fn of(deck: &Deck) -> Self {
        SettingsRead {
            show: show_properties(deck).cloned().map(Box::new),
            custom_shows: deck.presentation.cust_show_lst.clone(),
            slide_rels: slide_rels(deck).cloned().collect(),
        }
    }

    fn same_as(&self, deck: &Deck) -> bool {
        self.show.as_deref() == show_properties(deck)
            && self.custom_shows == deck.presentation.cust_show_lst
            && self.slide_rels.iter().eq(slide_rels(deck))
    }
}

/// The show settings of `deck` (`p:showPr`).
fn show_properties(deck: &Deck) -> Option<&p::ShowProperties> {
    deck.presentation_properties
        .as_ref()
        .and_then(|p| p.show_pr.as_deref())
}

/// The presentation's relationships to slides, which custom shows name their slides by.
fn slide_rels(deck: &Deck) -> impl Iterator<Item = &Relationship> {
    deck.presentation_rels
        .iter()
        .filter(|r| r.kind == SLIDE_RELATIONSHIP)
}

/// Every custom show of the deck by its `id`, with the slides it plays in order, leaving out
/// hidden ones as the show order does.
fn custom_shows(
    deck: &Deck,
    slides: &[SlideSummary],
    hidden_shown: bool,
) -> Vec<(u32, Vec<usize>)> {
    let Some(list) = deck.presentation.cust_show_lst.as_deref() else {
        return Vec::new();
    };
    list.cust_show
        .iter()
        .filter_map(|show| {
            let (id, played) = custom_show(deck, show.id)?;
            let played = played
                .into_iter()
                .filter(|&i| slides.get(i).is_some_and(|s| hidden_shown || !s.hidden))
                .collect();
            Some((id, played))
        })
        .collect()
}

/// The custom show `id`, its `id` as a number and its slides, through the presentation's
/// relationships.
fn custom_show(deck: &Deck, id: Option<i64>) -> Option<(u32, Vec<usize>)> {
    let show = deck
        .presentation
        .cust_show_lst
        .as_deref()?
        .cust_show
        .iter()
        .find(|s| s.id == id)?;
    let number = u32::try_from(show.id?).ok()?;
    let entries = show.sld_lst.as_deref()?;
    Some((
        number,
        entries
            .sld
            .iter()
            .filter_map(|e| {
                let rel = deck.presentation_rels.iter().find(|r| {
                    Some(r.id.as_str()) == e.r_id.as_deref() && r.kind == SLIDE_RELATIONSHIP
                })?;
                let RelTarget::Product(ProductTarget::Unit(key)) = &rel.target else {
                    return None;
                };
                deck.slides.iter().position(|s| &s.key == key)
            })
            .collect(),
    ))
}
