//! What the behaviours of one shape leave its numbers at (`docs/design/playback.md`, 「한 속성을
//! 함께 바꾸는 동작」): a property is where the behaviour that started last puts it, and what the
//! changes by a distance add stays on top of that, whichever of them started first.

use std::rc::Rc;

use crate::state::{Pending, ShapeState, change};
use crate::targets::Rest;
use crate::timeline::{Property, weight};

/// The largest factor `style.fontSize` takes: a 1 pt run made the largest size `a:rPr@sz`
/// allows, 4000 pt.
const MAX_SIZE_FACTOR: f64 = 4000.0;

/// The most the behaviours played again for the starts of one frame may take, in the units of
/// [`weight`]. They are played again only where a change that reads what the shape stands at begins
/// while others of the same shape and step play.
pub(crate) const MOST_REPLAYED: usize = 1 << 16;

/// Where a property is put and what is added to it, in the units the timing tree writes it in.
#[derive(Clone, Copy, Debug)]
struct Level {
    property: Property,
    put: f64,
    added: f64,
}

/// A shape's place, size, turn and other numbers while its behaviours are played over it one after
/// the other, from the one that started first.
#[derive(Clone, Debug)]
pub(crate) struct Numbers {
    rest: Rest,
    size: (f64, f64),
    /// At most one for each kind of property.
    levels: Vec<Level>,
    /// The stretch on top of the size, per axis.
    pub scale: (f64, f64),
}

impl Numbers {
    /// Those of a shape that rests on a slide of `size`.
    pub fn at_rest(rest: Rest, size: (f64, f64)) -> Self {
        Self {
            rest,
            size,
            levels: Vec::new(),
            scale: (1.0, 1.0),
        }
    }

    /// What `property` is at rest; `None` for one whose values are no numbers. A turn counts from
    /// the shape's own, so it rests at 0.
    pub fn resting(&self, property: Property) -> Option<f64> {
        let (across, down) = self.size;
        Some(match property {
            Property::X => self.rest.cx / across,
            Property::Y => self.rest.cy / down,
            Property::W => self.rest.w / across,
            Property::H => self.rest.h / down,
            Property::Rotation | Property::ShearX | Property::ShearY | Property::Embedded(_) => 0.0,
            Property::Opacity | Property::FontSize => 1.0,
            Property::Visibility
            | Property::FillColour
            | Property::LineColour
            | Property::TextColour
            | Property::Colours
            | Property::FillOn
            | Property::FillType
            | Property::LineOn
            | Property::FontWeight
            | Property::FontStyle
            | Property::Underline
            | Property::FontFamily => return None,
        })
    }

    /// What `property` stands at; `None` for one whose values are no numbers.
    pub fn value(&self, property: Property) -> Option<f64> {
        let level = self.levels.iter().find(|l| l.property == property);
        level.map_or_else(|| self.resting(property), |l| Some(l.put + l.added))
    }

    /// Puts `property` at `value`. A value that is no number changes nothing.
    pub fn put(&mut self, property: Property, value: f64) {
        if value.is_finite()
            && let Some(level) = self.level(property)
        {
            level.put = value;
        }
    }

    /// Adds `value` to `property`. A value that is no number changes nothing.
    pub fn add(&mut self, property: Property, value: f64) {
        if value.is_finite()
            && let Some(level) = self.level(property)
        {
            level.added += value;
        }
    }

    fn level(&mut self, property: Property) -> Option<&mut Level> {
        let at_rest = Level {
            property,
            put: self.resting(property)?,
            added: 0.0,
        };
        // A model plays one of its animations at a time: another one takes the place of the last.
        let embedded = |p: Property| matches!(p, Property::Embedded(_));
        let same = |l: &Level| l.property == property || embedded(l.property) && embedded(property);
        let at = match self.levels.iter().position(same) {
            Some(at) => at,
            None => {
                self.levels.push(at_rest);
                self.levels.len() - 1
            }
        };
        let level = &mut self.levels[at];
        if level.property != property {
            *level = at_rest;
        }
        Some(level)
    }

    /// Gives `shape` the numbers.
    pub fn give(&self, shape: &mut ShapeState) {
        let (across, down) = self.size;
        shape.scale = self.scale;
        for level in &self.levels {
            let value = level.put + level.added;
            match level.property {
                Property::X => shape.cx = value * across,
                Property::Y => shape.cy = value * down,
                Property::W => shape.w = value * across,
                Property::H => shape.h = value * down,
                Property::Rotation => shape.rot = self.rest.rot + value,
                Property::ShearX => shape.shear.0 = value,
                Property::ShearY => shape.shear.1 = value,
                Property::Opacity => shape.opacity = value.clamp(0.0, 1.0),
                Property::FontSize => shape.style.size = Some(value.clamp(0.0, MAX_SIZE_FACTOR)),
                Property::Embedded(n) => shape.style.embedded = Some((n, value)),
                _ => {}
            }
        }
    }
}

/// The work the starts of a frame have taken so far.
#[derive(Debug, Default)]
pub(crate) struct Replays {
    pub work: usize,
}

impl Replays {
    /// Takes `work` where it fits below [`MOST_REPLAYED`].
    fn take(&mut self, work: usize) -> bool {
        let fits = self.work.saturating_add(work) <= MOST_REPLAYED;
        if fits {
            self.work += work;
        }
        fits
    }
}

/// The behaviours of one step on a shape some of whose behaviours state no start, kept to tell what
/// the shape stood at when each of those began.
pub(crate) struct Earlier<'p> {
    /// The step's place among those started.
    rank: usize,
    /// What the steps before left the shape at, and those of this one whose changes are over.
    below: Numbers,
    /// The others so far, by their starts, each with what it set out from itself.
    playing: Vec<(&'p Pending<'p>, Option<Rc<Numbers>>)>,
    /// What playing all of these again takes.
    work: usize,
    /// The start asked for last: when, and what the shape stood at.
    known: Option<(f64, Rc<Numbers>)>,
}

impl<'p> Earlier<'p> {
    /// Nothing played yet of the step `rank`, before which the shape stands at `below`.
    pub fn new(rank: usize, below: Numbers) -> Self {
        Self {
            rank,
            below,
            playing: Vec::new(),
            work: 0,
            known: None,
        }
    }

    /// Whether these are those of the step `rank`.
    pub fn of(&self, rank: usize) -> bool {
        self.rank == rank
    }

    /// Keeps `p`, which set out from `start`.
    pub fn keep(&mut self, p: &'p Pending<'p>, start: Option<Rc<Numbers>>) {
        self.work = self.work.saturating_add(weight(p.behaviour));
        self.playing.push((p, start));
    }

    /// What the shape stood at as `begin` came, by the behaviours that had begun before: of two that
    /// begin at one time neither sees the other (PowerPoint 16.114,
    /// `testing/powerpoint-probes/time-dials`), and one that ends at `begin` is seen at its end
    /// whether or not it keeps that value (`testing/vrt/cases/playback-exits`). `begin` never comes
    /// before one asked for earlier.
    /// `None` where telling it takes more than `replays` has left.
    pub fn at(&mut self, begin: f64, seed: u64, replays: &mut Replays) -> Option<Rc<Numbers>> {
        if let Some((_, known)) = self.known.as_ref().filter(|(at, _)| *at == begin) {
            return Some(Rc::clone(known));
        }
        // What the first ones leave when their changes are over stays for the rest of the step.
        let over = |p: &Pending<'_>| p.behaviour.time.end().is_some_and(|end| end < begin);
        let just_before = begin.next_down();
        let first = self.playing.iter().position(|(p, _)| !over(p));
        for (p, start) in self.playing.drain(..first.unwrap_or(self.playing.len())) {
            change(p, begin, start.as_deref(), &mut self.below, None, seed);
            self.work = self.work.saturating_sub(weight(p.behaviour));
        }
        if !replays.take(self.work) {
            return None;
        }
        let mut stood = self.below.clone();
        for (p, start) in &self.playing {
            if p.behaviour.time.begin() < begin {
                change(p, just_before, start.as_deref(), &mut stood, None, seed);
            }
        }
        let stood = Rc::new(stood);
        self.known = Some((begin, Rc::clone(&stood)));
        Some(stood)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{SlideState, replayed};
    use crate::tests::{deck, timing, two_boxes};
    use crate::{At, SlideTimeline};

    /// `count` moves of one box, a millisecond apart and each `dur` ms long: every tenth goes to the
    /// middle of the slide and states no start, the others go on by a little.
    fn moves(count: u32, dur: u32) -> SlideTimeline {
        let moves: String = (0..count)
            .map(|i| {
                let ends = if i % 10 == 9 { r#"to="0.5""# } else { r#"by="0.0001""# };
                format!(
                    r#"<p:anim {ends} calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{}" dur="{dur}" fill="hold"><p:stCondLst><p:cond delay="{i}"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"#,
                    20 + i
                )
            })
            .collect();
        let effect = format!(
            r#"<p:par><p:cTn id="10" presetID="0" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{moves}</p:childTnLst></p:cTn></p:par>"#
        );
        SlideTimeline::read(&deck(&[two_boxes("", &timing(&[vec![effect]]))]), 0).expect("reads")
    }

    fn frame(tl: &SlideTimeline, t: u32) -> (SlideState, usize) {
        let mut replays = Replays::default();
        let at = At::step(1, t);
        let state = replayed(
            &tl.timing.at(None),
            &tl.targets,
            tl.size,
            0,
            &at,
            &mut replays,
        );
        (state, replays.work)
    }

    #[test]
    fn a_frame_plays_each_earlier_change_again_at_most_a_few_times() {
        // Each is over before the tenth after it begins: the work grows with their number alone.
        let (short, twice) = (moves(500, 5), moves(1000, 5));
        let ((state, once), (_, more)) = (frame(&short, 2000), frame(&twice, 2000));
        assert!(state.approximated.is_empty(), "{:?}", state.approximated);
        assert!(once <= 500 * 3, "{once}");
        assert!(more <= 2 * once + 30, "{more} after {once}");
    }

    #[test]
    fn a_frame_of_many_changes_that_play_together_stops_at_a_bound_and_says_so() {
        let (few, _) = frame(&moves(200, 60_000), 30_000);
        assert!(few.approximated.is_empty(), "{:?}", few.approximated);
        let (many, work) = frame(&moves(2000, 60_000), 30_000);
        assert!(work <= MOST_REPLAYED, "{work}");
        assert_eq!(many.approximated.len(), 1, "{:?}", many.approximated);
        assert_eq!(many.approximated[0].target.as_deref(), Some("2"));
    }
}
