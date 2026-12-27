//! The timelines a show holds: the slide it shows, the ones before and after it and the
//! presenter view's next one, at most [`HELD`], whatever the deck's size. A slide's timeline is
//! read when first asked for and kept until it is the one asked for longest ago; an edit to a
//! slide drops its timeline, which the next request reads again.

use std::sync::Arc;

use typeslides_model::deck::Deck;

use crate::{PlaybackError, ShowPlan, SlideTimeline};

/// The most timelines [`Timelines`] holds.
pub const HELD: usize = 4;

/// The timelines a show holds, by slide key, the one asked for last at the end.
#[derive(Clone, Debug, Default)]
pub struct Timelines {
    held: Vec<(String, Arc<SlideTimeline>)>,
    seed: u64,
    /// Whether the timelines draw the slides' recorded strokes along their times.
    recorded: bool,
}

impl Timelines {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The timelines of a show whose `rand` draws for `seed` ([`SlideTimeline::with_seed`]).
    #[must_use]
    pub fn seeded(seed: u64) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }

    /// Reads the timelines with the slides' recorded strokes from now on, or without: a show
    /// that plays the recorded times draws the strokes along them
    /// ([`SlideTimeline::with_recorded_ink`]). A change drops the timelines held.
    pub fn set_recorded(&mut self, recorded: bool) {
        if self.recorded != recorded {
            self.recorded = recorded;
            self.held.clear();
        }
    }

    /// The timeline of the slide at `index` of `deck`, read when not held.
    ///
    /// # Errors
    ///
    /// [`PlaybackError::NoSlide`] when the deck has no slide at `index`.
    pub fn get(&mut self, deck: &Deck, index: usize) -> Result<Arc<SlideTimeline>, PlaybackError> {
        self.held_or(deck, index, || SlideTimeline::read(deck, index))
    }

    /// [`Timelines::get`] for a show that plays by `plan`, read with it when not held
    /// ([`ShowPlan::timeline`]).
    ///
    /// # Errors
    ///
    /// [`PlaybackError::NoSlide`] when the deck has no slide at `index`.
    pub fn planned(
        &mut self,
        deck: &Deck,
        plan: &ShowPlan,
        index: usize,
    ) -> Result<Arc<SlideTimeline>, PlaybackError> {
        self.held_or(deck, index, || plan.timeline(deck, index))
    }

    /// The timeline held for the slide at `index` of `deck`, else the one `read` answers.
    fn held_or(
        &mut self,
        deck: &Deck,
        index: usize,
        read: impl FnOnce() -> Result<SlideTimeline, PlaybackError>,
    ) -> Result<Arc<SlideTimeline>, PlaybackError> {
        let key = deck
            .slides
            .get(index)
            .ok_or(PlaybackError::NoSlide(index))?
            .key
            .as_str();
        if let Some(at) = self.held.iter().position(|(k, _)| k == key) {
            let entry = self.held.remove(at);
            let timeline = entry.1.clone();
            self.held.push(entry);
            return Ok(timeline);
        }
        let read = read()?.with_seed(self.seed);
        let timeline = Arc::new(match self.recorded {
            true => read.with_recorded_ink(deck, index),
            false => read,
        });
        self.held.push((key.to_owned(), timeline.clone()));
        if self.held.len() > HELD {
            self.held.remove(0);
        }
        Ok(timeline)
    }

    /// Drops the timeline of the slide keyed `key`: the slide was edited.
    pub fn invalidate(&mut self, key: &str) {
        self.held.retain(|(k, _)| k != key);
    }

    /// Drops the timelines `edited` names: an edit to a layout or a master changes the boxes of
    /// the placeholders of the slides that use it.
    pub fn invalidate_where(&mut self, mut edited: impl FnMut(&str) -> bool) {
        self.held.retain(|(k, _)| !edited(k));
    }

    /// How many timelines are held.
    #[must_use]
    pub fn held(&self) -> usize {
        self.held.len()
    }
}
