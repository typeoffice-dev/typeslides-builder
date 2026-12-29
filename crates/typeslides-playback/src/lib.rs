//! Slide show playback (`docs/design/playback.md`): a slide's timing tree read into click
//! steps, the state of its shapes at a step and a time, that state drawn as a display list,
//! the transition between two slides composed as one display list, and the show's order and
//! moves.
//!
//! [`SlideTimeline`] reads one slide: its steps, trigger sequences and the shapes they
//! target. [`play`] draws a position of it from the display list `typeslides-render` drew of
//! the slide at rest, which every backend then draws; nothing of the slide is drawn again.
//! [`transition`] composes the outgoing and the incoming slide's pictures at a time into the
//! transition. [`ShowPlan`] holds the deck's show settings and each slide's steps, and answers
//! where an input moves the show; [`Timelines`] holds the timelines a show needs near the
//! slide it shows, at most four. [`SlideTimeline::clips`] lays a slide's effects along the time of
//! their steps and [`ShowAxis`] the slides of a show side by side, for a view that draws time.
//!
//! Determinism: every answer is a function of the deck, its fonts and the position, times are
//! whole milliseconds, curves and turns use `libm`, maps are ordered, patterns come from fixed
//! tables or from PowerPoint's own recurrence started afresh, and `rand` from a sequence seeded by the caller (seed 0 unless a viewer gives a show its own). The crate reads no clock and starts no thread, so
//! it builds for `wasm32-unknown-unknown` and the same position draws the same pixels on every
//! target.
//!
//! Embedding API: an app that plays a deck's show in its own interface
//! (`docs/design/embedding.md`) uses [`ShowPlan`], [`Position`], [`Input`], [`SlideTimeline`],
//! [`Timelines`], [`At`], [`play`] and [`transition`], kept across releases and changed only with
//! an entry in this crate's `CHANGELOG.md`.
//!
//! Live editing: a timeline depends on its slide alone (its timing tree and the boxes of the
//! shapes it targets), so an edit re-reads the edited slide's timeline, in time proportional
//! to that slide's time nodes; the other slides' timelines and every shape's drawn group are
//! reused ([`Timelines::invalidate`], [`ShowPlan::update`]).

// A slide's timing trees reach the schema's math types, whose auto traits nest past the default.
#![recursion_limit = "256"]

mod alone;
mod animated;
mod apply;
mod axis;
mod between;
mod bounce;
mod cache;
mod captions;
mod cards;
mod clips;
mod clock;
pub mod colour;
mod course;
mod ease;
mod ends;
mod error;
pub mod filter;
mod fitted;
mod flip;
pub mod formula;
mod graphic;
mod honeycomb;
mod input;
mod lanes;
mod laser;
mod layers;
mod masks;
mod media_length;
mod morph;
mod mosaic;
mod motion;
mod noise;
mod path;
mod placeholders;
mod places;
mod planes;
mod recorded;
mod recorded_ink;
mod redraw;
mod ripple;
mod route;
mod settings;
mod sheets;
mod show;
mod shred;
mod slide_timing;
mod soft;
mod solid;
mod sound;
mod sound_plan;
mod stage;
mod standing;
mod state;
mod summary;
mod targets;
mod texture;
mod time;
mod timeline;
pub mod transition;
mod travel;
mod vortex;

#[cfg(test)]
mod axis_tests;
#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod behaviour_tests;
#[cfg(test)]
mod bound_tests;
#[cfg(test)]
mod chain_tests;
#[cfg(test)]
mod clips_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod colour_tests;
#[cfg(test)]
mod condition_tests;
#[cfg(test)]
mod container_tests;
#[cfg(test)]
mod copies_tests;
#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod graphic_tests;
#[cfg(test)]
mod growth_tests;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod model3d_tests;
#[cfg(test)]
mod morph_line_tests;
#[cfg(test)]
mod morph_paint_tests;
#[cfg(test)]
mod morph_picture_tests;
#[cfg(test)]
mod morph_tests;
#[cfg(test)]
mod morph_turning_tests;
#[cfg(test)]
mod morph_words_tests;
#[cfg(test)]
mod mosaic_tests;
#[cfg(test)]
mod online_tests;
#[cfg(test)]
mod onward_tests;
#[cfg(test)]
mod paragraph_tests;
#[cfg(test)]
mod piece_tests;
#[cfg(test)]
mod placeholder_tests;
#[cfg(test)]
mod planes_tests;
#[cfg(test)]
mod rand_tests;
#[cfg(test)]
mod ripple_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod sequence_start_tests;
#[cfg(test)]
mod shared_tests;
#[cfg(test)]
mod stage_tests;
#[cfg(test)]
mod started_tests;
#[cfg(test)]
mod target_kinds_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod timing_tests;
#[cfg(test)]
mod transition_tests;
#[cfg(test)]
mod tree_tests;
#[cfg(test)]
mod unit_tests;
#[cfg(test)]
mod wide_tests;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_draw::DisplayList;
use typecore_font::FontFace;
use typeslides_model::deck::Deck;
use typeslides_model::effects::{self, EffectStep};
use typeslides_model::schema::p;
use typeslides_render::{GraphicPartBox, RenderOptions, Rendered, TextRangeBox, slide_size};

pub use animated::{ANIMATION_BUDGET, ANIMATIONS_BUDGET, Animated};
pub use axis::{AxisScale, MediaRun, Passed, Piece, PieceKind, Segment, ShowAxis, Stretch};
pub use between::{SlidePicture, transition_into, transition_into_as, transition_into_redrawn};
pub use cache::{HELD, Timelines};
pub use captions::{Cue, Cues};
pub use clips::{Clip, ClipEnd, GroupClips, Length, Pass, SlideClips, StepClips};
pub use clock::{
    CallPlace, MediaCall, MediaClock, MediaEvent, MediaState, PlayerCommand, PlayerId, TimedCall,
};
pub use course::Course;
pub use error::{PlaybackError, Skipped};
pub use input::{Fired, TriggerEvent};
pub use lanes::{Taken, pack};
pub use laser::LaserTraces;
pub use media_length::narration_end;
pub use motion::{advances_after, has_motion};
pub use path::{path_line, path_moments};
pub use places::{Places, WayBack};
use recorded_ink::RecordedInk;
pub use redraw::{Redraw, Redrawing, SlideRedraw};
pub use route::Route;
pub use settings::{ShowSettings, ShowSetup, ShowSlides};
pub use show::{Followed, Input, Position, ShowKind, ShowPlan, named_custom_shows};
use slide_timing::SlideTiming;
pub use sound::{
    Bookmark, CaptionTrack, EffectSound, LinkFeedback, MediaEnds, MediaKind, MediaObject,
    MediaSource, SlideSound, TransitionSound,
};
pub use sound_plan::{PlannedSound, SoundPlan};
pub use stage::{Heard, MediaCue};
use state::LeftOut;
pub use state::{ActiveFilter, At, ShapeState, SlideState, Style, TriggerAt};
pub use summary::SlideSummary;
use targets::Groups;
pub use targets::{DrawnParts, Rest, Target};
use time::NEVER;
use timeline::Timeline;
pub use timeline::Unplayed;
use transition::Transition;
pub use transition::{
    MorphOption, TransitionKind, random_choices, random_pick, stated_duration, transition,
};

/// A picture the backends draw: a display list and the faces its glyph runs name, index for
/// index with its face table.
#[derive(Clone, Debug)]
pub struct Frame {
    pub list: DisplayList,
    pub faces: Vec<Arc<FontFace>>,
    /// Where each paragraph drawn in a group of its own stands
    /// ([`RenderOptions::text_ranges`]): what an effect on a range of a shape's paragraphs
    /// moves. Empty for a picture the playback composed.
    ///
    /// [`RenderOptions::text_ranges`]: typeslides_render::RenderOptions::text_ranges
    pub text_ranges: Vec<TextRangeBox>,
    /// The groups each chart's points and background runs and each shape's background are drawn in
    /// ([`RenderOptions::graphic_parts`]): what a build shows part by part. Empty for a picture
    /// the playback composed.
    ///
    /// [`RenderOptions::graphic_parts`]: typeslides_render::RenderOptions::graphic_parts
    pub graphic_parts: Vec<GraphicPartBox>,
}

impl Frame {
    /// The slide at rest `rendered` drew. A slide whose paragraph builds are to play is drawn
    /// with [`RenderOptions::text_ranges`].
    ///
    /// [`RenderOptions::text_ranges`]: typeslides_render::RenderOptions::text_ranges
    #[must_use]
    pub fn at_rest(rendered: Rendered) -> Self {
        Self {
            list: rendered.list,
            faces: rendered.faces.as_slice().to_vec(),
            text_ranges: rendered.text_ranges,
            graphic_parts: rendered.graphic_parts,
        }
    }

    /// What it holds in groups of their own beside its shapes.
    pub(crate) fn parts(&self) -> DrawnParts<'_> {
        DrawnParts {
            text: &self.text_ranges,
            graphic: &self.graphic_parts,
        }
    }

    /// A picture of `like`'s size filled black: what a show that comes from no slide changes
    /// into its first slide from, as PowerPoint 16.114's movie of a deck plays the first
    /// slide's transition from black.
    ///
    /// # Errors
    ///
    /// [`PlaybackError::Draw`] when `like`'s size cannot hold a picture.
    pub fn black(like: &Frame) -> Result<Self, PlaybackError> {
        let bounds = like.list.bounds();
        let mut list = DisplayList::new(bounds.width, bounds.height)?;
        list.items.push(layers::black(bounds)?);
        Ok(Self {
            list,
            faces: Vec::new(),
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        })
    }
}

/// A drawn position, and what of it is drawn approximately.
#[derive(Clone, Debug)]
pub struct Played {
    pub frame: Frame,
    /// The elements the position could not draw, which are left out or drawn as they rest.
    pub skipped: Vec<Skipped>,
    /// What the position draws other than as PowerPoint does: an unmeasured filter or
    /// transition, a `rand` formula.
    pub approximated: Vec<Unplayed>,
}

/// What changes next after a position, for a viewer to ask for its next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextChange {
    /// Something moves: draw the next frame.
    Moving,
    /// Nothing moves until this time into the step.
    At(u32),
    /// Nothing more happens in the step.
    Settled,
}

/// One slide's timing, read once and asked for every position of the slide.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideTimeline {
    timing: SlideTiming,
    /// The slide's own effects by their steps, the main sequence's first.
    effects: Vec<EffectStep>,
    targets: BTreeMap<String, Target>,
    /// The elements of the slide's own shape tree, which a morph into or out of it pairs.
    elements: Vec<morph::Element>,
    size: (f64, f64),
    /// The show's seed `rand` draws from ([`SlideTimeline::with_seed`]).
    seed: u64,
    /// Whether the slide is entered by a morph, which moves the words or letters of both slides one
    /// by one (`docs/design/playback.md`, 「모핑」).
    morph_units: bool,
    /// The strokes drawn along the slide's recording ([`SlideTimeline::with_recorded_ink`]).
    ink: RecordedInk,
}

impl SlideTimeline {
    /// The timeline of the slide at `index` of `deck`.
    ///
    /// # Errors
    ///
    /// [`PlaybackError::NoSlide`] when the deck has no slide at `index`.
    pub fn read(deck: &Deck, index: usize) -> Result<Self, PlaybackError> {
        Self::with_timing(deck, index, None)
    }

    /// The timeline of the slide at `index` of `deck`, its timing taken from `timing` where the show
    /// has read it.
    pub(crate) fn with_timing(
        deck: &Deck,
        index: usize,
        timing: Option<&SlideTiming>,
    ) -> Result<Self, PlaybackError> {
        let slide = deck
            .slides
            .get(index)
            .ok_or(PlaybackError::NoSlide(index))?;
        let mut targets = targets::targets(deck, index);
        let elements = morph::elements(deck, index, &targets);
        let inherited = targets::inherited(deck, index);
        let timing = timing.cloned();
        let timing = timing.unwrap_or_else(|| SlideTiming::read(deck, index, inherited.as_ref()));
        targets.extend(inherited.map(|shown| shown.targets).unwrap_or_default());
        let morph_units = matches!(
            Transition::into_slide(deck, slide).map(|t| t.kind),
            Some(TransitionKind::Morph(_))
        );
        Ok(Self {
            timing,
            effects: effect_steps(slide.slide.timing.as_deref()),
            elements,
            morph_units,
            targets,
            size: slide_size(deck),
            seed: 0,
            ink: RecordedInk::default(),
        })
    }

    /// The timeline of the effect whose time node is `node` on the slide at `index` alone, as
    /// PowerPoint 16.114 previews an effect it has just applied (measured): step 1 plays it at
    /// once, and the slide's other effects are left out, so their shapes stand as the slide
    /// draws them without effects. `None` when the slide's timing has no such effect.
    ///
    /// # Errors
    ///
    /// [`PlaybackError::NoSlide`] when the deck has no slide at `index`.
    pub fn effect_alone(
        deck: &Deck,
        index: usize,
        node: i64,
    ) -> Result<Option<Self>, PlaybackError> {
        Self::cut(deck, index, |timing| alone::alone(timing, node))
    }

    /// The timeline of the sequence the effect whose time node is `node` plays in, whole, on the
    /// slide at `index`, as PowerPoint 16.114 plays from an effect a trigger starts (measured):
    /// the slide's own sequence and those of other triggers are left out, so a shape one of them
    /// takes out or brings in stands as the slide draws it without effects. `None` when the
    /// slide's timing has no such effect.
    ///
    /// # Errors
    ///
    /// [`PlaybackError::NoSlide`] when the deck has no slide at `index`.
    pub fn sequence_alone(
        deck: &Deck,
        index: usize,
        node: i64,
    ) -> Result<Option<Self>, PlaybackError> {
        Self::cut(deck, index, |timing| alone::sequence(timing, node))
    }

    /// The timeline of what `part` leaves of the timing of the slide at `index`.
    fn cut(
        deck: &Deck,
        index: usize,
        part: impl Fn(&p::SlideTiming) -> Option<p::SlideTiming>,
    ) -> Result<Option<Self>, PlaybackError> {
        let slide = deck
            .slides
            .get(index)
            .ok_or(PlaybackError::NoSlide(index))?;
        let Some(timing) = slide.slide.timing.as_deref().and_then(part) else {
            return Ok(None);
        };
        let effects = effect_steps(Some(&timing));
        let timing = SlideTiming::alone(deck, index, &timing);
        let targets = targets::targets(deck, index);
        let elements = morph::elements(deck, index, &targets);
        Ok(Some(Self {
            timing,
            effects,
            elements,
            morph_units: false,
            targets,
            size: slide_size(deck),
            seed: 0,
            ink: RecordedInk::default(),
        }))
    }

    /// This timeline with `rand` drawing for the show seeded `seed`. A timeline read draws for
    /// seed 0, so a render, a check and a test draw the same values every time; a viewer gives
    /// each show a seed of its own, as PowerPoint draws other values in every show.
    #[must_use]
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// This timeline with the strokes recorded on the slide, the one at `index` of `deck` it was
    /// read from, drawn along the times they were drawn at, up to how far a position says the
    /// recording has played ([`At::recorded`]): for a show that plays the recorded times. A
    /// timeline read draws every stroke whole at every position. Reads the slide's ink action
    /// files, in time proportional to the points of its recorded strokes.
    #[must_use]
    pub fn with_recorded_ink(mut self, deck: &Deck, index: usize) -> Self {
        self.ink = RecordedInk::of(deck, index);
        self
    }

    /// The keys of the groups that draw the strokes the timeline draws along their times.
    pub fn recorded_keys(&self) -> impl Iterator<Item = &str> {
        self.ink.keys()
    }

    /// Whether every recorded stroke is drawn whole at `at`.
    #[must_use]
    pub fn strokes_whole(&self, at: &At) -> bool {
        at.recorded
            .is_none_or(|shown| self.ink.next(shown).is_none())
    }

    /// How many steps the slide has: step 0 (what plays when it starts, possibly nothing)
    /// and one per click.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.timing.timeline.steps.len()
    }

    /// When step `step` has settled, in whole ms from its start (rounded up); `None` when one
    /// of its behaviours plays until something else ends it, or there is no such step.
    #[must_use]
    pub fn step_end(&self, step: usize) -> Option<u32> {
        let end = self.timing.timeline.steps.get(step)?.end?;
        Some(ms(end))
    }

    /// The slide's own effects along the time of the steps they play in, each in its start group
    /// (`docs/design/playback.md`, 「시작 묶음과 클립」).
    #[must_use]
    pub fn clips(&self) -> SlideClips {
        SlideClips::of(&self.effects, &self.timing.timeline)
    }

    /// The media calls of the slide's timing (`p:cmd type="call"`), in timing order: those of its
    /// steps, those that play beside its sequences, and those of its trigger sequences.
    #[must_use]
    pub fn media_calls(&self) -> Vec<TimedCall> {
        clock::media_calls(&self.timing.timeline)
    }

    /// The shapes whose event starts a trigger sequence, by sequence.
    #[must_use]
    pub fn trigger_shapes(&self) -> Vec<&str> {
        self.timing
            .timeline
            .triggers
            .iter()
            .map(|t| t.shape.as_str())
            .collect()
    }

    /// The event each trigger sequence starts on, by sequence.
    #[must_use]
    pub fn trigger_events(&self) -> Vec<&TriggerEvent> {
        self.timing
            .timeline
            .triggers
            .iter()
            .map(|t| &t.event)
            .collect()
    }

    /// Whether an effect of the slide targets a range of a shape's paragraphs: its slide at
    /// rest is then drawn with [`RenderOptions::text_ranges`], which the range is drawn by.
    ///
    /// [`RenderOptions::text_ranges`]: typeslides_render::RenderOptions::text_ranges
    #[must_use]
    pub fn draws_text_ranges(&self) -> bool {
        !self.timing.timeline.ranges.is_empty() || self.draws_text_units()
    }

    /// Whether an effect of the slide targets words or letters of a shape's text (`p:iterate`,
    /// `p:charRg`): its slide at rest is then drawn with [`RenderOptions::text_units`] as well.
    ///
    /// [`RenderOptions::text_units`]: typeslides_render::RenderOptions::text_units
    #[must_use]
    pub fn draws_text_units(&self) -> bool {
        !self.timing.timeline.units.is_empty()
    }

    /// `options` with the text and chart grouping the slide's effects target turned on
    /// ([`SlideTimeline::draws_text_ranges`], [`SlideTimeline::draws_text_units`],
    /// [`SlideTimeline::draws_graphic_parts`]): what its slide at rest is drawn with for the
    /// show. A slide whose effects target no part of a shape's text or of a chart keeps
    /// `options` as they are, so its drawing at rest does not change.
    #[must_use]
    pub fn drawing<'o>(&self, options: &RenderOptions<'o>) -> RenderOptions<'o> {
        let morphs = self.morph_units && self.holds_text();
        RenderOptions {
            text_ranges: options.text_ranges || self.draws_text_ranges() || self.morph_units,
            text_units: options.text_units || self.draws_text_units() || morphs,
            graphic_parts: options.graphic_parts || self.draws_graphic_parts(),
            ..*options
        }
    }

    /// Whether a shape of the slide's own tree holds text, which a morph moves word by word.
    fn holds_text(&self) -> bool {
        self.elements.iter().any(|e| !e.text.is_empty())
    }

    /// Whether the slide is entered by a morph: its words and letters, and those of the slide
    /// before it, are drawn apart for the change ([`Self::drawing_into`]).
    #[must_use]
    pub fn morphs_units(&self) -> bool {
        self.morph_units
    }

    /// [`Self::drawing`] for the slide as the outgoing side of the change into the slide whose
    /// timeline is `into`: a morph into it moves this slide's words or letters too, and the outline
    /// of a shape over what the shape casts, so they are drawn apart. The slide's drawing at rest for any other change stays [`Self::drawing`]'s. An
    /// edit to `into`'s transition changes what this answers, and a host that keeps drawings by the
    /// options they were drawn with draws this slide again once, at the next change into `into`.
    #[must_use]
    pub fn drawing_into<'o>(
        &self,
        options: &RenderOptions<'o>,
        into: &SlideTimeline,
    ) -> RenderOptions<'o> {
        let own = self.drawing(options);
        let morphs = into.morph_units && self.holds_text();
        RenderOptions {
            text_ranges: own.text_ranges || into.morph_units,
            text_units: own.text_units || morphs,
            ..own
        }
    }

    /// How many clicks trigger sequence `sequence` (in the order [`Self::trigger_shapes`] lists
    /// them) plays; `None` when the slide has no such sequence.
    #[must_use]
    pub fn trigger_clicks(&self, sequence: usize) -> Option<usize> {
        let sequence = self.timing.timeline.triggers.get(sequence);
        sequence.map(|t| t.clicks.len())
    }

    /// Whether an effect of the slide targets a part of a chart or a shape's background: its slide
    /// at rest is then drawn with [`RenderOptions::graphic_parts`], which the part is drawn by.
    ///
    /// [`RenderOptions::graphic_parts`]: typeslides_render::RenderOptions::graphic_parts
    #[must_use]
    pub fn draws_graphic_parts(&self) -> bool {
        !self.timing.timeline.graphics.is_empty()
    }

    /// The shapes the slide's effects can target, by `p:cNvPr@id`.
    #[must_use]
    pub fn targets(&self) -> &BTreeMap<String, Target> {
        &self.targets
    }

    /// What of the slide's timing the playback reads and does not play. What it does not play only
    /// once something has come on the slide is in the state of the positions after that
    /// ([`SlideState::approximated`]).
    #[must_use]
    pub fn unplayed(&self) -> &[Unplayed] {
        &self.timing.timeline.unplayed
    }

    /// The state of the slide's shapes at `at`. A range of a shape's paragraphs is left out:
    /// its box is the one the slide's drawing gives it ([`SlideTimeline::state_in`]).
    #[must_use]
    pub fn state(&self, at: &At) -> SlideState {
        let timeline = self.timing.at(at.course.as_ref());
        self.state_over(&timeline, &self.targets, Vec::new(), at)
    }

    /// The state at `at` of the slide's shapes and of the ranges of their paragraphs `rest`,
    /// the slide at rest, draws in groups of their own.
    #[must_use]
    pub fn state_in(&self, rest: &Frame, at: &At) -> SlideState {
        let timeline = self.timing.at(at.course.as_ref());
        let (targets, missing) = self.targets_in(&timeline, rest.parts());
        self.state_over(&timeline, &targets, missing, at)
    }

    /// The state at `at` of `targets`, which `timeline` names, with `missing` and what `timeline`
    /// reports of what has come on the slide among what is approximated.
    fn state_over(
        &self,
        timeline: &Timeline,
        targets: &BTreeMap<String, Target>,
        missing: Vec<Unplayed>,
        at: &At,
    ) -> SlideState {
        let mut state = state::state(timeline, targets, self.size, self.seed, at);
        if !(missing.is_empty() && timeline.arisen.is_empty()) {
            state.approximated.extend(missing);
            state.approximated.extend(timeline.arisen.iter().cloned());
            state.approximated.sort();
            state.approximated.dedup();
        }
        state
    }

    /// The shapes the slide's effects target and the ranges of their paragraphs its drawing at
    /// rest holds as `parts`, and a report of each range it does not draw apart. `timeline` is the
    /// one the position is played from: what plays on the lines of a range is counted in it.
    fn targets_in<'s>(
        &'s self,
        timeline: &Timeline,
        parts: DrawnParts<'_>,
    ) -> (Cow<'s, BTreeMap<String, Target>>, Vec<Unplayed>) {
        if timeline.ranges.is_empty() && timeline.units.is_empty() && timeline.graphics.is_empty() {
            return (Cow::Borrowed(&self.targets), Vec::new());
        }
        let mut targets = self.targets.clone();
        let mut missing = Vec::new();
        let undrawn = |shape: &str, what: &'static str| Unplayed {
            target: Some(shape.to_owned()),
            what,
        };
        let mut groups = Groups::of(parts);
        for (id, units) in &timeline.units {
            let shape = self.targets.get(&units.shape);
            let pieces = shape
                .map(|shape| groups.units(units, shape))
                .unwrap_or_default();
            if groups.spent() {
                break;
            }
            if pieces.targets.is_empty() {
                missing.push(undrawn(
                    &units.shape,
                    "a word or a letter of a shape's text its drawing does not hold apart (drawn \
                     without text units, or a warped body)",
                ));
            }
            if pieces.as_one {
                missing.push(undrawn(
                    &units.shape,
                    "a character range over more lines than its effects play apart, played as one \
                     piece",
                ));
            }
            for (n, target) in pieces.targets.into_iter().enumerate() {
                let id = match n {
                    0 => id.clone(),
                    n => targets::piece_id(id, n),
                };
                targets.insert(id, target);
            }
        }
        for (id, range) in &timeline.ranges {
            let shape = self.targets.get(&range.shape);
            let found = shape.and_then(|shape| groups.range(range, shape));
            if groups.spent() {
                break;
            }
            match found {
                Some(target) => {
                    targets.insert(id.clone(), target);
                }
                None => missing.push(undrawn(
                    &range.shape,
                    "a range of a shape's paragraphs its drawing does not hold apart (drawn \
                     without text ranges, or a warped body)",
                )),
            }
        }
        for (id, part) in &timeline.graphics {
            let shape = self.targets.get(&part.shape);
            let found = shape.and_then(|shape| groups.part(part, shape));
            if groups.spent() {
                break;
            }
            match found {
                Some(target) => {
                    targets.insert(id.clone(), target);
                }
                None => missing.push(undrawn(
                    &part.shape,
                    "a part of a chart or the background of a shape its drawing does not hold \
                     apart (drawn without graphic parts, or a part it does not draw)",
                )),
            }
        }
        if groups.spent() {
            missing.push(Unplayed {
                target: None,
                what: "effects on more paragraphs, words, letters and parts of charts than the \
                       playback draws apart at a time",
            });
        }
        (Cow::Owned(targets), missing)
    }

    /// When more of a recorded stroke is drawn after `at`; [`NextChange::Settled`] once every
    /// stroke is drawn whole.
    #[must_use]
    pub fn next_stroke(&self, at: &At) -> NextChange {
        let next = at
            .recorded
            .and_then(|shown| Some(self.ink.next(shown)?.saturating_sub(shown)));
        match next {
            Some(wait) => NextChange::At(at.t.saturating_add(wait)),
            None => NextChange::Settled,
        }
    }

    /// What changes next after `at`, in the step's time.
    #[must_use]
    pub fn next_change(&self, at: &At) -> NextChange {
        let timeline = self.timing.at(at.course.as_ref());
        // How long after `at` the next behaviour starts.
        let mut next: Option<f64> = None;
        for started in state::started(&timeline, at) {
            let Some(t) = started.t else {
                if started.plays_on() {
                    return NextChange::Moving;
                }
                continue;
            };
            for b in &started.step.behaviours {
                let begin = b.time.begin();
                if begin == NEVER || b.action == timeline::Action::Nothing {
                    continue;
                }
                if begin > t {
                    let wait = begin - t;
                    next = Some(next.map_or(wait, |n| n.min(wait)));
                    continue;
                }
                if b.time.end().is_none_or(|e| e > t) {
                    return NextChange::Moving;
                }
            }
        }
        let next = next.map(|wait| ms(f64::from(at.t) + wait));
        match (next, self.next_stroke(at)) {
            (Some(n), NextChange::At(stroke)) => NextChange::At(n.min(stroke)),
            (Some(n), _) => NextChange::At(n),
            (None, stroke) => stroke,
        }
    }
}

/// The steps of the slide's own effects: the main sequence's, then those a shape starts.
fn effect_steps(timing: Option<&p::SlideTiming>) -> Vec<EffectStep> {
    timing.map_or_else(Vec::new, |timing| {
        let mut steps = effects::main_steps(timing);
        steps.append(&mut effects::trigger_steps(timing));
        steps
    })
}

/// The longest time the crate keeps, in ms: what a `u32` of whole ms holds (about 49.7 days).
/// A time a deck states past it is read as this time.
pub(crate) const LONGEST_MS: f64 = 4_294_967_295.0;

/// `t` ms as whole ms, rounded up so the time a step settles at shows it settled.
fn ms(t: f64) -> u32 {
    if t <= 0.0 {
        return 0;
    }
    let up = t.ceil();
    if up >= LONGEST_MS {
        u32::MAX
    } else {
        up as u32
    }
}

/// The slide `timeline` reads drawn at `at`, from `rest`, its display list at rest. Colours
/// and text format the position changes are not drawn, and are reported: [`play_redrawn`]
/// draws them.
///
/// # Errors
///
/// [`PlaybackError::Draw`] when an item the playback makes is refused.
pub fn play(rest: &Frame, timeline: &SlideTimeline, at: &At) -> Result<Played, PlaybackError> {
    played(rest, timeline, at, None)
}

/// The slide `timeline` reads drawn at `at`, from `rest`, its display list at rest, each
/// element whose colours or text format the position changes drawn again by `redraw`.
///
/// # Errors
///
/// [`PlaybackError::Draw`] when an item the playback makes is refused, and the errors of
/// [`Redrawing::element`].
pub fn play_redrawn(
    rest: &Frame,
    timeline: &SlideTimeline,
    at: &At,
    redraw: &dyn Redraw,
) -> Result<Played, PlaybackError> {
    played(rest, timeline, at, Some(redraw))
}

fn played(
    rest: &Frame,
    timeline: &SlideTimeline,
    at: &At,
    redraw: Option<&dyn Redraw>,
) -> Result<Played, PlaybackError> {
    let course = timeline.timing.at(at.course.as_ref());
    let (targets, missing) = timeline.targets_in(&course, rest.parts());
    let mut state = timeline.state_over(&course, &targets, missing, at);
    let mut skipped = Vec::new();
    let mut faces = rest.faces.clone();
    let styled = state.shapes.values().any(|s| !s.style.is_rest());
    let restyled = match redraw {
        Some(redraw) if styled => {
            let drawn = redraw::redrawn(&rest.list, &mut faces, &course, &targets, &state, redraw)?;
            skipped.extend(drawn.skipped);
            if !drawn.whole {
                state.approximated.push(LeftOut::Colours.unplayed());
            }
            drawn.list
        }
        _ => {
            if styled {
                state.approximated.push(Unplayed {
                    target: None,
                    what: "a colour or text format change, drawn without the element drawn again",
                });
            }
            None
        }
    };
    state.approximated.sort();
    state.approximated.dedup();
    let (mut list, skipped_apply) =
        apply::apply(restyled.as_ref().unwrap_or(&rest.list), &targets, &state)?;
    skipped.extend(skipped_apply);
    if let Some(shown) = at.recorded {
        timeline.ink.draw(&mut list, shown)?;
    }
    Ok(Played {
        frame: Frame {
            list,
            faces,
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        },
        skipped,
        approximated: state.approximated,
    })
}

/// The last step of `timeline` at its end: the picture a slide leaves when the show moves on.
#[must_use]
pub fn last_position(timeline: &SlideTimeline) -> At {
    let read = &timeline.timing.timeline;
    let step = timeline.steps().saturating_sub(1);
    let settled = read
        .steps
        .get(step)
        .map_or(0.0, |step| state::settled(step));
    // What plays beside the sequences started with step 0.
    let beside = match step {
        0 => state::settled(&read.beside),
        _ => 0.0,
    };
    At::step(step, ms(settled.max(beside)))
}
