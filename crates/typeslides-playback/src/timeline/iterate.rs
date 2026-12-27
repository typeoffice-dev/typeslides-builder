//! Effects played over their target's text unit by unit (`p:iterate`), and the letters a
//! character range covers.

use std::ops::Range;
use std::sync::Arc;

use typecore_text::units::TextUnit;
use typeslides_model::plays::pass_in_turns;
use typeslides_model::schema::p;

use super::again::{CHARS, COPY, MAX_AGAIN};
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

/// What is reported of an iterate past what a slide copies.
const TOO_MANY_UNITS: &str =
    "p:iterate over more units than the playback copies an effect for, played as one";

/// Letters of one paragraph that follow one another: the paragraph, the unit and which of them.
type LetterRun = (usize, TextUnit, Range<usize>);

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
        let (shape, paragraphs) = match self.given.ranges.get(&target) {
            Some(range) => (range.shape.clone(), Some(range.first..=range.last)),
            None => (target.clone(), None),
        };
        let Some(listed) = self.text_of(&shape).map(|text| text.paragraphs.len()) else {
            self.unplayed(
                Some(&shape),
                "p:iterate on a shape without text, played as one effect",
            );
            out.extend(inner);
            return once;
        };
        // Each word takes a turn, and so does each break between two paragraphs; each letter
        // but white space takes one (PowerPoint 16.114, `testing/vrt/cases/playback-units`).
        self.spend(listed / CHARS);
        if self.spent() {
            self.unplayed(Some(&shape), TOO_MANY_UNITS);
            out.extend(inner);
            return once;
        }
        let paragraphs_of = self.text_of(&shape).map(|text| &text.paragraphs[..]);
        let counts: Vec<(usize, usize)> = paragraphs_of
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter(|(p, _)| paragraphs.as_ref().is_none_or(|r| r.contains(p)))
            .map(|(p, units)| (p, units.count(unit)))
            .collect();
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
            self.refused = true;
            self.unplayed(Some(&shape), TOO_MANY_UNITS);
            out.extend(inner);
            return once;
        }
        self.hold_copies(copies);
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
        let shown = self.given.entering.get(&target).copied();
        if self
            .first_at
            .get(&target)
            .is_some_and(|at| *at >= named_before)
        {
            self.given.entering.remove(&target);
            self.first_at.remove(&target);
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
            self.given.units.insert(id.clone(), unit_target);
            if let Some(entering) = shown {
                self.first_effect(&id, entering);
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

    /// Holds `more` copies of behaviours beside those the slide holds already.
    fn hold_copies(&mut self, more: usize) {
        self.copies += more;
        self.most_copies = self.most_copies.max(self.copies);
    }

    /// The text of the shape `spid`, asked once.
    pub(super) fn text_of(&mut self, spid: &str) -> Option<&ShapeText> {
        self.looked.text(spid);
        if !self.texts.contains_key(spid) {
            let text = (self.text)(spid);
            self.texts.insert(spid.to_owned(), text);
        }
        self.texts.get(spid)?.as_ref()
    }

    /// Whether the characters `chars` of the shape `spid` play as the target `id`, which holds their
    /// letters from then on, a line of them a piece of its own for `by_line`. What a range came to is
    /// kept, so one that starts again is not looked for again.
    pub(super) fn divides(
        &mut self,
        id: &str,
        spid: &str,
        chars: Range<usize>,
        by_line: bool,
    ) -> bool {
        if self.given.units.contains(id) {
            return true;
        }
        let nothing = match self.given.no_units.get(id) {
            Some(nothing) => *nothing,
            None => match self.letters_apart(spid, chars) {
                Ok(units) => {
                    let target = UnitTarget {
                        shape: spid.to_owned(),
                        units,
                        by_line,
                        named: Copies::default(),
                    };
                    self.given.units.insert(id.to_owned(), target);
                    return true;
                }
                Err(nothing) => {
                    self.given.no_units.insert(id.to_owned(), nothing);
                    nothing
                }
            },
        };
        if let Some(what) = nothing {
            self.unplayed(Some(spid), what);
        }
        false
    }

    /// The letters [`Self::letters_in`] lists for a range nothing is known of yet; else what is
    /// reported of it. Each letter is a target of its own: a range counts against the budget
    /// iterated effects copy into, and going through the text for it against the work of the
    /// reading, which many ranges of one long text multiply.
    fn letters_apart(
        &mut self,
        spid: &str,
        chars: Range<usize>,
    ) -> Result<Vec<LetterRun>, Option<&'static str>> {
        if !self.spent() {
            let Some(length) = self.text_of(spid).map(ShapeText::length) else {
                return Err(None);
            };
            self.spend(length / CHARS);
        }
        if self.spent() {
            return Err(Some(
                "more character ranges of long texts than the playback looks for",
            ));
        }
        let Some(units) = self.letters_in(spid, chars) else {
            return Err(None);
        };
        let count: usize = units.iter().map(|(_, _, run)| run.len()).sum();
        if self.copies.saturating_add(count) > MAX_COPIES {
            self.refused = true;
            return Err(Some(
                "a character range over more letters than the playback draws apart",
            ));
        }
        self.hold_copies(count);
        Ok(units)
    }

    /// The letters of the shape `spid`'s text with a character in `chars`, the characters
    /// counted through its paragraphs with each paragraph's end one more; `None` for a shape
    /// without text or a range covering no letter.
    fn letters_in(&mut self, spid: &str, chars: Range<usize>) -> Option<Vec<LetterRun>> {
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
