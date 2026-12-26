//! Effects played over their target's text unit by unit (`p:iterate`), and the letters a
//! character range covers.

use std::ops::Range;
use std::sync::Arc;

use typecore_text::units::TextUnit;
use typeslides_model::plays::pass_in_turns;
use typeslides_model::schema::p;

use super::again::{CHARS, COPY, LOOKED, MAX_AGAIN};
use super::reader::Reader;
use super::work::{Copies, weight};
use super::{Behaviour, UnitTarget};
use crate::targets::ShapeText;
use crate::time::Timing;

/// The most turns one `p:iterate` plays its effect in, one copy of its behaviours each: a text
/// box of 2048 words or letters, far past what a slide shows (a slide of 18 pt text holds about
/// 2000 letters). An iterate over more plays its effect once, over the whole target, and is
/// reported, so a deck cannot make the timeline grow with its text times its behaviours.
const MAX_ITERATED_UNITS: usize = 2048;

/// The most behaviour copies the iterates of one slide's timeline make together: 16 effects of
/// 2048 letters with one behaviour, or fewer with more behaviours each. The behaviours on the lines
/// of its character ranges, each counted once a line, stay within it as well.
pub(crate) const MAX_COPIES: usize = 32_768;

/// How long the words or the letters an effect plays over take together, in ms.
#[derive(Clone, Copy, Debug)]
pub(super) struct Turns {
    /// One play through all of them; `None` for one that does not end.
    pub play: Option<f64>,
    /// What of it the breaks between paragraphs take, which PowerPoint leaves out where it counts
    /// the effect's end (`testing/powerpoint-probes/effect-options`).
    pub breaks: f64,
    /// What of it the gaps between the turns take where they are stated in ms: it stays as it is
    /// when the effect takes longer.
    pub stated: f64,
    /// Whether what a turn plays has no end of its own: `play` then says when the last turn
    /// starts.
    pub open: bool,
}

impl Turns {
    /// The play of an effect that plays on its target as one.
    pub fn once(play: Option<f64>) -> Self {
        Self {
            play,
            breaks: 0.0,
            stated: 0.0,
            open: false,
        }
    }
}

impl Reader<'_> {
    /// The behaviours `out[first..]` of a container whose play lasts `play`, played over their
    /// target's text unit by unit as `iterate` asks: one copy for each word or letter, the
    /// copy for the `i`-th turn (counted from the end for `backwards`) targeting its unit and
    /// starting `i` times the interval later; a break between two paragraphs takes a turn of a
    /// word effect. The interval is `p:tmAbs` in ms, or `p:tmPct` of
    /// one unit's play. A unit's first effect is the shape's: an entrance hides each unit until
    /// its copy shows it, and the shape stays as it was.
    ///
    /// The container's acceleration and time filter shape each unit's own play, so they are
    /// taken from its time `timing` (PowerPoint 16.114 moved each word of a motion path by word
    /// with the effect's accel and decel over the word's own play), and its play lasts until
    /// the last unit's: `fill="remove"` held a font colour by word on every word until then
    /// (`testing/vrt/cases/playback-iterated`). Returns how long the turns take together.
    pub(super) fn iterate(
        &mut self,
        iterate: &p::TLIterateData,
        play: Option<f64>,
        timing: &mut Timing,
        out: &mut Vec<Behaviour>,
        first: usize,
        named_before: usize,
    ) -> Turns {
        let once = Turns::once(play);
        let unit = match iterate.type_ {
            Some(p::IterateType::Wd) => TextUnit::Word,
            Some(p::IterateType::Lt) => TextUnit::Letter,
            Some(p::IterateType::El) | None => return once,
            Some(_) => {
                self.unplayed(None, "p:iterate of a type the playback does not know");
                return once;
            }
        };
        let inner: Vec<Behaviour> = out.drain(first..).collect();
        let Some(target) = inner.first().map(|b| b.target.clone()) else {
            return once;
        };
        if inner.iter().any(|b| b.target != target) {
            self.unplayed(
                Some(&target),
                "p:iterate over behaviours of more than one target, played as one",
            );
            out.extend(inner);
            return once;
        }
        let (shape, paragraphs) = match self.ranges.get(&target) {
            Some(range) => (range.shape.clone(), Some(range.first..=range.last)),
            None => (target.clone(), None),
        };
        let Some(text) = self.text_of(&shape) else {
            self.unplayed(
                Some(&shape),
                "p:iterate on a shape without text, played as one effect",
            );
            out.extend(inner);
            return once;
        };
        // Each word takes a turn, and so does each break between two paragraphs; each letter
        // but white space takes one (PowerPoint 16.114, `testing/vrt/cases/playback-units`).
        let looked = text.paragraphs.len() / LOOKED;
        let counts: Vec<(usize, usize)> = text
            .paragraphs
            .iter()
            .enumerate()
            .filter(|(p, _)| paragraphs.as_ref().is_none_or(|r| r.contains(p)))
            .map(|(p, units)| (p, units.count(unit)))
            .collect();
        self.spend_again(looked + counts.len() / CHARS);
        let units: usize = counts.iter().map(|(_, count)| count).sum();
        // Without a letter there is nothing to take turns: the effect plays on the shape as one
        // (PowerPoint 16.114, `testing/vrt/cases/playback-exits`).
        if units == 0 {
            out.extend(inner);
            return once;
        }
        let breaks = match unit {
            TextUnit::Word => counts.len() - 1,
            TextUnit::Letter => 0,
        };
        let turns = units + breaks;
        let copies = turns.saturating_mul(inner.len());
        // Each copy holds the values of its behaviour.
        let values: usize = inner.iter().map(|b| COPY + weight(b)).sum();
        let work = self.work.saturating_add(turns.saturating_mul(values));
        if turns > MAX_ITERATED_UNITS
            || self.copies.saturating_add(copies) > MAX_COPIES
            || work > MAX_AGAIN
        {
            self.unplayed(
                Some(&shape),
                "p:iterate over more units than the playback copies an effect for, played as one",
            );
            out.extend(inner);
            return once;
        }
        self.copies += copies;
        self.work = work;
        let mut each: Vec<Option<(usize, usize)>> = Vec::with_capacity(turns);
        for (nth, (p, count)) in counts.into_iter().enumerate() {
            if unit == TextUnit::Word && nth > 0 {
                each.push(None);
            }
            each.extend((0..count).map(|i| Some((p, i))));
        }
        if iterate.backwards == Some(true) {
            each.reverse();
        }
        let one = timing.simple.or(play);
        let length = one.unwrap_or(0.0);
        let (gap, in_ms) = match iterate.choice.as_ref() {
            Some(p::TLIterateDataChoiceChoice::TmAbs(t)) => match t.val {
                Some(p::TLTime::Integer(ms)) => (ms as f64, true),
                _ => (0.0, true),
            },
            Some(p::TLIterateDataChoiceChoice::TmPct(pct)) => (
                pct.val.map_or(0.0, |v| v.0 as f64 / 100_000.0) * length,
                false,
            ),
            None => (0.0, false),
        };
        // The shape's own first effect was read from the behaviours; each unit takes it instead.
        let shown = self.first_effects.get(&target).copied();
        if shown.is_some_and(|shown| shown.after >= named_before) {
            self.first_effects.remove(&target);
        }
        let level = timing.take_unit(play).map(Arc::new);
        for (i, turn) in each.into_iter().enumerate() {
            let Some((paragraph, index)) = turn else {
                continue;
            };
            let unit_target = UnitTarget {
                shape: shape.clone(),
                units: vec![(paragraph, unit, index..index + 1)],
                by_line: false,
                named: Copies::default(),
            };
            let id = unit_target.id();
            self.units.insert(id.clone(), unit_target);
            if let Some(shown) = shown {
                self.first_effect(&id, shown.entering);
            }
            let shift = i as f64 * gap;
            out.extend(inner.iter().map(|b| {
                let mut b = b.clone();
                b.target = id.clone();
                if let Some(level) = &level {
                    b.time.put_in(level);
                }
                b.time.delay(shift);
                b
            }));
        }
        let together = pass_in_turns(length, gap, turns);
        Turns {
            play: Some(together),
            breaks: gap * breaks as f64,
            stated: if in_ms { together - length } else { 0.0 },
            open: one.is_none(),
        }
    }

    /// The text of the shape `spid`, asked once.
    pub(super) fn text_of(&mut self, spid: &str) -> Option<&ShapeText> {
        if !self.texts.contains_key(spid) {
            let text = (self.text)(spid);
            self.texts.insert(spid.to_owned(), text);
        }
        self.texts.get(spid)?.as_ref()
    }

    /// How many letters [`Self::letters_in`] lists for `spid` and `chars`, counted without
    /// listing them; `None` where it answers `None`.
    pub(super) fn letters_count(&mut self, spid: &str, chars: Range<usize>) -> Option<usize> {
        let text = self.text_of(spid)?;
        let mut count = 0usize;
        let mut start = 0;
        for units in &text.paragraphs {
            count += units
                .letters
                .iter()
                .filter(|l| start + l.start < chars.end && chars.start < start + l.end)
                .count();
            start += units.chars + 1;
        }
        (count > 0).then_some(count)
    }

    /// The letters of the shape `spid`'s text with a character in `chars`, the characters
    /// counted through its paragraphs with each paragraph's end one more; `None` for a shape
    /// without text or a range covering no letter.
    pub(super) fn letters_in(
        &mut self,
        spid: &str,
        chars: Range<usize>,
    ) -> Option<Vec<(usize, TextUnit, Range<usize>)>> {
        let text = self.text_of(spid)?;
        let mut out = Vec::new();
        let mut start = 0;
        for (p, units) in text.paragraphs.iter().enumerate() {
            // The letters a range covers in one paragraph follow one another: one run.
            let mut covered = units.letters.iter().enumerate().filter_map(|(i, letter)| {
                let (a, b) = (start + letter.start, start + letter.end);
                (a < chars.end && chars.start < b).then_some(i)
            });
            if let Some(first) = covered.next() {
                let last = covered.next_back().unwrap_or(first);
                out.push((p, TextUnit::Letter, first..last + 1));
            }
            start += units.chars + 1;
        }
        (!out.is_empty()).then_some(out)
    }
}
