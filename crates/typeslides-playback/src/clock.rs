//! The media clock (`docs/design/playback.md`, 「미디어 시계」): which media plays, from which
//! point of its file and at which gain, on the show clock. The viewer tells the clock when a
//! slide is entered, what the show does on it ([`MediaCue`]) and when a shape's media or
//! hyperlink is clicked; the clock answers the commands for the player of decision D4 and the
//! media events (a bookmark passed, the media's node beginning and ending) the show plan fires.
//! Nothing the clock holds changes what a position draws: a media file opening late or stalling
//! moves no slide state.
//!
//! A deck comes from anyone, so a sound or a video at an address on the web
//! ([`MediaSource::online`]) opens and fetches nothing until a person presses it: the clock, the one
//! place a player is started from, starts it only for [`MediaClock::toggle`] or for the first play
//! call of a trigger sequence a press on that medium started ([`MediaClock::pressed`]). Any other
//! play of it, with the slide, after an effect, by another shape's press or by a recording, leaves
//! it waiting ([`MediaClock::waiting`]) while its media node goes on as if it played. A transition's,
//! a hyperlink's or an effect's sound at such an address does not play at all.
//!
//! Bound: the media calls of the slide shown, and at most [`MAX_VIDEOS`] videos, [`MAX_SOUNDS`]
//! sounds of media objects and as many effect sounds playing at a time. What one call of
//! [`MediaClock::advance`] starts and stops again never reaches the player.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::sync::Arc;

use typeslides_model::timing::bookmark_named;

use crate::LONGEST_MS;
use crate::input::{Fired, TriggerEvent};
use crate::sound::{
    Bookmark, CaptionTrack, EffectSound, MediaEnds, MediaKind, MediaObject, MediaSource,
    SlideSound, TransitionSound,
};
use crate::stage::MediaCue;
use crate::timeline::{Action, Step, Timeline};

/// A command of `p:cmd type="call"` to a media object (ECMA-376 Part 1, 19.5.20 and
/// [MS-PPTX]'s media commands).
#[derive(Clone, Debug, PartialEq)]
pub enum MediaCall {
    /// `playFrom(s)`: play from `s` seconds into the file, given here in ms; `play` is
    /// `playFrom(0)`.
    PlayFrom(f64),
    /// `playFromBookmark(name)`: play from the bookmark of this name (`p14:bmk`). A medium that
    /// plays goes there, one that is paused plays on from there and a silent one starts there
    /// (PowerPoint 16.114's movie, measured). A name the medium has no bookmark of does nothing.
    PlayFromBookmark(String),
    /// `togglePause`: pause what plays, play what is paused or stopped.
    TogglePause,
    Pause,
    Resume,
    /// `stop`: the media stops, and its media node ends when the media would have played out: an
    /// effect waiting for the end of a sound of 4 s that a command stopped after 1.5 s started
    /// after the 4 s (PowerPoint 16.114's movie, measured).
    Stop,
    /// A recorded stop (`p14:stopEvt`), as the show's media controls stop a media: it stops and its
    /// media node ends.
    End,
    /// An effect's sound (`p:sndTgt`): the slide's sound file whose relationship the call's
    /// `spid` names plays once, beside the sounds already playing (PowerPoint 16.114's movie,
    /// measured: a second effect sound a second later sounds with the first).
    Sound,
    /// A recorded seek (`p14:seekEvt`): the media playing goes to this point of its file, in ms.
    Seek(f64),
    /// 「이전 소리 중지」 (`p:cmd type="evt" cmd="onstopaudio"`): the sounds playing stop, every
    /// effect sound among them (measured as for [`MediaCall::Sound`]).
    StopSounds,
}

impl MediaCall {
    /// The command `cmd` names; `None` for one that is not a media call.
    #[must_use]
    pub fn parse(cmd: &str) -> Option<Self> {
        let cmd = cmd.trim();
        Some(match cmd {
            "play" => Self::PlayFrom(0.0),
            "togglePause" => Self::TogglePause,
            "pause" => Self::Pause,
            "resume" => Self::Resume,
            "stop" => Self::Stop,
            _ => {
                if let Some(name) = bookmark_named(cmd) {
                    return Some(Self::PlayFromBookmark(name.to_owned()));
                }
                let seconds: f64 = cmd
                    .strip_prefix("playFrom(")?
                    .strip_suffix(')')?
                    .trim()
                    .parse()
                    .ok()?;
                if !seconds.is_finite() || seconds < 0.0 {
                    return None;
                }
                Self::PlayFrom((seconds * 1000.0).min(LONGEST_MS))
            }
        })
    }

    /// Whether the call can start a medium that is silent.
    pub(crate) fn plays(&self) -> bool {
        matches!(
            self,
            Self::PlayFrom(_) | Self::PlayFromBookmark(_) | Self::TogglePause
        )
    }
}

/// Where in a slide's timing a media call is: a main sequence step or a trigger click.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CallPlace {
    /// Beside the sequences, from the slide's start.
    Slide,
    /// Step `k`: 0 for what plays when the slide starts, `k` for the k-th click.
    Step(usize),
    /// Click `click` (from 0) of trigger sequence `sequence`.
    Trigger { sequence: usize, click: usize },
}

/// A media call of a slide's timing and when it comes.
#[derive(Clone, Debug, PartialEq)]
pub struct TimedCall {
    pub place: CallPlace,
    /// From the start of its step or click, in ms.
    pub at: f64,
    /// `p:cNvPr@id` of the media object it commands.
    pub spid: String,
    pub call: MediaCall,
    /// The file's length, in ms: the `dur` of a play command (`playFrom`), which PowerPoint
    /// writes as the file's length; `None` for one of 1 ms, which PowerPoint for Mac writes for a
    /// recording whatever its length, and for another command.
    pub length: Option<f64>,
}

/// The media calls of `timeline`, in timing order: those of its steps, those that play beside its
/// sequences, and those of its trigger sequences.
pub(crate) fn media_calls(timeline: &Timeline) -> Vec<TimedCall> {
    let calls = |place: CallPlace, step: &Step| {
        step.behaviours
            .iter()
            .filter_map(move |b| match &b.action {
                // A play command lasts the file's length as PowerPoint writes it, and a ms where
                // it does not know it, as in a recording of PowerPoint for Mac; the others last a
                // ms (`togglePause`, `pause`, `stop`).
                Action::Command(call) => Some(TimedCall {
                    place,
                    at: b.time.begin(),
                    spid: b.target.clone(),
                    call: call.clone(),
                    length: match call {
                        MediaCall::PlayFrom(_) => b.time.own().simple.filter(|ms| *ms > 1.0),
                        _ => None,
                    },
                }),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut out = Vec::new();
    for (k, step) in timeline.steps.iter().enumerate() {
        out.extend(calls(CallPlace::Step(k), step));
    }
    out.extend(calls(CallPlace::Slide, &timeline.beside));
    for (sequence, trigger) in timeline.triggers.iter().enumerate() {
        for (click, step) in trigger.clicks.iter().enumerate() {
            out.extend(calls(CallPlace::Trigger { sequence, click }, step));
        }
    }
    out
}

/// What the player plays: a slide's media object, its transition's sound or a shape's
/// hyperlink sound.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlayerId {
    Media {
        slide: usize,
        spid: String,
    },
    Transition {
        slide: usize,
    },
    Link {
        slide: usize,
        spid: String,
    },
    /// An effect's sound, by the relationship of its file and the count of effect sounds the show
    /// had started before it: the same file started again plays a second copy beside the first
    /// (PowerPoint 16.114's movie, measured).
    Effect {
        slide: usize,
        sound: String,
        play: u64,
    },
}

/// A command to the player.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayerCommand {
    /// Open `source` and play it from `from` ms into the file at `gain` (0 to 1).
    Start {
        id: PlayerId,
        source: MediaSource,
        kind: MediaKind,
        from: f64,
        gain: f64,
        /// Repeat the whole file without end: a looping transition sound, or a media object
        /// that repeats its untrimmed file without end, which the player repeats even while the
        /// show draws no frame (a video over the whole screen). Any other repeat of a media
        /// object's span goes through [`PlayerCommand::Seek`].
        looped: bool,
        /// A video over the whole screen (`p:video@fullScrn`).
        full_screen: bool,
        captions: Arc<[CaptionTrack]>,
    },
    /// Hold the file at `at` ms.
    Pause {
        id: PlayerId,
        at: f64,
    },
    /// Play on from `from` ms.
    Resume {
        id: PlayerId,
        from: f64,
    },
    /// Jump to `to` ms while playing on: a repeat of the trimmed span, or the controls' seek. A
    /// player not paused plays on from `to`, also when it stopped at its file's end.
    Seek {
        id: PlayerId,
        to: f64,
    },
    /// Play on at `gain`: a fade's step.
    Gain {
        id: PlayerId,
        gain: f64,
    },
    Stop {
        id: PlayerId,
    },
}

impl PlayerCommand {
    /// What the command plays.
    #[must_use]
    pub fn id(&self) -> &PlayerId {
        match self {
            Self::Start { id, .. }
            | Self::Pause { id, .. }
            | Self::Resume { id, .. }
            | Self::Seek { id, .. }
            | Self::Gain { id, .. }
            | Self::Stop { id } => id,
        }
    }
}

/// What the clock answers as time passes.
#[derive(Clone, Debug, PartialEq)]
pub enum MediaEvent {
    Player(PlayerCommand),
    /// A media event on slide `slide`: the show plan starts the trigger sequences waiting
    /// for it ([`crate::ShowPlan::fire`]).
    Fired {
        slide: usize,
        fired: Fired,
    },
    /// Players stopped before their end, the first ones started, since as many played as may at a
    /// time: told once for all that one call stops so. The media node of a media object plays on,
    /// so what waits for its end comes when it would have.
    GaveWay,
}

/// A playing or paused media object, for the show's media controls.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaState {
    pub id: PlayerId,
    /// The point of the file, in ms.
    pub at: f64,
    /// The trimmed span's bounds in the file, in ms; the end is `None` when the length is
    /// unknown.
    pub span: (f64, Option<f64>),
    pub paused: bool,
    pub gain: f64,
    /// The media's own volume (0 to 1) and whether it is muted, which the controls change.
    pub volume: f64,
    pub mute: bool,
    pub kind: MediaKind,
}

/// The most videos that play at a time. Each opens a player of its own, which holds decoded
/// pictures; the first one started gives way to the next one past them ([`MediaEvent::GaveWay`]).
/// Thirty-two videos of 640 by 360 pixels play at their own speed in one page (Chrome 159, measured)
/// and forty-eight do not. The busiest slide of the decks measured holds 2 commands to media.
pub(crate) const MAX_VIDEOS: usize = 32;

/// The most sounds of media objects that play at a time, and the most effect sounds, each counted
/// on its own: a sound's player holds no pictures, so none of them takes the place of a video. A
/// hundred play at their own speed in one page.
pub(crate) const MAX_SOUNDS: usize = 64;

/// The most media objects of the kind `kind` that play at a time.
fn most(kind: MediaKind) -> usize {
    match kind {
        MediaKind::Video => MAX_VIDEOS,
        MediaKind::Audio => MAX_SOUNDS,
    }
}

/// The least change in gain the clock sends as a fade's step.
const GAIN_STEP: f64 = 0.02;

/// The time between frames a fade asks for, in ms.
const FADE_FRAME: u64 = 40;

/// The show time `ms` after `now`, saturating: the deck's times are bounded, but what the clock
/// derives from them (a span repeated many times) need not be. A negative or `NaN` time is 0.
fn later(now: u64, ms: f64) -> u64 {
    // `as` saturates a float past the integer's range.
    now.saturating_add(ms.max(0.0) as u64)
}

#[derive(Clone, Debug)]
struct Playing {
    object: Arc<MediaObject>,
    /// The media object's volume and whether it is muted, as the controls leave them.
    volume: f64,
    mute: bool,
    /// How many media objects the show had started before it.
    nth: u64,
    /// The file's length, when a play command stated it.
    length: Option<f64>,
    /// Where the call that plays it is; `None` for one a person plays.
    place: Option<CallPlace>,
    /// The show time `base` was taken at.
    started: u64,
    /// The time played into the repeated span (unwrapped) at `started`.
    base: f64,
    paused: Option<u64>,
    /// Whether the player repeats the whole file itself ([`PlayerCommand::Start`]'s `looped`).
    looped: bool,
    /// The ordinal of the slide it started on, in the slides the show entered.
    ordinal: u64,
    /// The file point at the last update, for the bookmarks passed since.
    last: f64,
    last_gain: f64,
}

impl Playing {
    /// The trimmed span's length.
    fn span(&self) -> Option<f64> {
        self.length
            .map(|l| (l - self.object.trim.0 - self.object.trim.1).max(0.0))
    }

    /// The unwrapped time played at `now`.
    fn played(&self, now: u64) -> f64 {
        let to = self.paused.unwrap_or(now);
        self.base + to.saturating_sub(self.started) as f64
    }

    /// Whether the plays are over at `now`.
    fn over(&self, now: u64) -> bool {
        match (self.span(), self.object.plays) {
            (Some(span), Some(plays)) => self.played(now) >= span * plays,
            _ => false,
        }
    }

    /// The point in the span at `now`.
    fn in_span(&self, now: u64) -> f64 {
        self.object.in_part(self.played(now), self.span())
    }

    fn file_at(&self, now: u64) -> f64 {
        self.object.trim.0 + self.in_span(now)
    }

    /// How loud it plays but for its fades.
    fn loudness(&self) -> f64 {
        if self.mute { 0.0 } else { self.volume }
    }

    /// The gain at `now`.
    fn gain(&self, now: u64) -> f64 {
        self.object
            .gain_at(self.loudness(), self.in_span(now), self.span())
    }

    fn fading(&self, now: u64) -> bool {
        if self.paused.is_some() || self.mute {
            return false;
        }
        let at = self.in_span(now);
        let (fade_in, fade_out) = self.object.fade;
        (fade_in > 0.0 && at < fade_in)
            || self
                .span()
                .is_some_and(|span| fade_out > 0.0 && at > span - fade_out)
    }
}

/// A media object that was stopped while its media node still plays.
#[derive(Clone, Debug)]
struct Silent {
    place: Option<CallPlace>,
    /// When the media would have played out; `None` for one of no known end.
    until: Option<u64>,
    ends: MediaEnds,
}

#[derive(Clone, Debug)]
struct Pending {
    at: u64,
    slide: usize,
    call: TimedCall,
    /// Whether a person asked for it by a press on the medium it commands.
    asked: bool,
}

/// The slide shown, with what plays on it.
#[derive(Clone, Debug)]
struct Shown {
    slide: usize,
    sound: SlideSound,
    /// Its media calls in order of their places, those of one place as the slide lists them.
    calls: Vec<TimedCall>,
    /// The length its play calls state for each medium, by shape: a command other than a play
    /// states none.
    lengths: BTreeMap<String, f64>,
}

impl Shown {
    fn new(slide: usize, sound: SlideSound, mut calls: Vec<TimedCall>) -> Self {
        let mut lengths = BTreeMap::new();
        for call in &calls {
            if let Some(length) = call.length
                && !lengths.contains_key(&call.spid)
            {
                lengths.insert(call.spid.clone(), length);
            }
        }
        calls.sort_by_key(|call| call.place);
        Self {
            slide,
            sound,
            calls,
            lengths,
        }
    }

    /// The calls of `place`.
    fn calls_of(&self, place: CallPlace) -> &[TimedCall] {
        let first = self.calls.partition_point(|call| call.place < place);
        let rest = &self.calls[first..];
        &rest[..rest.partition_point(|call| call.place == place)]
    }
}

/// `events` without the commands to a player that a later one among them stops: a player both
/// started and stopped by them is never opened.
fn settled(events: Vec<MediaEvent>) -> Vec<MediaEvent> {
    let mut stops: BTreeMap<&PlayerId, usize> = BTreeMap::new();
    let mut opened: BTreeMap<&PlayerId, bool> = BTreeMap::new();
    for (at, event) in events.iter().enumerate() {
        let MediaEvent::Player(command) = event else {
            continue;
        };
        let starts = matches!(command, PlayerCommand::Start { .. });
        opened.entry(command.id()).or_insert(starts);
        if matches!(command, PlayerCommand::Stop { .. }) {
            stops.insert(command.id(), at);
        }
    }
    let pointless: BTreeSet<usize> = events
        .iter()
        .enumerate()
        .filter_map(|(at, event)| {
            let MediaEvent::Player(command) = event else {
                return None;
            };
            let stop = *stops.get(command.id())?;
            let unopened = opened.get(command.id()) == Some(&true);
            (at < stop || (at == stop && unopened)).then_some(at)
        })
        .collect();
    events
        .into_iter()
        .enumerate()
        .filter(|(at, _)| !pointless.contains(at))
        .map(|(_, event)| event)
        .collect()
}

/// The clock of one show.
#[derive(Clone, Debug, Default)]
pub struct MediaClock {
    slide: Option<Shown>,
    /// The slides the show has entered.
    ordinal: u64,
    /// The main sequence step started last, and whether any has.
    step: usize,
    begun: bool,
    /// Whether the show plays recorded narrations (`p:showPr@showNarration`).
    narrations: bool,
    pending: Vec<Pending>,
    playing: BTreeMap<PlayerId, Playing>,
    /// Those of them whose node ends when the sounds stop.
    ending_with_sounds: BTreeSet<PlayerId>,
    silent: BTreeMap<PlayerId, Silent>,
    /// The online media of the slide shown that wait for a person's press, by shape, with where the
    /// call is that would have played them.
    waiting: BTreeMap<String, Option<CallPlace>>,
    /// The shape a person pressed, until its press is carried out.
    pressed: Option<String>,
    /// The effect sounds playing (transition and hyperlink sounds among them), the first one
    /// started first, with whether they repeat.
    sounds: Vec<(PlayerId, bool)>,
    /// How many media objects the show has started.
    media_plays: u64,
    /// How many effect sounds (`p:sndTgt`) the show has started.
    effect_plays: u64,
    events: Vec<MediaEvent>,
    /// Whether [`MediaEvent::GaveWay`] is among `events`.
    way_given: bool,
}

impl MediaClock {
    /// A clock for a show that plays narrations when `narrations` is on.
    #[must_use]
    pub fn new(narrations: bool) -> Self {
        Self {
            narrations,
            ..Self::default()
        }
    }

    /// The show enters slide `slide`, whose transition starts at `now`: media whose slides
    /// are over stops, and the transition's sound plays.
    pub fn enter(&mut self, slide: usize, sound: SlideSound, calls: Vec<TimedCall>, now: u64) {
        self.ordinal += 1;
        (self.step, self.begun) = (0, false);
        self.pending.clear();
        self.silent.clear();
        let ordinal = self.ordinal;
        let over: Vec<PlayerId> = self
            .playing
            .iter()
            .filter(|(_, p)| p.ordinal.saturating_add(u64::from(p.object.slides)) <= ordinal)
            .map(|(id, _)| id.clone())
            .collect();
        for id in over {
            self.stop(&id, now, false);
        }
        self.waiting.clear();
        self.pressed = None;
        match &sound.transition {
            Some(TransitionSound::Start(effect)) => {
                self.stop_sounds();
                let id = PlayerId::Transition { slide };
                self.start_sound(id, effect);
            }
            Some(TransitionSound::Stop) => self.stop_sounds(),
            None => {}
        }
        self.slide = Some(Shown::new(slide, sound, calls));
    }

    /// The slide shown, `slide`, was edited: its sound and media calls are read again, and what
    /// plays plays on. A slide not shown is read when the show enters it.
    pub fn update(&mut self, slide: usize, sound: SlideSound, calls: Vec<TimedCall>) {
        if self.shown() == Some(slide) {
            self.waiting
                .retain(|spid, _| sound.media.get(spid).is_some_and(|m| m.source.online()));
            self.slide = Some(Shown::new(slide, sound, calls));
        }
    }

    /// The slide shown.
    fn shown(&self) -> Option<usize> {
        self.slide.as_ref().map(|shown| shown.slide)
    }

    /// Step `step` of the slide shown starts at `now`.
    pub fn step(&mut self, step: usize, now: u64) {
        if self.slide.is_none() {
            return;
        }
        // The step before it leaves what it had not called yet; what plays beside the sequences
        // starts with the slide's first step and goes on through the others.
        self.advance_calls(now);
        self.step = step;
        self.pending
            .retain(|p| !matches!(p.call.place, CallPlace::Step(_)));
        self.start(CallPlace::Step(step), now);
        if !mem::replace(&mut self.begun, true) && step == 0 {
            self.start(CallPlace::Slide, now);
        }
    }

    /// The steps of the main sequence from `step` on are taken back at `now`: the media they had
    /// started stops, and what they had not called yet stays uncalled.
    fn taken_back(&mut self, step: usize, now: u64) {
        let Some(shown) = self.shown() else {
            return;
        };
        self.advance_calls(now);
        let theirs = |id: &PlayerId, place: Option<CallPlace>| {
            matches!(id, PlayerId::Media { slide, .. } if *slide == shown)
                && matches!(place, Some(CallPlace::Step(k)) if k >= step)
        };
        let stopped: Vec<PlayerId> = self
            .playing
            .iter()
            .filter(|(id, p)| theirs(id, p.place))
            .map(|(id, _)| id.clone())
            .collect();
        for id in stopped {
            self.stop(&id, now, false);
        }
        self.silent.retain(|id, s| !theirs(id, s.place));
        self.waiting
            .retain(|_, place| !matches!(place, Some(CallPlace::Step(k)) if *k >= step));
        self.pending
            .retain(|p| !matches!(p.call.place, CallPlace::Step(k) if k >= step));
        self.step = step.saturating_sub(1);
    }

    /// A person pressed the shape `spid` of the slide shown, and what the slide does for it comes
    /// with the next cues: the trigger sequence it starts may play the online medium the shape shows,
    /// once. The press is over when the clock is next brought on ([`MediaClock::advance`]).
    pub fn pressed(&mut self, spid: &str) {
        self.pressed = Some(spid.to_owned());
    }

    /// The online media of the slide shown that a person's press would play, by shape
    /// (`p:cNvPr@id`).
    pub fn waiting(&self) -> impl Iterator<Item = &str> {
        self.waiting.keys().map(String::as_str)
    }

    /// Whether the shape `spid` of the slide shown is one of [`MediaClock::waiting`].
    #[must_use]
    pub fn waits(&self, spid: &str) -> bool {
        self.waiting.contains_key(spid)
    }

    /// Click `click` of trigger sequence `sequence` starts at `now`.
    pub fn trigger(&mut self, sequence: usize, click: usize, now: u64) {
        self.start(CallPlace::Trigger { sequence, click }, now);
    }

    /// What the show did on the slide shown `ago` ms before `now`
    /// ([`crate::ShowPlan::take_cues`]).
    pub fn cue(&mut self, cue: MediaCue, ago: u32, now: u64) {
        let at = now.saturating_sub(u64::from(ago));
        match cue {
            MediaCue::Step(step) => self.step(step, at),
            MediaCue::Stands(step) => self.stand_in(step, at, now),
            MediaCue::Trigger { sequence, click } => self.trigger(sequence, click, at),
            MediaCue::Next => {
                self.advance_calls(at);
                self.end_on(at, |ends| ends.next);
            }
            MediaCue::Previous => {
                self.advance_calls(at);
                self.end_on(at, |ends| ends.previous);
            }
            MediaCue::TakenBack(step) => self.taken_back(step, at),
        }
    }

    /// The show came at `now` to step `step`, which started at `start`: its calls are carried out as
    /// of their own times, and a file they left playing starts at the point it has reached by `now`,
    /// where its length tells that point.
    fn stand_in(&mut self, step: usize, start: u64, now: u64) {
        self.step(step, start);
        let told = self.events.len();
        self.advance_calls(now);
        for event in &mut self.events[told..] {
            let MediaEvent::Player(PlayerCommand::Start { id, from, gain, .. }) = event else {
                continue;
            };
            if let Some(p) = self.playing.get_mut(id).filter(|p| p.span().is_some()) {
                p.last_gain = p.gain(now);
                (*from, *gain) = (p.file_at(now), p.last_gain);
            }
        }
    }

    /// The calls of `place` come from `now` on, each at its time.
    fn start(&mut self, place: CallPlace, now: u64) {
        let Some(shown) = &self.slide else {
            return;
        };
        let slide = shown.slide;
        let trigger = matches!(place, CallPlace::Trigger { .. });
        for call in shown.calls_of(place) {
            let asked = trigger && call.call.plays() && self.pressed.as_ref() == Some(&call.spid);
            if asked {
                self.pressed = None;
            }
            self.pending.push(Pending {
                at: later(now, call.at),
                slide,
                call: call.clone(),
                asked,
            });
        }
    }

    /// Ends the media nodes that end, as `ends` tells, with an event of the slide at `now`.
    fn end_on(&mut self, now: u64, ends: fn(&MediaEnds) -> bool) {
        for id in self.playing_with(ends) {
            self.stop(&id, now, true);
        }
        let ended: Vec<PlayerId> = self
            .silent
            .iter()
            .filter(|(_, s)| ends(&s.ends))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ended {
            self.silent.remove(&id);
            self.tell_end(&id);
        }
    }

    /// The media playing whose node ends as `ends` tells.
    fn playing_with(&self, ends: fn(&MediaEnds) -> bool) -> Vec<PlayerId> {
        self.playing
            .iter()
            .filter(|(_, p)| ends(&p.object.ends))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Applies the calls due by `now`, each at its own time, so a play that came between two
    /// frames starts where it would have.
    fn advance_calls(&mut self, now: u64) {
        self.pending.sort_by_key(|p| p.at);
        let due = self.pending.iter().take_while(|p| p.at <= now).count();
        let calls: Vec<Pending> = self.pending.drain(..due).collect();
        for p in calls {
            self.apply(p.slide, &p.call, Some(p.call.place), p.asked, p.at);
        }
    }

    /// The media object `spid` of the slide shown is clicked with no trigger sequence
    /// waiting for it (`ppaction://media`): it plays or pauses.
    pub fn toggle(&mut self, spid: &str, now: u64) {
        let Some(slide) = self.shown() else {
            return;
        };
        let call = TimedCall {
            place: CallPlace::Step(self.step),
            at: 0.0,
            spid: spid.to_owned(),
            call: MediaCall::TogglePause,
            length: None,
        };
        self.apply(slide, &call, None, true, now);
    }

    /// The hyperlink of shape `spid` is clicked (or, `hover`, the pointer moves onto the
    /// shape) at `now`: its sound plays, or the sound playing stops.
    pub fn link(&mut self, spid: &str, hover: bool, _now: u64) {
        let Some(Shown { slide, sound, .. }) = &self.slide else {
            return;
        };
        let slide = *slide;
        let feedback = if hover {
            sound.hovers.get(spid)
        } else {
            sound.clicks.get(spid)
        };
        let Some(feedback) = feedback.cloned() else {
            return;
        };
        if feedback.stops_sound || feedback.sound.is_some() {
            self.stop_sounds();
        }
        if let Some(effect) = &feedback.sound {
            let id = PlayerId::Link {
                slide,
                spid: spid.to_owned(),
            };
            self.start_sound(id, effect);
        }
    }

    /// The player reports that `id` reached the end of its file at `now`. A span that repeats
    /// is not over: the clock's own [`PlayerCommand::Seek`] brings it back to the span's start,
    /// and the player plays on from there.
    pub fn ended(&mut self, id: &PlayerId, now: u64) {
        if let Some(p) = self.playing.get(id) {
            let repeats = p.span().is_some_and(|s| s > 0.0)
                && p.object.plays.is_none_or(|n| n > 1.0)
                && !p.over(now);
            if !repeats {
                self.stop(id, now, true);
            }
        } else {
            self.sounds
                .retain(|(sound, repeats)| sound != id || *repeats);
        }
    }

    /// The controls pause or play `id` at `now`.
    pub fn set_paused(&mut self, id: &PlayerId, paused: bool, now: u64) {
        if let Some(p) = self.playing.get_mut(id) {
            match (paused, p.paused) {
                (true, None) => {
                    p.base = p.played(now);
                    p.started = now;
                    p.paused = Some(now);
                    let at = p.file_at(now);
                    self.events.push(MediaEvent::Player(PlayerCommand::Pause {
                        id: id.clone(),
                        at,
                    }));
                }
                (false, Some(_)) => {
                    p.paused = None;
                    p.started = now;
                    let from = p.file_at(now);
                    self.events.push(MediaEvent::Player(PlayerCommand::Resume {
                        id: id.clone(),
                        from,
                    }));
                }
                _ => {}
            }
        }
    }

    /// The controls move `id` to `to` ms into its file at `now`.
    pub fn seek(&mut self, id: &PlayerId, to: f64, now: u64) {
        let Some(p) = self.playing.get_mut(id) else {
            return;
        };
        if to.is_nan() {
            return;
        }
        let span = p.span().unwrap_or(f64::INFINITY);
        let in_span = (to - p.object.trim.0).clamp(0.0, span.max(0.0));
        p.base = in_span;
        p.started = now;
        if p.paused.is_some() {
            p.paused = Some(now);
        }
        p.last = p.file_at(now);
        let to = p.last;
        self.events.push(MediaEvent::Player(PlayerCommand::Seek {
            id: id.clone(),
            to,
        }));
    }

    /// The player reports the length of the file `id` plays, in ms: it is taken where no play
    /// command stated one, so the trimmed span, its fades and its repeats are known.
    pub fn set_length(&mut self, id: &PlayerId, length: f64) {
        if let Some(p) = self.playing.get_mut(id)
            && p.length.is_none()
            && length.is_finite()
            && length > 0.0
        {
            p.length = Some(length.min(LONGEST_MS));
        }
    }

    /// The controls stop `id` at `now`, which ends its media node.
    pub fn stop_media(&mut self, id: &PlayerId, now: u64) {
        self.stop(id, now, true);
    }

    /// The controls set the volume of `id` to `volume` (0 to 1) at `now`.
    pub fn set_volume(&mut self, id: &PlayerId, volume: f64, now: u64) {
        if let Some(p) = self.playing.get_mut(id)
            && !volume.is_nan()
        {
            p.volume = volume.clamp(0.0, 1.0);
        }
        self.send_gain(id, now);
    }

    /// The controls mute `id`, or sound it again, at `now`.
    pub fn set_mute(&mut self, id: &PlayerId, mute: bool, now: u64) {
        if let Some(p) = self.playing.get_mut(id) {
            p.mute = mute;
        }
        self.send_gain(id, now);
    }

    /// The bookmarks of the media `id` plays, in file order.
    #[must_use]
    pub fn bookmarks(&self, id: &PlayerId) -> &[Bookmark] {
        self.playing
            .get(id)
            .map_or(&[][..], |p| &p.object.bookmarks[..])
    }

    fn send_gain(&mut self, id: &PlayerId, now: u64) {
        let Some(p) = self.playing.get_mut(id) else {
            return;
        };
        let gain = p.gain(now);
        p.last_gain = gain;
        self.events.push(MediaEvent::Player(PlayerCommand::Gain {
            id: id.clone(),
            gain,
        }));
    }

    /// The commands and media events due by `now`, in the order they come.
    pub fn advance(&mut self, now: u64) -> Vec<MediaEvent> {
        self.advance_calls(now);
        self.pressed = None;
        let ids: Vec<PlayerId> = self.playing.keys().cloned().collect();
        for id in ids {
            self.bring(&id, now);
        }
        let over: Vec<PlayerId> = self
            .silent
            .iter()
            .filter(|(_, s)| s.until.is_some_and(|until| until <= now))
            .map(|(id, _)| id.clone())
            .collect();
        for id in over {
            self.silent.remove(&id);
            self.tell_end(&id);
        }
        self.take_events()
    }

    /// When the clock has something to answer next after `now`: a call, an end, a bookmark
    /// or a fade's next step. `None` when nothing is due.
    #[must_use]
    pub fn next_change(&self, now: u64) -> Option<u64> {
        let calls = self.pending.iter().map(|p| p.at);
        let mut next = calls
            .chain(self.silent.values().filter_map(|s| s.until))
            .min();
        let mut earliest = |t: u64| next = Some(next.map_or(t, |n| n.min(t)));
        for p in self.playing.values() {
            if p.paused.is_some() {
                continue;
            }
            if p.fading(now) {
                earliest(now.saturating_add(FADE_FRAME));
            }
            if let (Some(span), Some(plays)) = (p.span(), p.object.plays) {
                let left = span * plays - p.played(now);
                earliest(later(now, left.ceil()));
            }
            if let Some(span) = p.span() {
                // The repeat's jump back to the span's start.
                let left = span - p.in_span(now);
                if p.object.plays.is_none_or(|n| n > 1.0) && span > 0.0 {
                    earliest(later(now, left.ceil()));
                }
            }
            let at = p.file_at(now);
            if let Some(b) = p.object.bookmarks.iter().find(|b| b.at > at) {
                earliest(later(now, (b.at - at).ceil()));
            }
        }
        next
    }

    /// The media objects playing or paused at `now`, for the show's media controls.
    #[must_use]
    pub fn states(&self, now: u64) -> Vec<MediaState> {
        self.playing
            .iter()
            .map(|(id, p)| MediaState {
                id: id.clone(),
                at: p.file_at(now),
                span: (p.object.trim.0, p.span().map(|s| p.object.trim.0 + s)),
                paused: p.paused.is_some(),
                gain: p.gain(now),
                volume: p.volume,
                mute: p.mute,
                kind: p.object.kind,
            })
            .collect()
    }

    /// The show ends at `now`: every media object and sound stops.
    pub fn stop_all(&mut self, now: u64) -> Vec<MediaEvent> {
        let ids: Vec<PlayerId> = self.playing.keys().cloned().collect();
        for id in ids {
            self.stop(&id, now, false);
        }
        self.stop_sounds();
        self.pending.clear();
        self.silent.clear();
        self.waiting.clear();
        self.take_events()
    }

    fn start_sound(&mut self, id: PlayerId, effect: &EffectSound) {
        // Nobody presses an effect's sound, so one at an address on the web never plays.
        if effect.source.online() {
            return;
        }
        self.sounds.retain(|(playing, _)| *playing != id);
        if self.sounds.len() >= MAX_SOUNDS {
            let (first, _) = self.sounds.remove(0);
            self.tell_way_given();
            self.events
                .push(MediaEvent::Player(PlayerCommand::Stop { id: first }));
        }
        self.sounds.push((id.clone(), effect.looped));
        self.events.push(MediaEvent::Player(PlayerCommand::Start {
            id,
            source: effect.source.clone(),
            kind: MediaKind::Audio,
            from: 0.0,
            gain: 1.0,
            looped: effect.looped,
            full_screen: false,
            captions: Arc::default(),
        }));
    }

    fn stop_sounds(&mut self) {
        for (id, _) in mem::take(&mut self.sounds) {
            self.events
                .push(MediaEvent::Player(PlayerCommand::Stop { id }));
        }
    }

    /// Carries out `call` at `at`, `place` telling where it stands in the slide's timing, `None`
    /// for a person's, and `asked` whether a person's press on the medium asked for it.
    fn apply(
        &mut self,
        slide: usize,
        call: &TimedCall,
        place: Option<CallPlace>,
        asked: bool,
        at: u64,
    ) {
        match &call.call {
            MediaCall::Sound => {
                let effect = self
                    .slide
                    .as_ref()
                    .and_then(|shown| shown.sound.effect_sounds.get(&call.spid).cloned());
                if let Some(effect) = effect {
                    self.effect_plays += 1;
                    let id = PlayerId::Effect {
                        slide,
                        sound: call.spid.clone(),
                        play: self.effect_plays,
                    };
                    self.start_sound(id, &effect);
                }
                return;
            }
            MediaCall::StopSounds => {
                self.stop_sounds();
                for id in std::mem::take(&mut self.ending_with_sounds) {
                    self.silence(&id, at);
                }
                return;
            }
            _ => {}
        }
        let id = PlayerId::Media {
            slide,
            spid: call.spid.clone(),
        };
        let paused = self.playing.get(&id).map(|p| p.paused.is_some());
        match (&call.call, paused) {
            (MediaCall::PlayFrom(from), _) => self.play(slide, call, (place, asked), *from, at),
            (MediaCall::PlayFromBookmark(name), _) => {
                let Some(mark) = self.mark(&call.spid, name) else {
                    return;
                };
                if paused.is_none() {
                    self.play(slide, call, (place, asked), mark, at);
                } else {
                    self.seek(&id, mark, at);
                    self.set_paused(&id, false, at);
                }
            }
            (MediaCall::TogglePause, None) => self.play(slide, call, (place, asked), 0.0, at),
            (MediaCall::TogglePause, Some(paused)) => self.set_paused(&id, !paused, at),
            (MediaCall::Pause, Some(_)) => self.set_paused(&id, true, at),
            (MediaCall::Resume, Some(_)) => self.set_paused(&id, false, at),
            (MediaCall::Stop, Some(_)) => self.silence(&id, at),
            (MediaCall::End, Some(_)) => self.stop(&id, at, true),
            (MediaCall::Pause | MediaCall::Resume | MediaCall::Stop | MediaCall::End, None) => {}
            (MediaCall::Seek(to), Some(_)) => self.seek(&id, *to, at),
            (MediaCall::Seek(_), None) | (MediaCall::Sound | MediaCall::StopSounds, _) => {}
        }
    }

    /// Where the bookmark `name` of the slide's medium `spid` stands in its file, in ms.
    fn mark(&self, spid: &str, name: &str) -> Option<f64> {
        let marks = &self.slide.as_ref()?.sound.media.get(spid)?.bookmarks;
        marks.iter().find(|m| m.name == name).map(|m| m.at)
    }

    fn play(
        &mut self,
        slide: usize,
        call: &TimedCall,
        (place, asked): (Option<CallPlace>, bool),
        from: f64,
        at: u64,
    ) {
        let Some(shown) = &self.slide else {
            return;
        };
        let length = call
            .length
            .or_else(|| shown.lengths.get(&call.spid).copied());
        let Some(object) = shown.sound.media.get(&call.spid).cloned() else {
            return;
        };
        if object.narration && !self.narrations {
            return;
        }
        let id = PlayerId::Media {
            slide,
            spid: call.spid.clone(),
        };
        let waits = object.source.online() && !asked;
        if waits && self.playing.contains_key(&id) {
            return;
        }
        self.silent.remove(&id);
        if self.playing.contains_key(&id) {
            self.stop(&id, at, false);
        }
        let base = (from.max(object.trim.0) - object.trim.0).max(0.0);
        let looped = object.plays.is_none() && object.trim == (0.0, 0.0);
        let playing = Playing {
            length,
            place,
            started: at,
            base,
            paused: None,
            looped,
            ordinal: self.ordinal,
            last: object.trim.0 + base,
            last_gain: 0.0,
            volume: object.volume,
            mute: object.mute,
            nth: self.media_plays,
            object,
        };
        if waits {
            // A medium of no known length is over at once, so what waits for its end goes on.
            let until = match (playing.span(), playing.object.plays) {
                (_, None) => None,
                (None, Some(_)) => Some(at),
                (Some(span), Some(plays)) => Some(later(at, (span * plays - base).ceil())),
            };
            let ends = playing.object.ends;
            self.silent
                .insert(id.clone(), Silent { place, until, ends });
            self.waiting.insert(call.spid.clone(), place);
            self.tell_begin(slide, &call.spid);
            return;
        }
        self.waiting.remove(&call.spid);
        self.media_plays += 1;
        self.make_room(playing.object.kind, at);
        let gain = playing.gain(at);
        let command = PlayerCommand::Start {
            id: id.clone(),
            source: playing.object.source.clone(),
            kind: playing.object.kind,
            from: playing.last,
            gain,
            looped,
            full_screen: playing.object.full_screen,
            captions: Arc::clone(&playing.object.captions),
        };
        self.events.push(MediaEvent::Player(command));
        self.tell_begin(slide, &call.spid);
        let mut playing = playing;
        playing.last_gain = gain;
        if playing.object.ends.sounds_stopped {
            self.ending_with_sounds.insert(id.clone());
        }
        self.playing.insert(id, playing);
    }

    /// Stops `id`; `fires` sends the end of its media node. An online medium of the slide shown
    /// waits for the next press on it.
    fn stop(&mut self, id: &PlayerId, _at: u64, fires: bool) {
        let Some(stopped) = self.playing.remove(id) else {
            return;
        };
        self.ending_with_sounds.remove(id);
        if stopped.object.source.online()
            && let PlayerId::Media { slide, spid } = id
            && self.shown() == Some(*slide)
        {
            self.waiting.insert(spid.clone(), stopped.place);
        }
        self.events
            .push(MediaEvent::Player(PlayerCommand::Stop { id: id.clone() }));
        if fires {
            self.tell_end(id);
        }
    }

    /// Stops the media object of the kind `kind` started first where as many of them play as may at
    /// a time ([`most`]), its media node playing on.
    fn make_room(&mut self, kind: MediaKind, at: u64) {
        let alike = || self.playing.iter().filter(|(_, p)| p.object.kind == kind);
        if alike().count() < most(kind) {
            return;
        }
        let first = alike().min_by_key(|(_, p)| p.nth);
        if let Some(id) = first.map(|(id, _)| id.clone()) {
            self.silence(&id, at);
            self.tell_way_given();
        }
    }

    /// What came since it was last taken.
    fn take_events(&mut self) -> Vec<MediaEvent> {
        self.way_given = false;
        settled(mem::take(&mut self.events))
    }

    /// Tells that a player stopped for another one to play, unless `events` tell it already.
    fn tell_way_given(&mut self) {
        if !mem::replace(&mut self.way_given, true) {
            self.events.push(MediaEvent::GaveWay);
        }
    }

    /// Stops `id` at `at`, its media node playing on until the media would have played out.
    fn silence(&mut self, id: &PlayerId, at: u64) {
        let Some(p) = self.playing.get(id) else {
            return;
        };
        let left = p
            .span()
            .zip(p.object.plays)
            .map(|(span, plays)| span * plays - p.played(at));
        let silent = Silent {
            place: p.place,
            until: left.map(|left| later(at, left.ceil())),
            ends: p.object.ends,
        };
        self.stop(id, at, false);
        self.silent.insert(id.clone(), silent);
    }

    /// Tells that the media node of the shape `spid` of slide `slide` began.
    fn tell_begin(&mut self, slide: usize, spid: &str) {
        self.events.push(MediaEvent::Fired {
            slide,
            fired: Fired {
                spid: spid.to_owned(),
                event: TriggerEvent::MediaBegan,
            },
        });
    }

    /// Tells that the media node of `id` ended.
    fn tell_end(&mut self, id: &PlayerId) {
        if let PlayerId::Media { slide, spid } = id {
            self.events.push(MediaEvent::Fired {
                slide: *slide,
                fired: Fired {
                    spid: spid.clone(),
                    event: TriggerEvent::MediaEnded,
                },
            });
        }
    }

    /// Brings `id` to `now`: the bookmarks passed, a repeat's jump, the end, a fade's step.
    fn bring(&mut self, id: &PlayerId, now: u64) {
        let Some(p) = self.playing.get(id) else {
            return;
        };
        if p.paused.is_some() {
            return;
        }
        let PlayerId::Media { slide, spid } = id else {
            return;
        };
        let (slide, spid) = (*slide, spid.clone());
        let over = p.over(now);
        let at = p.file_at(now);
        let last = p.last;
        let looped = p.looped;
        // The bookmarks between the last update and now, across a repeat's jump.
        let wrapped = at < last;
        let end = p.span().map_or(f64::INFINITY, |s| p.object.trim.0 + s);
        let passed: Vec<String> = p
            .object
            .bookmarks
            .iter()
            .filter(|b| {
                if wrapped {
                    (b.at > last && b.at <= end) || (b.at >= p.object.trim.0 && b.at <= at)
                } else {
                    b.at > last && b.at <= at
                }
            })
            .map(|b| b.name.clone())
            .collect();
        let gain = p.gain(now);
        let last_gain = p.last_gain;
        for name in passed {
            self.events.push(MediaEvent::Fired {
                slide,
                fired: Fired {
                    spid: spid.clone(),
                    event: TriggerEvent::MediaBookmark(name),
                },
            });
        }
        if over {
            self.stop(id, now, true);
            return;
        }
        if wrapped && !looped {
            self.events.push(MediaEvent::Player(PlayerCommand::Seek {
                id: id.clone(),
                to: at,
            }));
        }
        if (gain - last_gain).abs() >= GAIN_STEP || (gain == 0.0) != (last_gain == 0.0) {
            self.events.push(MediaEvent::Player(PlayerCommand::Gain {
                id: id.clone(),
                gain,
            }));
        }
        if let Some(p) = self.playing.get_mut(id) {
            p.last = at;
            if (gain - last_gain).abs() >= GAIN_STEP || (gain == 0.0) != (last_gain == 0.0) {
                p.last_gain = gain;
            }
        }
    }
}
