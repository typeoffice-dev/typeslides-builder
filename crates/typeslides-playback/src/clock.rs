//! The media clock (`docs/design/playback.md`, 「미디어 시계」): which media plays, from which
//! point of its file and at which gain, on the show clock. The viewer tells the clock when a
//! slide, a step or a trigger click starts and when a shape's media or hyperlink is clicked;
//! the clock answers the commands for the player of decision D4 and the media events
//! (`onMediaBookmark`, `onStopAudio`) the show plan fires. Nothing the clock holds changes
//! what a position draws: a media file opening late or stalling moves no slide state.

use std::collections::BTreeMap;

use crate::LONGEST_MS;
use crate::input::{Fired, TriggerEvent};
use crate::sound::{
    Bookmark, CaptionTrack, EffectSound, MediaKind, MediaObject, MediaSource, SlideSound,
    TransitionSound,
};

/// A command of `p:cmd type="call"` to a media object (ECMA-376 Part 1, 19.5.20 and
/// [MS-PPTX]'s media commands).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaCall {
    /// `playFrom(s)`: play from `s` seconds into the file, given here in ms; `play` is
    /// `playFrom(0)`.
    PlayFrom(f64),
    /// `togglePause`: pause what plays, play what is paused or stopped.
    TogglePause,
    Pause,
    Resume,
    Stop,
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
}

/// Where in a slide's timing a media call is: a main sequence step or a trigger click.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CallPlace {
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
    /// writes as the file's length; `None` for another command.
    pub length: Option<f64>,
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
        captions: Vec<CaptionTrack>,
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
    object: MediaObject,
    /// The file's length, when a play command stated it.
    length: Option<f64>,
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
        let played = self.played(now);
        match self.span() {
            Some(span) if span > 0.0 => {
                if self.over(now) {
                    span
                } else {
                    played % span
                }
            }
            _ => played,
        }
    }

    fn file_at(&self, now: u64) -> f64 {
        self.object.trim.0 + self.in_span(now)
    }

    /// The gain at `now`: the volume times the fades over the span (docs/design/playback.md,
    /// 「소리」 「재생」).
    fn gain(&self, now: u64) -> f64 {
        if self.object.mute {
            return 0.0;
        }
        let at = self.in_span(now);
        let (fade_in, fade_out) = self.object.fade;
        let mut gain = self.object.volume;
        if fade_in > 0.0 && at < fade_in {
            gain *= at / fade_in;
        }
        if let Some(span) = self.span()
            && fade_out > 0.0
            && at > span - fade_out
        {
            gain *= ((span - at) / fade_out).max(0.0);
        }
        gain.clamp(0.0, 1.0)
    }

    fn fading(&self, now: u64) -> bool {
        if self.paused.is_some() || self.object.mute {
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

#[derive(Clone, Debug)]
struct Pending {
    at: u64,
    slide: usize,
    call: TimedCall,
}

/// The clock of one show.
#[derive(Clone, Debug, Default)]
pub struct MediaClock {
    /// The slide shown, its sound and its media calls.
    slide: Option<(usize, SlideSound, Vec<TimedCall>)>,
    /// The slides the show has entered.
    ordinal: u64,
    /// The main sequence step started last.
    step: usize,
    /// Whether the show plays recorded narrations (`p:showPr@showNarration`).
    narrations: bool,
    pending: Vec<Pending>,
    playing: BTreeMap<PlayerId, Playing>,
    /// The effect sounds playing (transition and hyperlink sounds), with whether they repeat.
    sounds: BTreeMap<PlayerId, bool>,
    /// How many effect sounds (`p:sndTgt`) the show has started.
    effect_plays: u64,
    events: Vec<MediaEvent>,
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
        self.step = 0;
        self.pending.clear();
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
        match &sound.transition {
            Some(TransitionSound::Start(effect)) => {
                self.stop_sounds();
                let id = PlayerId::Transition { slide };
                self.start_sound(id, effect);
            }
            Some(TransitionSound::Stop) => self.stop_sounds(),
            None => {}
        }
        self.slide = Some((slide, sound, calls));
    }

    /// The slide shown, `slide`, was edited: its sound and media calls are read again, and what
    /// plays plays on. A slide not shown is read when the show enters it.
    pub fn update(&mut self, slide: usize, sound: SlideSound, calls: Vec<TimedCall>) {
        if self.slide.as_ref().is_some_and(|s| s.0 == slide) {
            self.slide = Some((slide, sound, calls));
        }
    }

    /// Step `step` of the slide shown starts at `now`. A step before the one shown (the
    /// show going back) stops the slide's media first.
    pub fn step(&mut self, step: usize, now: u64) {
        let Some(slide) = self.slide.as_ref().map(|s| s.0) else {
            return;
        };
        if step < self.step {
            let ids: Vec<PlayerId> = self
                .playing
                .keys()
                .filter(|id| matches!(id, PlayerId::Media { slide: s, .. } if *s == slide))
                .cloned()
                .collect();
            for id in ids {
                self.stop(&id, now, false);
            }
        }
        self.step = step;
        self.pending
            .retain(|p| !matches!(p.call.place, CallPlace::Step(_)));
        let Some((_, _, calls)) = &self.slide else {
            return;
        };
        let due: Vec<Pending> = calls
            .iter()
            .filter(|c| c.place == CallPlace::Step(step))
            .map(|c| Pending {
                at: later(now, c.at),
                slide,
                call: c.clone(),
            })
            .collect();
        self.pending.extend(due);
    }

    /// Click `click` of trigger sequence `sequence` starts at `now`.
    pub fn trigger(&mut self, sequence: usize, click: usize, now: u64) {
        let Some((slide, _, calls)) = &self.slide else {
            return;
        };
        let slide = *slide;
        let place = CallPlace::Trigger { sequence, click };
        let due: Vec<Pending> = calls
            .iter()
            .filter(|c| c.place == place)
            .map(|c| Pending {
                at: later(now, c.at),
                slide,
                call: c.clone(),
            })
            .collect();
        self.pending.extend(due);
    }

    /// The media object `spid` of the slide shown is clicked with no trigger sequence
    /// waiting for it (`ppaction://media`): it plays or pauses.
    pub fn toggle(&mut self, spid: &str, now: u64) {
        let Some((slide, _, _)) = &self.slide else {
            return;
        };
        let call = TimedCall {
            place: CallPlace::Step(self.step),
            at: 0.0,
            spid: spid.to_owned(),
            call: MediaCall::TogglePause,
            length: None,
        };
        let slide = *slide;
        self.apply(slide, &call, now);
    }

    /// The hyperlink of shape `spid` is clicked (or, `hover`, the pointer moves onto the
    /// shape) at `now`: its sound plays, or the sound playing stops.
    pub fn link(&mut self, spid: &str, hover: bool, _now: u64) {
        let Some((slide, sound, _)) = &self.slide else {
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
        } else if self.sounds.get(id) == Some(&false) {
            self.sounds.remove(id);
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

    /// The controls stop `id` at `now`, which sends `onStopAudio` for it.
    pub fn stop_media(&mut self, id: &PlayerId, now: u64) {
        self.stop(id, now, true);
    }

    /// The controls set the volume of `id` to `volume` (0 to 1) at `now`.
    pub fn set_volume(&mut self, id: &PlayerId, volume: f64, now: u64) {
        if let Some(p) = self.playing.get_mut(id)
            && !volume.is_nan()
        {
            p.object.volume = volume.clamp(0.0, 1.0);
        }
        self.send_gain(id, now);
    }

    /// The controls mute `id`, or sound it again, at `now`.
    pub fn set_mute(&mut self, id: &PlayerId, mute: bool, now: u64) {
        if let Some(p) = self.playing.get_mut(id) {
            p.object.mute = mute;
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
        self.pending.sort_by_key(|p| p.at);
        let due = self.pending.iter().take_while(|p| p.at <= now).count();
        let calls: Vec<Pending> = self.pending.drain(..due).collect();
        for p in calls {
            // A call is applied at its own time, so a play that came between two frames
            // starts where it would have.
            self.apply(p.slide, &p.call, p.at);
        }
        let ids: Vec<PlayerId> = self.playing.keys().cloned().collect();
        for id in ids {
            self.bring(&id, now);
        }
        std::mem::take(&mut self.events)
    }

    /// When the clock has something to answer next after `now`: a call, an end, a bookmark
    /// or a fade's next step. `None` when nothing is due.
    #[must_use]
    pub fn next_change(&self, now: u64) -> Option<u64> {
        let mut next = self.pending.iter().map(|p| p.at).min();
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
                volume: p.object.volume,
                mute: p.object.mute,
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
        std::mem::take(&mut self.events)
    }

    fn start_sound(&mut self, id: PlayerId, effect: &EffectSound) {
        self.sounds.insert(id.clone(), effect.looped);
        self.events.push(MediaEvent::Player(PlayerCommand::Start {
            id,
            source: effect.source.clone(),
            kind: MediaKind::Audio,
            from: 0.0,
            gain: 1.0,
            looped: effect.looped,
            full_screen: false,
            captions: Vec::new(),
        }));
    }

    fn stop_sounds(&mut self) {
        for (id, _) in std::mem::take(&mut self.sounds) {
            self.events
                .push(MediaEvent::Player(PlayerCommand::Stop { id }));
        }
    }

    fn apply(&mut self, slide: usize, call: &TimedCall, at: u64) {
        match call.call {
            MediaCall::Sound => {
                let effect = self
                    .slide
                    .as_ref()
                    .and_then(|(_, sound, _)| sound.effect_sounds.get(&call.spid).cloned());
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
                return;
            }
            _ => {}
        }
        let id = PlayerId::Media {
            slide,
            spid: call.spid.clone(),
        };
        let paused = self.playing.get(&id).map(|p| p.paused.is_some());
        match (call.call, paused) {
            (MediaCall::PlayFrom(from), _) => self.play(slide, call, from, at),
            (MediaCall::TogglePause, None) => self.play(slide, call, 0.0, at),
            (MediaCall::TogglePause, Some(paused)) => self.set_paused(&id, !paused, at),
            (MediaCall::Pause, Some(_)) => self.set_paused(&id, true, at),
            (MediaCall::Resume, Some(_)) => self.set_paused(&id, false, at),
            (MediaCall::Stop, Some(_)) => self.stop(&id, at, true),
            (MediaCall::Pause | MediaCall::Resume | MediaCall::Stop, None) => {}
            (MediaCall::Seek(to), Some(_)) => self.seek(&id, to, at),
            (MediaCall::Seek(_), None) | (MediaCall::Sound | MediaCall::StopSounds, _) => {}
        }
    }

    fn play(&mut self, slide: usize, call: &TimedCall, from: f64, at: u64) {
        let Some((_, sound, calls)) = &self.slide else {
            return;
        };
        // A command other than a play states no length: a play command of the same media does.
        let length = call.length.or_else(|| {
            calls
                .iter()
                .filter(|c| c.spid == call.spid)
                .find_map(|c| c.length)
        });
        let Some(object) = sound.media.get(&call.spid).cloned() else {
            return;
        };
        if object.narration && !self.narrations {
            return;
        }
        let id = PlayerId::Media {
            slide,
            spid: call.spid.clone(),
        };
        if self.playing.contains_key(&id) {
            self.stop(&id, at, false);
        }
        let base = (from.max(object.trim.0) - object.trim.0).max(0.0);
        let looped = object.plays.is_none() && object.trim == (0.0, 0.0);
        let playing = Playing {
            length,
            started: at,
            base,
            paused: None,
            looped,
            ordinal: self.ordinal,
            last: object.trim.0 + base,
            last_gain: 0.0,
            object,
        };
        let gain = playing.gain(at);
        let command = PlayerCommand::Start {
            id: id.clone(),
            source: playing.object.source.clone(),
            kind: playing.object.kind,
            from: playing.last,
            gain,
            looped,
            full_screen: playing.object.full_screen,
            captions: playing.object.captions.clone(),
        };
        self.events.push(MediaEvent::Player(command));
        let mut playing = playing;
        playing.last_gain = gain;
        self.playing.insert(id, playing);
    }

    /// Stops `id`; `fires` sends `onStopAudio` for it.
    fn stop(&mut self, id: &PlayerId, _at: u64, fires: bool) {
        if self.playing.remove(id).is_none() {
            return;
        }
        self.events
            .push(MediaEvent::Player(PlayerCommand::Stop { id: id.clone() }));
        if fires && let PlayerId::Media { slide, spid } = id {
            self.events.push(MediaEvent::Fired {
                slide: *slide,
                fired: Fired {
                    spid: spid.clone(),
                    event: TriggerEvent::MediaStopped,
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
