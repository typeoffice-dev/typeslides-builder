//! Colours and text format at a position (`docs/design/playback.md`, 「상태를 그리기 목록으로」):
//! a group cannot recolour what it wraps, so an element whose colours or text format an effect
//! changes is drawn again by `typeslides-render` in the changed values, alone, and its group
//! takes the place of the one drawn at rest. A word, a letter or a range of paragraphs whose
//! colour changes is drawn so within its element's drawing.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::mem;
use std::ops::Range;
use std::sync::Arc;

use typecore_color::ResolvedColor;
use typecore_draw::{DisplayList, Item};
use typecore_font::FontFace;
use typecore_text::units::TextUnit;
use typeslides_model::deck::Deck;
use typeslides_render::{
    ElementStyle, FormatPart, RenderOptions, SlideElements, TextAt, TextFormat,
};

use crate::Frame;
use crate::colour::{Acting, ColourStep, colour};
use crate::error::{PlaybackError, Skipped};
use crate::graphic::GraphicTarget;
use crate::state::{SlideState, Style};
use crate::targets::{ShapeText, Target, is_piece};
use crate::timeline::{Timeline, UnitTarget};
use typecore_render::merge::{absorb, replaced};

/// What draws elements of a slide again in other styles: the slide's deck, fonts and drawing
/// options, which only the caller holds.
pub trait Redraw {
    /// Begins the elements of one position, which take together what one page may.
    fn begin(&self) -> Box<dyn Redrawing + '_>;
}

/// The elements of a slide drawn again for one position ([`Redraw::begin`]).
pub trait Redrawing {
    /// The element keyed `key` drawn in `style`, alone, with the drawing options the slide at
    /// rest was drawn with ([`SlideElements::draw`]); `None` when it draws nothing.
    ///
    /// # Errors
    ///
    /// [`PlaybackError::Render`] when the renderer refuses the element.
    fn element(
        &mut self,
        key: &str,
        style: &ElementStyle<'_>,
    ) -> Result<Option<Frame>, PlaybackError>;
}

/// The slide at `index` of `deck` drawn again with `options`, the options its slide at rest
/// was drawn with.
#[derive(Clone, Copy)]
pub struct SlideRedraw<'a> {
    pub deck: &'a Deck,
    pub index: usize,
    pub options: RenderOptions<'a>,
}

impl Redraw for SlideRedraw<'_> {
    fn begin(&self) -> Box<dyn Redrawing + '_> {
        Box::new(SlideElements::new(self.deck, self.index, &self.options))
    }
}

impl Redrawing for SlideElements<'_> {
    fn element(
        &mut self,
        key: &str,
        style: &ElementStyle<'_>,
    ) -> Result<Option<Frame>, PlaybackError> {
        let drawn = self.draw(key, style).map_err(PlaybackError::Render)?;
        Ok(drawn.map(Frame::at_rest))
    }
}

/// The key of the element a group keyed `key` draws, or draws part of: the renderer keys a
/// paragraph's, a word's and a letter's group by its element's key and `#`.
fn element_key(key: &str) -> &str {
    key.split('#').next().unwrap_or(key)
}

/// What changes the style of one element: the element's own state, that of its background, and
/// the states of the ranges of its paragraphs and of its words and letters.
#[derive(Default)]
struct Styled<'s> {
    own: Option<&'s Style>,
    /// What an effect on the shape's background gives its fill and its line. Its words are none
    /// of the background's.
    background: Option<&'s Style>,
    colours: PartColours<'s>,
    /// The parts of the text in a format of their own.
    formats: Vec<FormatPart<'s>>,
}

/// A part of an element's text.
enum Part<'t> {
    Paragraphs(Range<usize>),
    Units(&'t UnitTarget),
}

impl<'s> Styled<'s> {
    /// The steps the colour `of` names passes through, the element's before its background's.
    fn steps(&self, of: impl Fn(&'s Style) -> &'s [ColourStep]) -> Vec<ColourStep> {
        let styles = self.own.into_iter().chain(self.background);
        styles.flat_map(of).copied().collect()
    }

    /// The value `of` names, the background's before the element's.
    fn set<T>(&self, of: impl Fn(&'s Style) -> Option<T>) -> Option<T> {
        self.background
            .and_then(&of)
            .or_else(|| self.own.and_then(of))
    }
}

/// A style and its place among all that change parts of one element's text: the later one is over
/// the earlier.
type Over<'s> = (usize, &'s Style);

/// The styles that change the text's colour in parts of one element, by the paragraph and by the
/// word or letter, `(paragraph, unit, index)`. They hold each style once for every group of the
/// parts it is on, which a position has a number of ([`MAX_GROUPS`]).
///
/// [`MAX_GROUPS`]: crate::targets::MAX_GROUPS
#[derive(Default)]
struct PartColours<'s> {
    placed: usize,
    paragraphs: BTreeMap<usize, Vec<Over<'s>>>,
    units: BTreeMap<(usize, TextUnit, usize), Vec<Over<'s>>>,
}

impl<'s> PartColours<'s> {
    fn add(&mut self, part: &Part<'_>, style: &'s Style) {
        let over = (self.placed, style);
        self.placed += 1;
        match part {
            Part::Paragraphs(paragraphs) => {
                for paragraph in paragraphs.clone() {
                    self.paragraphs.entry(paragraph).or_default().push(over);
                }
            }
            Part::Units(target) => {
                for unit in target.each() {
                    self.units.entry(unit).or_default().push(over);
                }
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.placed == 0
    }

    /// The changes that act on the text at `at`, over `own`, and whether they are all there are
    /// ([`Acting`]).
    fn acting(&self, at: TextAt, own: &'s [ColourStep]) -> (Acting<'s>, bool) {
        let unit = |unit: TextUnit, index: Option<usize>| {
            let styles = self.units.get(&(at.paragraph, unit, index?))?;
            Some(styles.as_slice())
        };
        let mut left = [
            self.paragraphs.get(&at.paragraph).map(Vec::as_slice),
            unit(TextUnit::Word, at.word),
            unit(TextUnit::Letter, at.letter),
        ]
        .map(Option::unwrap_or_default);
        let mut acting = Acting::default();
        while let Some(last) = left
            .iter_mut()
            .filter(|styles| !styles.is_empty())
            .max_by_key(|styles| styles.last().map(|over| over.0))
        {
            let Some(((_, style), rest)) = last.split_last() else {
                break;
            };
            *last = rest;
            if !acting.before(&style.text) {
                return (acting, false);
            }
            if acting.is_whole() {
                return (acting, true);
            }
        }
        let whole = acting.before(own);
        (acting, whole)
    }
}

/// What [`redrawn`] gives.
pub(crate) struct Redrawn {
    /// The list drawn again; `None` when nothing changes.
    pub list: Option<DisplayList>,
    /// The elements left as they rest.
    pub skipped: Vec<Skipped>,
    /// Whether every change of a colour acts on it.
    pub whole: bool,
}

/// `list` (the slide at rest's, with `faces`) with each element whose colours or text format
/// `state` changes drawn again by `redraw`.
pub(crate) fn redrawn(
    list: &DisplayList,
    faces: &mut Vec<Arc<FontFace>>,
    timeline: &Timeline,
    targets: &BTreeMap<String, Target>,
    state: &SlideState,
    redraw: &dyn Redraw,
) -> Result<Redrawn, PlaybackError> {
    let mut skipped = Vec::new();
    let mut elements: BTreeMap<String, Styled<'_>> = BTreeMap::new();
    for (id, shape) in &state.shapes {
        // The first piece of a range over several lines stands for all of its letters.
        if shape.style.is_rest() || !shape.visible || is_piece(id) {
            continue;
        }
        let Some(target) = targets.get(id) else {
            continue;
        };
        let element = element_key(&target.key).to_owned();
        let styled = elements.entry(element).or_default();
        let background = timeline.graphics.get(id);
        if background.is_some_and(GraphicTarget::is_background) {
            styled.background = Some(&shape.style);
            continue;
        }
        let text = |shape: &str| timeline.texts.get(shape);
        let part = match (timeline.ranges.get(id), timeline.units.get(id)) {
            (Some(range), _) => {
                text(&range.shape).map(|text| (Part::Paragraphs(range.within(text)), text))
            }
            (None, Some(units)) => text(&units.shape).map(|text| (Part::Units(units), text)),
            (None, None) => {
                styled.own = Some(&shape.style);
                continue;
            }
        };
        let Some((part, text)) = part else {
            continue;
        };
        // A fill or line change on part of a shape's text changes nothing: PowerPoint
        // 16.114 paints neither the shape nor the letters for it (measured with
        // testing/powerpoint-probes/text-range-colour).
        let s = &shape.style;
        if s.formats_text() {
            let format = TextFormat {
                bold: s.bold,
                italic: s.italic,
                underline: s.underline,
                size: s.size,
                family: s.family.as_deref(),
            };
            let chars = part_chars(&part, text);
            styled
                .formats
                .extend(chars.into_iter().map(|(paragraph, chars)| FormatPart {
                    paragraph,
                    chars,
                    format,
                }));
        }
        if !s.text.is_empty() {
            styled.colours.add(&part, s);
        }
    }
    if elements.is_empty() {
        return Ok(Redrawn {
            list: None,
            skipped,
            whole: true,
        });
    }
    let mut out = list.clone();
    let mut drawn: BTreeMap<String, Vec<Item>> = BTreeMap::new();
    let mut redrawing = redraw.begin();
    let whole = Cell::new(true);
    for (key, styled) in &elements {
        let own = styled.own;
        let text = |at: TextAt, c: ResolvedColor| {
            let own = own.map_or(&[][..], |s| &s.text[..]);
            let (acting, all) = styled.colours.acting(at, own);
            whole.set(whole.get() && all);
            acting.colour(c)
        };
        let (fill, line) = (styled.steps(|s| &s.fill), styled.steps(|s| &s.line));
        let fill = (!fill.is_empty()).then(|| recolour(&fill));
        let line = (!line.is_empty()).then(|| recolour(&line));
        let colours_text = own.is_some_and(|s| !s.text.is_empty()) || !styled.colours.is_empty();
        let style = ElementStyle {
            fill: fill
                .as_ref()
                .map(|f| f as &dyn Fn(ResolvedColor) -> ResolvedColor),
            fill_on: styled.set(|s| s.fill_on),
            line: line
                .as_ref()
                .map(|f| f as &dyn Fn(ResolvedColor) -> ResolvedColor),
            line_on: styled.set(|s| s.line_on),
            text: colours_text.then_some(&text as &dyn Fn(TextAt, ResolvedColor) -> ResolvedColor),
            bold: own.and_then(|s| s.bold),
            italic: own.and_then(|s| s.italic),
            underline: own.and_then(|s| s.underline),
            size: own.and_then(|s| s.size),
            family: own.and_then(|s| s.family.as_deref()),
            parts: &styled.formats,
            animation: own
                .and_then(|s| s.embedded)
                .map(|(n, v)| (usize::from(n - 1), v)),
        };
        // An element that cannot be drawn again in the position's colours or text format stays
        // as it rests; the rest of the slide is drawn.
        let items = redrawing.element(key, &style).and_then(|frame| {
            frame
                .map(|f| absorb(&mut out, faces, &f.list, &f.faces, None))
                .transpose()
                .map_err(PlaybackError::from)
        });
        match items {
            Ok(Some(items)) => {
                drawn.insert(key.clone(), items);
            }
            Ok(None) => {}
            Err(error) => skipped.push(Skipped {
                key: key.clone(),
                error,
            }),
        }
    }
    out.items = replaced(mem::take(&mut out.items), &mut drawn);
    Ok(Redrawn {
        list: Some(out),
        skipped,
        whole: whole.get(),
    })
}

/// The paragraphs and characters `part` of `text` covers: a range of paragraphs whole, a word's or
/// a letter's characters.
fn part_chars(part: &Part<'_>, text: &ShapeText) -> Vec<(usize, (usize, usize))> {
    match part {
        Part::Paragraphs(paragraphs) => paragraphs.clone().map(|p| (p, (0, usize::MAX))).collect(),
        // A letter's format runs over the white space after it, as a word's does:
        // PowerPoint 16.114 underlined the space between two letters underlined by letter
        // (`testing/vrt/cases/playback-iterated`).
        Part::Units(target) => target
            .each()
            .filter_map(|(paragraph, unit, index)| {
                let units = text.paragraphs.get(paragraph)?;
                let range = units.of(unit).get(index)?;
                let end = match unit {
                    TextUnit::Letter => units
                        .letters
                        .get(index + 1)
                        .map_or(units.chars, |next| next.start),
                    TextUnit::Word => range.end,
                };
                Some((paragraph, (range.start, end)))
            })
            .collect(),
    }
}

/// The colour `steps` make of the one a part rests in.
fn recolour(steps: &[ColourStep]) -> impl Fn(ResolvedColor) -> ResolvedColor + '_ {
    move |c| colour(steps, c)
}

#[cfg(test)]
mod tests {
    use typecore_color::Rgb;

    use super::*;
    use crate::colour::{ColourBy, ColourSpace, MAX_STEPS};
    use crate::timeline::Copies;

    fn grey(value: u8) -> ResolvedColor {
        ResolvedColor {
            rgb: Rgb::new(value, value, value),
            alpha: 1.0,
        }
    }

    fn setting(value: u8) -> Style {
        Style {
            text: vec![ColourStep::Set(grey(value))],
            ..Style::default()
        }
    }

    /// Adds `red` of 255 to what lies beneath.
    fn adding(red: f64) -> ColourStep {
        ColourStep::By {
            by: ColourBy::Rgb([red / 255.0, 0.0, 0.0]),
            space: ColourSpace::Rgb { reversed: false },
            progress: 1.0,
        }
    }

    fn unit(unit: TextUnit, indices: Range<usize>) -> UnitTarget {
        UnitTarget {
            shape: "2".into(),
            units: vec![(1, unit, indices)],
            by_line: false,
            named: Copies::default(),
        }
    }

    const AT: TextAt = TextAt {
        paragraph: 1,
        word: Some(2),
        letter: Some(7),
    };

    /// Of a paragraph, a word and a letter over one another the last added is on top, whichever of
    /// them it is.
    #[test]
    fn the_last_part_added_colours_the_letter_it_shares() {
        let styles = [setting(10), setting(20), setting(30)];
        let word = unit(TextUnit::Word, 2..3);
        let letter = unit(TextUnit::Letter, 0..8);
        let part = |k: usize| match k {
            0 => Part::Paragraphs(0..2),
            1 => Part::Units(&word),
            _ => Part::Units(&letter),
        };
        for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0], [0, 2, 1]] {
            let mut colours = PartColours::default();
            for k in order {
                colours.add(&part(k), &styles[k]);
            }
            let shown = |at: TextAt| {
                let (acting, whole) = colours.acting(at, &[]);
                assert!(whole);
                acting.colour(grey(0))
            };
            let ResolvedColor { rgb: top, .. } = grey(10 * (order[2] as u8 + 1));
            assert_eq!(shown(AT).rgb, top, "{order:?}");
            let aside = TextAt {
                word: Some(3),
                letter: Some(9),
                ..AT
            };
            assert_eq!(shown(aside), grey(10), "the paragraph alone");
            let elsewhere = TextAt { paragraph: 5, ..AT };
            assert_eq!(shown(elsewhere), grey(0));
        }
    }

    /// Changes that build on one another act in the order they were added, and past the most a
    /// colour passes through the earliest do not, which is told.
    #[test]
    fn changes_that_build_on_one_another_act_up_to_their_most() {
        let style = Style {
            text: vec![adding(1.0)],
            ..Style::default()
        };
        let own = [ColourStep::Set(grey(100))];
        for (parts, whole) in [(MAX_STEPS - 1, true), (MAX_STEPS, false)] {
            let mut colours = PartColours::default();
            for _ in 0..parts {
                colours.add(&Part::Paragraphs(0..2), &style);
            }
            let (acting, all) = colours.acting(AT, &own);
            assert_eq!(all, whole, "{parts}");
            let beneath = if whole { 100 } else { 0 };
            let red = acting.colour(grey(0)).rgb.r;
            assert_eq!(usize::from(red), beneath + parts);
        }
    }

    /// A colour set over very many changes is all that acts.
    #[test]
    fn a_colour_set_on_top_leaves_those_beneath_aside() {
        let (building, set) = (
            Style {
                text: vec![adding(1.0); MAX_STEPS],
                ..Style::default()
            },
            setting(50),
        );
        let mut colours = PartColours::default();
        for _ in 0..100 {
            colours.add(&Part::Paragraphs(0..2), &building);
        }
        colours.add(&Part::Paragraphs(1..2), &set);
        let (acting, whole) = colours.acting(AT, &[]);
        assert!(whole);
        assert_eq!(acting.colour(grey(0)), grey(50));
    }
}
