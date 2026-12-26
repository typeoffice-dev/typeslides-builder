//! The show's plan (`docs/design/playback.md`, 「슬라이드의 진행」): the order slides play in
//! from the deck's show settings (`p:showPr`), each slide's summary, and where an input (a click,
//! back, a jump, time passing) moves the show. Nothing here reads a clock: time comes in as
//! [`Input::Elapsed`].

mod follow;

use std::collections::BTreeSet;

pub use follow::Followed;

use typecore_draw::Jump;
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typeslides_model::deck::{Deck, SLIDE_RELATIONSHIP};
use typeslides_model::schema::p;

use crate::clock::TimedCall;
use crate::input::Fired;
use crate::route::Route;
use crate::settings::ShowSetup;
use crate::stage::{Heard, MediaCue, Rules, Stage};
use crate::summary::SlideSummary;
use crate::{NextChange, SlideTimeline};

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

impl Position {
    /// Slide `slide` at the start of its first step.
    fn start_of(slide: usize) -> Self {
        Self::Step {
            slide,
            step: 0,
            t: 0,
            shown: 0,
        }
    }

    /// The slide shown.
    pub(crate) fn slide(&self) -> Option<usize> {
        match self {
            Self::Step { slide, .. } | Self::Transition { slide, .. } => Some(*slide),
            Self::End => None,
        }
    }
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
            Position::start_of(slide)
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
    pub(crate) fn last_of(&self, slide: usize) -> Position {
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

    /// Where `input` moves the show from `at`, nothing else being known of the way there
    /// ([`ShowPlan::next_routed`] keeps it).
    #[must_use]
    pub fn next(&self, at: &Position, input: Input) -> Position {
        self.next_routed(at, &mut Route::new(), input)
    }

    /// The show going from `at` to the slide `index` of the deck.
    pub(crate) fn go(&self, at: &Position, index: usize) -> Position {
        if index >= self.slides.len() {
            return at.clone();
        }
        self.enter(index, at.slide())
    }

    /// Where a link's move takes the show from `at` in its own order.
    pub(crate) fn jump(&self, at: &Position, jump: Jump) -> Position {
        let current = at.slide();
        let target = match jump {
            Jump::Part(n) => Some(n.get() as usize - 1),
            Jump::Next => return current.map_or(Position::End, |c| self.leave(c)),
            Jump::Previous => current.and_then(|c| self.before(c)),
            Jump::First => self.order.first().copied(),
            Jump::Last => self.order.last().copied(),
            Jump::End => return Position::End,
            // The route knows the slide viewed before, and a custom show's.
            Jump::LastViewed | Jump::Product { .. } => None,
        };
        match target {
            Some(t) => self.go(at, t),
            None => at.clone(),
        }
    }

    /// How the show plays its slides' times.
    pub(crate) fn rules(&self) -> Rules {
        Rules {
            timings: self.use_timings,
            animations: self.animations,
        }
    }

    /// The slide `at` stands on, with what `known`, the stage a route kept, tells of it; `None`
    /// for a position that is on no slide yet.
    pub(crate) fn stage(&self, at: &Position, known: Option<Stage>) -> Option<Stage> {
        let Position::Step {
            slide,
            step,
            t,
            shown,
        } = *at
        else {
            return None;
        };
        Some(match known.filter(|stage| stage.slide() == slide) {
            Some(stage) => stage.brought_to(step, t, shown),
            None => Stage::standing(slide, self.slides.get(slide)?, step, t, shown),
        })
    }

    /// Where a click, back or time passing takes the show from `at`, moving `stage` with it: a
    /// place on the slide, or off it, which a route follows by its own list.
    pub(crate) fn moved(&self, at: &Position, stage: &mut Option<Stage>, input: Input) -> Move {
        match (at, input) {
            (Position::Transition { slide, from, t }, Input::Elapsed(dt)) => {
                let transition = self.slides.get(*slide).and_then(|s| s.transition);
                let duration = transition.map_or(0, |t| t.duration);
                let t = t.saturating_add(dt);
                if t < duration {
                    return Move::Within(Position::Transition {
                        slide: *slide,
                        from: *from,
                        t,
                    });
                }
                let entered = Position::start_of(*slide);
                *stage = self.stage(&entered, None);
                self.moved(&entered, stage, Input::Elapsed(t - duration))
            }
            (Position::Transition { slide, .. }, Input::Click) => match self.kind {
                ShowKind::Kiosk { .. } => Move::Within(at.clone()),
                _ => Move::Within(Position::start_of(*slide)),
            },
            (Position::Transition { slide, from, .. }, Input::Back) => match from {
                Some(from) => Move::Back(*slide, self.last_of(*from)),
                None => Move::Within(self.last_of(*slide)),
            },
            (Position::Step { slide, .. }, _) => match (self.slides.get(*slide), stage) {
                (Some(s), Some(stage)) => self.moved_on(at, s, stage, input),
                _ => Move::Within(Position::End),
            },
            (Position::End, Input::Back) => {
                let last = self.order.last();
                Move::Within(last.map_or(Position::End, |&last| self.last_of(last)))
            }
            (Position::End, Input::Click | Input::Elapsed(_)) => Move::Within(Position::End),
            (_, Input::Go(index)) => Move::Within(self.go(at, index)),
            (_, Input::Jump(jump)) => Move::Within(self.jump(at, jump)),
        }
    }

    /// Where a click, back or time passing takes the show from the slide `stage` stands on,
    /// whose summary is `s` and whose place is `at`.
    fn moved_on(&self, at: &Position, s: &SlideSummary, stage: &mut Stage, input: Input) -> Move {
        let slide = stage.slide();
        match input {
            Input::Elapsed(dt) => {
                if stage.elapse(s, self.rules(), dt) {
                    return Move::Leave(slide);
                }
            }
            Input::Click if matches!(self.kind, ShowKind::Kiosk { .. }) => {}
            Input::Click if stage.step() + 1 >= s.steps() && s.advance_on_click => {
                return Move::Leave(slide);
            }
            Input::Click => stage.click(s),
            Input::Back if stage.step() == 0 => {
                let before = self.before(slide);
                let to = before.map_or_else(|| at.clone(), |before| self.last_of(before));
                return Move::Back(slide, to);
            }
            Input::Back => stage.back(s),
            Input::Go(index) => return Move::Within(self.go(at, index)),
            Input::Jump(jump) => return Move::Within(self.jump(at, jump)),
        }
        Move::Within(stage.position())
    }

    /// When the show next changes after `at`, which `route` led to, with `timeline` the shown
    /// slide's: a viewer draws again only then.
    #[must_use]
    pub fn wake(&self, at: &Position, route: &Route, timeline: &SlideTimeline) -> NextChange {
        let Position::Step {
            slide, t, shown, ..
        } = *at
        else {
            return match at {
                Position::Transition { .. } => NextChange::Moving,
                _ => NextChange::Settled,
            };
        };
        let own = match route.at(at) {
            Some(at) if self.animations => timeline.next_change(&at),
            // The recorded strokes are drawn along the recording whether effects play or not.
            Some(at) => timeline.next_stroke(&at),
            None => NextChange::Settled,
        };
        let stage = self.stage(at, route.stage().cloned());
        let due = self
            .slides
            .get(slide)
            .zip(stage)
            .and_then(|(s, stage)| stage.wakes(s, self.rules()));
        let Some(due) = due.filter(|_| own != NextChange::Moving) else {
            return own;
        };
        // The slide's clock and the step's run together.
        let wait = u32::try_from(due - i64::from(shown)).unwrap_or(0);
        let due = t.saturating_add(wait);
        NextChange::At(match own {
            NextChange::At(own) => own.min(due),
            _ => due,
        })
    }

    /// Delivers `fired`, an input on a shape of the slide shown or an event of its media
    /// ([`crate::MediaClock::advance`]), to the slide `at` stands on, `route` keeping what it
    /// starts and ends. The trigger sequence waiting for it takes it; an input no sequence takes
    /// is the show's own (a click moves the show on). What a slide started ends when the show
    /// leaves it.
    pub fn fire(&self, at: &Position, route: &mut Route, fired: &Fired) -> Heard {
        let stage = self.stage(at, route.take_stage());
        let (Some(mut stage), Some(s)) = (stage, at.slide().and_then(|s| self.slides.get(s)))
        else {
            return Heard::No;
        };
        let heard = stage.fire(s, self.rules(), fired);
        route.keep(stage);
        heard
    }

    /// What the show did on the slide `at` stands on that its media has not been told yet, in
    /// order, each with how many ms before `at` it happened.
    pub fn take_cues(&self, at: &Position, route: &mut Route) -> Vec<(MediaCue, u32)> {
        let Some(mut stage) = self.stage(at, route.take_stage()) else {
            return Vec::new();
        };
        let cues = stage.take_cues();
        route.keep(stage);
        cues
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

    /// How long a kiosk show waits for input before it starts again; `None` for other shows.
    #[must_use]
    pub fn restart_after(&self) -> Option<u32> {
        match self.kind {
            ShowKind::Kiosk { restart } => restart,
            _ => None,
        }
    }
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

/// The custom shows of `deck` in their order, each its name and the slides it lists, hidden ones
/// with them: what a list to choose from names.
#[must_use]
pub fn named_custom_shows(deck: &Deck) -> Vec<(String, Vec<usize>)> {
    let Some(list) = deck.presentation.cust_show_lst.as_deref() else {
        return Vec::new();
    };
    list.cust_show
        .iter()
        .filter_map(|show| {
            let (_, slides) = custom_show(deck, show.id)?;
            Some((show.name.clone().unwrap_or_default(), slides))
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
