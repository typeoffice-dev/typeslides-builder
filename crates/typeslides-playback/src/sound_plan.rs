//! The sounds of a show on its slides' time (`docs/design/playback.md`, 「소리」): which sounds of
//! each slide start by the time of its steps, when, and how long they play. Where one plays on the
//! axis of a show is counted from there ([`ShowAxis::media`](crate::ShowAxis::media)), so a sound
//! that goes on through other slides leaves those as they are.

use std::collections::BTreeMap;
use std::mem;
use std::sync::Arc;

use typeslides_model::deck::Deck;

use crate::clock::{CallPlace, MediaCall, media_calls};
use crate::slide_timing::SlideTiming;
use crate::sound::{MediaKind, MediaObject, SlideSound};

/// A sound that starts by itself at a time of one of its slide's steps.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedSound {
    pub object: MediaObject,
    /// The step it starts in, and when from the step's start, in ms.
    pub step: usize,
    pub at: f64,
    /// How far into its trimmed part it starts, in ms.
    pub into: f64,
    /// The file's length in ms, as the deck states it; `None` when it does not.
    pub length: Option<f64>,
}

impl PlannedSound {
    /// The length of the part the trim leaves, in ms.
    #[must_use]
    pub fn part(&self) -> Option<f64> {
        let (start, end) = self.object.trim;
        self.length.map(|length| (length - start - end).max(0.0))
    }

    /// How long it plays from its start until it has played out, in ms; `None` for one that
    /// repeats until it is stopped, or of a length nobody stated.
    #[must_use]
    pub fn lasts(&self) -> Option<f64> {
        Some((self.part()? * self.object.plays? - self.into).max(0.0))
    }

    /// Where in its file it stands `played` ms after its start and its gain there, 0 to 1; `None`
    /// once it has played out.
    #[must_use]
    pub fn heard(&self, played: f64) -> Option<(f64, f64)> {
        if self.lasts().is_some_and(|lasts| played >= lasts) {
            return None;
        }
        let part = self.part();
        let at = self.object.in_part(self.into + played, part);
        let gain = self.object.gain_at(self.object.loudness(), at, part);
        Some((self.object.trim.0 + at, gain))
    }

    /// The sounds of slide `index` of `deck` that start by the time of its steps, in timing order.
    /// A recorded narration is no sound of the slide's, and one that starts on a click on its
    /// picture has no time of its own.
    #[must_use]
    pub fn of(deck: &Deck, index: usize) -> Vec<Self> {
        let mut sounds = SlideSound::read(deck, index).media;
        sounds.retain(|_, object| object.kind == MediaKind::Audio && !object.narration);
        if sounds.is_empty() {
            return Vec::new();
        }
        let timing = SlideTiming::read(deck, index, None);
        media_calls(&timing.timeline)
            .into_iter()
            .filter_map(|call| {
                let step = match call.place {
                    CallPlace::Slide => 0,
                    CallPlace::Step(step) => step,
                    CallPlace::Trigger { .. } => return None,
                };
                let MediaCall::PlayFrom(from) = call.call else {
                    return None;
                };
                // The first command that plays it is the one it starts by.
                let object = Arc::unwrap_or_clone(sounds.remove(&call.spid)?);
                let into = (from - object.trim.0).max(0.0);
                Some(Self {
                    step,
                    at: call.at,
                    into,
                    length: call.length.filter(|length| *length > UNSTATED),
                    object,
                })
            })
            .collect()
    }
}

/// The length of a play command that states none, in ms: the least a command lasts.
const UNSTATED: f64 = 1.0;

/// The sounds of every slide of a deck. An edit reads those of the slides it changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundPlan {
    /// Each slide's key and its sounds, in the order of the deck.
    slides: Vec<(String, Vec<PlannedSound>)>,
}

impl SoundPlan {
    /// The sounds of every slide of `deck`.
    #[must_use]
    pub fn new(deck: &Deck) -> Self {
        let read = |(index, key): (usize, &String)| (key.clone(), PlannedSound::of(deck, index));
        let keys = deck.slides.iter().map(|slide| &slide.key);
        Self {
            slides: keys.enumerate().map(read).collect(),
        }
    }

    /// Follows an edit to its deck, now `deck`: the slides `changed` names by their keys are read
    /// again, and every other keeps its sounds wherever it stands now. Whether any sound changed,
    /// or the slides moved.
    pub fn follow(&mut self, deck: &Deck, changed: impl Fn(&str) -> bool) -> bool {
        let standing = self.slides.len() == deck.slides.len()
            && (self.slides.iter().zip(&deck.slides)).all(|((key, _), slide)| *key == slide.key);
        if standing {
            let mut any = false;
            for (index, (key, sounds)) in self.slides.iter_mut().enumerate() {
                if changed(key) {
                    let read = PlannedSound::of(deck, index);
                    any |= *sounds != read;
                    *sounds = read;
                }
            }
            return any;
        }
        let mut kept: BTreeMap<String, Vec<PlannedSound>> =
            mem::take(&mut self.slides).into_iter().collect();
        self.slides = (deck.slides.iter().enumerate())
            .map(|(index, slide)| {
                let sounds = (kept.remove(&slide.key))
                    .filter(|_| !changed(&slide.key))
                    .unwrap_or_else(|| PlannedSound::of(deck, index));
                (slide.key.clone(), sounds)
            })
            .collect();
        true
    }

    /// The sounds of the slide at `index` of the deck.
    #[must_use]
    pub fn slide(&self, index: usize) -> &[PlannedSound] {
        self.slides.get(index).map_or(&[], |(_, sounds)| sounds)
    }

    /// Every sound with the place of its slide in the deck and its own among the slide's.
    pub fn sounds(&self) -> impl Iterator<Item = (usize, usize, &PlannedSound)> {
        (self.slides.iter().enumerate()).flat_map(|(index, (_, sounds))| {
            (sounds.iter().enumerate()).map(move |(at, sound)| (index, at, sound))
        })
    }
}
