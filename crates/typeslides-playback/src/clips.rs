//! A slide's own effects laid along the time of the steps they play in (`docs/design/playback.md`,
//! 「시작 묶음과 클립」): the start groups of each step and the effect that ends each of them, and
//! for every effect when it starts, what ends it and how its passes follow each other.
//!
//! What the layout and the master play on the slide is arranged there and is not among the clips;
//! the place of a step says how many of their clicks come before it.

use std::collections::BTreeMap;

use typeslides_model::effects::{EffectGroup, EffectRow, EffectStep, Trigger};
use typeslides_model::plays::whole;

use crate::LONGEST_MS;
use crate::clock::CallPlace;
use crate::time::NEXT_CLICK;
use crate::timeline::{Span, Timeline};

/// The most passes of a clip given for one stretch of time, more than a screen has pixels to show
/// them side by side.
const MOST_PASSES: f64 = 10_000.0;

/// What ends a clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClipEnd {
    /// Its own length, at this time in ms from the start of its step.
    At(f64),
    /// The next click.
    NextClick,
    /// The end of the slide.
    SlideEnd,
}

/// How long something of an effect lasts, in ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    pub ms: f64,
    /// What of it stays when the effect takes longer: the gaps between words or letters where they
    /// are stated in ms.
    pub stated: f64,
}

impl Length {
    /// How many times its duration the effect has to take for this to last `ms`; `None` where the
    /// duration does not move it.
    #[must_use]
    pub fn times(&self, ms: f64) -> Option<f64> {
        let moved = self.ms - self.stated;
        (moved > 0.0).then(|| (ms - self.stated).max(0.0) / moved)
    }

    /// How long this lasts once the effect takes `times` its duration.
    #[must_use]
    pub fn at(&self, times: f64) -> f64 {
        self.stated + (self.ms - self.stated) * times
    }
}

/// One effect along the time of its step. Times are ms from the start of the step.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// The effect as the Animation Pane lists it.
    pub row: EffectRow,
    pub start: f64,
    pub end: ClipEnd,
    /// How long one pass takes, at the effect's own speed; `None` when a pass does not end.
    pub pass: Option<f64>,
    /// The share of a pass the gaps between words or letters take where they are stated in ms.
    pub gaps: f64,
    /// How long after its start PowerPoint counts it as ended, which its group ends by; `None` for
    /// one whose pass has no end.
    pub counted: Option<Length>,
    /// Whether each pass is played back after it.
    pub back: bool,
    /// The share of a pass spent speeding up and slowing down, 0 to 1. Words and letters that
    /// play one after another each speed up and slow down for themselves, and the clip that holds
    /// them all states neither.
    pub accel: f64,
    pub decel: f64,
}

/// One pass of a clip, in ms from the start of its step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    pub start: f64,
    pub end: f64,
    /// Whether it is the way back of the pass before it.
    pub back: bool,
}

impl Clip {
    /// How long it lasts; `None` for one that something else ends.
    #[must_use]
    pub fn length(&self) -> Option<Length> {
        match self.end {
            ClipEnd::At(end) => Some(Length {
                ms: end - self.start,
                stated: (end - self.start) * self.gaps,
            }),
            ClipEnd::NextClick | ClipEnd::SlideEnd => None,
        }
    }

    /// The passes that play between `from` and `to`, in order; the last one ends where the clip
    /// does. None for a clip whose pass has no end or no length, or whose passes are more there than
    /// can be told apart ([`MOST_PASSES`]).
    pub fn passes(&self, from: f64, to: f64) -> impl Iterator<Item = Pass> + use<> {
        let end = match self.end {
            ClipEnd::At(end) => end.min(to),
            ClipEnd::NextClick | ClipEnd::SlideEnd => to,
        };
        let (start, back) = (self.start, self.back);
        let first = move |pass: f64| ((from - start) / pass).floor().max(0.0);
        let pass = self.pass.filter(|&pass| {
            // Past the whole numbers a time holds apart no pass comes after another.
            let counted = first(pass) + 1.0 > first(pass);
            pass > 0.0 && counted && (end - from.max(start)) / pass <= MOST_PASSES
        });
        pass.into_iter().flat_map(move |pass| {
            let first = first(pass);
            (0_u32..)
                .map(move |i| first + f64::from(i))
                .map(move |n| Pass {
                    start: start + n * pass,
                    end: start + (n + 1.0) * pass,
                    back: back && n % 2.0 >= 1.0,
                })
                .take_while(move |p| p.start < end)
                .map(move |p| Pass {
                    end: p.end.min(end),
                    ..p
                })
        })
    }
}

/// Effects whose delays count from one start (a child `p:par` of the step).
#[derive(Clone, Debug, PartialEq)]
pub struct GroupClips {
    /// When it starts, in ms from the start of the step.
    pub start: f64,
    /// When PowerPoint counts it as ended, which is when a group 「after the previous one」 starts:
    /// with the longest of its effects ([`typeslides_model::plays`]). A group whose effects all
    /// have passes without an end ends where it starts.
    pub end: f64,
    /// The clip that ends it, by its place in `clips`: the first of those that end last. None for a
    /// group that ends where it starts.
    pub lead: Option<usize>,
    /// In the order of the timing.
    pub clips: Vec<Clip>,
}

/// What a click plays of the slide's own effects, or the slide's start.
#[derive(Clone, Debug, PartialEq)]
pub struct StepClips {
    /// Where the show plays it: the clicks of the master and the layout come before the slide's.
    pub place: CallPlace,
    /// What starts its sequence, none in the main one.
    pub trigger: Option<Trigger>,
    /// Which click of the slide's own sequence it is: 0 for what starts with the slide.
    pub number: u32,
    /// How long after the end of the step before it it starts by itself, in ms; none for one that
    /// waits for a click.
    pub after: Option<f64>,
    pub groups: Vec<GroupClips>,
}

impl StepClips {
    /// Its clips, group after group.
    pub fn clips(&self) -> impl Iterator<Item = &Clip> {
        self.groups.iter().flat_map(|group| &group.clips)
    }

    /// How far the step reaches, in ms: until every group and every clip of a length has ended, and
    /// at least `open` past the start of a clip that something else ends.
    #[must_use]
    pub fn reach(&self, open: f64) -> f64 {
        let groups = self.groups.iter().map(|group| group.end);
        let clips = self.clips().map(|clip| match clip.end {
            ClipEnd::At(end) => end,
            ClipEnd::NextClick | ClipEnd::SlideEnd => clip.start + open,
        });
        groups.chain(clips).fold(0.0, f64::max)
    }
}

/// The slide's own effects by the steps they play in.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideClips {
    /// The steps of the main sequence: what starts with the slide first, without a group where
    /// nothing does, then one for each click.
    pub steps: Vec<StepClips>,
    /// The clicks of the sequences a shape starts, sequence after sequence.
    pub triggers: Vec<StepClips>,
}

impl SlideClips {
    /// The sequences a shape starts, each by its clicks.
    pub fn sequences(&self) -> impl Iterator<Item = &[StepClips]> {
        let sequence = |step: &StepClips| match step.place {
            CallPlace::Trigger { sequence, .. } => Some(sequence),
            CallPlace::Slide | CallPlace::Step(_) => None,
        };
        self.triggers
            .chunk_by(move |a, b| sequence(a) == sequence(b))
    }

    /// The clips of `steps`, whose containers play as `timeline` read them. An effect whose start no
    /// time of the tree gives has no clip: it starts when what it waits for comes in the show.
    pub(crate) fn of(steps: &[EffectStep], timeline: &Timeline) -> Self {
        let mut out = Self {
            steps: Vec::new(),
            triggers: Vec::new(),
        };
        for step in steps {
            let Some(clips) = step_clips(step, timeline) else {
                continue;
            };
            match step.trigger {
                Some(_) => out.triggers.push(clips),
                None => out.steps.push(clips),
            }
        }
        if out.steps.first().is_none_or(|first| first.number != 0) {
            out.steps.insert(
                0,
                StepClips {
                    place: CallPlace::Step(0),
                    trigger: None,
                    number: 0,
                    after: None,
                    groups: Vec::new(),
                },
            );
        }
        out
    }
}

fn step_clips(step: &EffectStep, timeline: &Timeline) -> Option<StepClips> {
    let spans = &timeline.spans;
    let place = spans.get(&step.node?)?.place;
    let groups = step
        .groups
        .iter()
        .filter_map(|group| group_clips(group, spans))
        .collect();
    Some(StepClips {
        place,
        trigger: step.trigger.clone(),
        number: step.number,
        after: after(place, timeline),
        groups,
    })
}

/// How long after the end of the step before it the one at `place` starts by itself.
fn after(place: CallPlace, timeline: &Timeline) -> Option<f64> {
    let (steps, at) = match place {
        CallPlace::Slide => return None,
        CallPlace::Step(step) => (&timeline.steps, step),
        CallPlace::Trigger { sequence, click } => (&timeline.triggers.get(sequence)?.clicks, click),
    };
    steps.get(at.checked_sub(1)?)?.end?;
    steps.get(at)?.after
}

fn group_clips(group: &EffectGroup, spans: &BTreeMap<i64, Span>) -> Option<GroupClips> {
    // An effect standing in the step itself counts its delay from the step's start.
    let start = match group.node {
        Some(node) => spans.get(&node)?.time.begin,
        None => 0.0,
    };
    let mut out = GroupClips {
        start,
        end: start,
        lead: None,
        clips: Vec::new(),
    };
    for row in &group.rows {
        let Some(span) = row.node.and_then(|node| spans.get(&node)) else {
            continue;
        };
        if let Some(counted) = span.counted {
            let end = whole(span.time.begin + counted.ms).min(LONGEST_MS);
            if end > out.end {
                out.end = end;
                out.lead = Some(out.clips.len());
            }
        }
        out.clips.push(clip(row, span));
    }
    Some(out)
}

fn clip(row: &EffectRow, span: &Span) -> Clip {
    let start = span.time.begin;
    let end = match span.time.end {
        None => ClipEnd::SlideEnd,
        Some(end) if end >= NEXT_CLICK => ClipEnd::NextClick,
        Some(end) => ClipEnd::At(end.min(LONGEST_MS)),
    };
    // A container above the effect that has a clock of its own plays a pass over another time than
    // the effect's: what the clip lasts tells how much.
    let own = span.own.end().filter(|e| e.is_finite());
    let stretch = match (own.map(|e| e - span.own.begin), end) {
        (Some(own), ClipEnd::At(end)) if own > 0.0 => (end - start) / own,
        _ => 1.0,
    };
    Clip {
        row: row.clone(),
        start,
        end,
        pass: span.own.pass().map(|pass| pass * stretch),
        gaps: span.gaps,
        counted: span.counted,
        back: span.own.reverse.is_some(),
        accel: span.own.accel,
        decel: span.own.decel,
    }
}
