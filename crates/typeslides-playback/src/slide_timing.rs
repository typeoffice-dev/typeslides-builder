//! One slide's timing read from its deck: the parts it plays (its master's, its layout's and its
//! own) as one timeline, and that timeline read again with what has come on the slide when its
//! nodes wait for something (`docs/design/playback.md`, 「슬라이드에서 일어난 일」).
//!
//! Bound: a slide whose nodes wait for something keeps a copy of its timing trees and the
//! [`KEPT`] timelines read last, once for all that hold the slide's timing; any other slide keeps
//! its one timeline.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::sync::{Arc, Mutex, PoisonError};

use typecore_model::resolve::Palette;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

use crate::course::Course;
use crate::media_length::sound_lengths;
use crate::placeholders;
use crate::sound::effect_sounds;
use crate::targets::{Inherited, ShapeText, Texts, inherited, timings_above};
use crate::timeline::{self, Level, Memo, Part, Timeline, Unplayed};

/// The most timelines a slide keeps for what has come on it: two for the drawing, the position
/// shown and one previewed beside it, and two for the show, where it stands and where an input
/// would bring it.
const KEPT: usize = 4;

/// The timing of one part, with what the slide knows the part's shapes by (`None` for the slide's
/// own).
type PartTiming = (Level, p::SlideTiming, Option<BTreeMap<String, String>>);

/// What a slide's timeline is read from again.
#[derive(Debug)]
struct Source {
    parts: Vec<PartTiming>,
    texts: BTreeMap<String, ShapeText>,
    palette: Option<Palette>,
    /// How long the sounds its effects play last, as [`Level::sound`] names them.
    sounds: BTreeMap<String, f64>,
    read: Mutex<Readings>,
}

/// What has been read of a slide as things came on it.
#[derive(Debug, Default)]
struct Readings {
    /// The timelines read last, the latest at the end, and what had come for each.
    timelines: Vec<(Course, Arc<Timeline>)>,
    /// The strands of the slide as they were read.
    strands: Memo,
}

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.parts == other.parts
            && self.texts == other.texts
            && self.palette == other.palette
            && self.sounds == other.sounds
    }
}

/// One slide's timing. A copy shares what is read of it as things come: a show and the timeline
/// its slide is drawn from read a position once.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SlideTiming {
    /// As it plays before anything its nodes wait for has come.
    pub timeline: Arc<Timeline>,
    /// What it is read from again; `None` for a slide whose nodes wait for nothing.
    source: Option<Arc<Source>>,
}

/// A slide's timeline at a position.
pub(crate) enum AtCourse<'t> {
    Rest(&'t Timeline),
    Read(Arc<Timeline>),
}

impl Deref for AtCourse<'_> {
    type Target = Timeline;

    fn deref(&self) -> &Timeline {
        match self {
            Self::Rest(timeline) => timeline,
            Self::Read(timeline) => timeline,
        }
    }
}

impl SlideTiming {
    /// The timing of the slide at `index` of `deck`. `shapes` is what the slide shows of its layout
    /// and master, when it has been read.
    pub(crate) fn read(deck: &Deck, index: usize, shapes: Option<&Inherited>) -> Self {
        let mut texts = Texts::new(deck, index);
        let Some(slide) = deck.slides.get(index) else {
            return Self::of(deck, index, &[], Vec::new(), &mut texts);
        };
        let (master, layout) = timings_above(deck, slide);
        let read = (shapes.is_none() && (master.is_some() || layout.is_some()))
            .then(|| inherited(deck, index))
            .flatten();
        let text = &mut |spid: &str| texts.of(spid);
        let mut timings = Vec::new();
        let mut left = false;
        if let Some(shapes) = shapes.or(read.as_ref()) {
            for (level, timing, names) in [
                (Level::Master, master, &shapes.master),
                (Level::Layout, layout, &shapes.layout),
            ] {
                if let Some(timing) = timing {
                    let (timing, more) = placeholders::from_above(timing, names, text);
                    left |= more;
                    timings.push((level, Cow::Owned(timing), Some(names)));
                }
            }
        }
        if let Some(timing) = slide.slide.timing.as_deref() {
            timings.push((Level::Slide, placeholders::on_slide(timing, text), None));
        }
        let parts: Vec<Part<'_>> = timings
            .iter()
            .map(|(level, timing, names)| Part {
                level: *level,
                timing,
                names: *names,
            })
            .collect();
        let left = left.then_some(Unplayed {
            target: None,
            what: "more builds of a layout by paragraph than a slide's text is given",
        });
        Self::of(deck, index, &parts, Vec::from_iter(left), &mut texts)
    }

    /// The timing `timing` alone on the slide at `index` of `deck`.
    pub(crate) fn alone(deck: &Deck, index: usize, timing: &p::SlideTiming) -> Self {
        let part = Part {
            level: Level::Slide,
            timing,
            names: None,
        };
        Self::of(
            deck,
            index,
            &[part],
            Vec::new(),
            &mut Texts::new(deck, index),
        )
    }

    /// The timing of `parts` on the slide at `index` of `deck`, whose texts are `texts`; `left` is
    /// what was not taken into them.
    fn of(
        deck: &Deck,
        index: usize,
        parts: &[Part<'_>],
        left: Vec<Unplayed>,
        texts: &mut Texts<'_>,
    ) -> Self {
        let palette = timeline::changes_colours(parts)
            .then(|| Scope::slide(deck, index).ok()?.palette().ok())
            .flatten();
        let mut strands = Memo::default();
        let mut timeline = timeline::read(
            parts,
            None,
            &mut |spid| texts.of(spid),
            palette.as_ref(),
            &mut strands,
        );
        let played: BTreeSet<&str> = timeline.sounds().collect();
        // The files are looked up only for a slide whose effects play some.
        let sounds = match played.is_empty() {
            true => BTreeMap::new(),
            false => sound_lengths(deck, &effect_sounds(deck, index), &played),
        };
        timeline::hold_for_sounds(&mut timeline, &sounds);
        if !left.is_empty() {
            timeline.unplayed.extend(left);
            timeline.unplayed.sort();
        }
        let source = timeline.waits().then(|| {
            Arc::new(Source {
                parts: parts
                    .iter()
                    .map(|part| (part.level, part.timing.clone(), part.names.cloned()))
                    .collect(),
                texts: timeline.texts.clone(),
                palette,
                sounds,
                read: Mutex::new(Readings {
                    timelines: Vec::new(),
                    strands,
                }),
            })
        });
        Self {
            timeline: Arc::new(timeline),
            source,
        }
    }

    /// Whether something of the slide waits for what comes while the show runs.
    pub(crate) fn waits(&self) -> bool {
        self.source.is_some()
    }

    /// The timeline with what has come on the slide, or as it plays before anything has.
    pub(crate) fn at(&self, course: Option<&Course>) -> AtCourse<'_> {
        match (&self.source, course) {
            (Some(source), Some(course)) => {
                AtCourse::Read(source.read(course, &self.timeline.unplayed))
            }
            _ => AtCourse::Rest(&self.timeline),
        }
    }
}

impl Source {
    fn parts(&self) -> Vec<Part<'_>> {
        let parts = self.parts.iter();
        parts
            .map(|(level, timing, names)| Part {
                level: *level,
                timing,
                names: names.as_ref(),
            })
            .collect()
    }

    /// The timeline with what `course` holds; `known` is what the slide reports before anything has
    /// come, sorted.
    fn read(&self, course: &Course, known: &[Unplayed]) -> Arc<Timeline> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let Readings {
            timelines: read,
            strands,
        } = &mut *read;
        if let Some(at) = read.iter().position(|(of, _)| of.same_as(course)) {
            let entry = read.remove(at);
            let timeline = Arc::clone(&entry.1);
            read.push(entry);
            return timeline;
        }
        let mut timeline = timeline::read(
            &self.parts(),
            Some(course),
            &mut |spid| self.texts.get(spid).cloned(),
            self.palette.as_ref(),
            strands,
        );
        timeline::hold_for_sounds(&mut timeline, &self.sounds);
        let arisen = timeline
            .unplayed
            .iter()
            .filter(|what| known.binary_search(what).is_err());
        timeline.arisen = arisen.cloned().collect();
        let timeline = Arc::new(timeline);
        read.push((course.clone(), Arc::clone(&timeline)));
        if read.len() > KEPT {
            read.remove(0);
        }
        timeline
    }
}
