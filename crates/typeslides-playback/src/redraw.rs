//! Colours and text format at a position (`docs/design/playback.md`, 「상태를 그리기 목록으로」):
//! a group cannot recolour what it wraps, so an element whose colours or text format an effect
//! changes is drawn again by `typeslides-render` in the changed values, alone, and its group
//! takes the place of the one drawn at rest. A word, a letter or a range of paragraphs whose
//! colour changes is drawn so within its element's drawing.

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
    ElementStyle, FormatPart, RenderOptions, TextAt, TextFormat, render_element,
};

use crate::Frame;
use crate::colour::{ColourStep, colour};
use crate::error::{PlaybackError, Skipped};
use crate::graphic::GraphicTarget;
use crate::state::{SlideState, Style};
use crate::targets::{Target, is_piece};
use crate::timeline::{TextRange, Timeline, UnitTarget};
use typecore_render::merge::{absorb, replaced};

/// What draws an element of a slide again in another style: the slide's deck, fonts and
/// drawing options, which only the caller holds.
pub trait Redraw {
    /// The element keyed `key` drawn in `style`, alone, with the drawing options the slide at
    /// rest was drawn with ([`render_element`]); `None` when it draws nothing.
    ///
    /// # Errors
    ///
    /// [`PlaybackError::Render`] when the renderer refuses the element.
    fn element(&self, key: &str, style: &ElementStyle<'_>) -> Result<Option<Frame>, PlaybackError>;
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
    fn element(&self, key: &str, style: &ElementStyle<'_>) -> Result<Option<Frame>, PlaybackError> {
        let drawn = render_element(self.deck, self.index, key, style, &self.options)
            .map_err(PlaybackError::Render)?;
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
    parts: Vec<(Part, &'s Style)>,
    /// The parts of the text in a format of their own.
    formats: Vec<FormatPart<'s>>,
}

/// A part of an element's text.
enum Part {
    Paragraphs(usize, usize),
    /// Runs of units, `(paragraph, unit, indices)`.
    Units(Vec<(usize, TextUnit, Range<usize>)>),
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

impl Part {
    fn covers(&self, at: TextAt) -> bool {
        match self {
            Self::Paragraphs(first, last) => (*first..=*last).contains(&at.paragraph),
            Self::Units(units) => units.iter().any(|(paragraph, unit, indices)| {
                *paragraph == at.paragraph
                    && match unit {
                        TextUnit::Word => at.word.is_some_and(|w| indices.contains(&w)),
                        TextUnit::Letter => at.letter.is_some_and(|l| indices.contains(&l)),
                    }
            }),
        }
    }
}

/// What `redrawn` gives: the list drawn again (none when nothing changes) and the elements left
/// out.
pub(crate) type Redrawn = (Option<DisplayList>, Vec<Skipped>);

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
        let part = match (timeline.ranges.get(id), timeline.units.get(id)) {
            (Some(TextRange { first, last, .. }), _) => Some(Part::Paragraphs(*first, *last)),
            (None, Some(UnitTarget { units, .. })) => Some(Part::Units(units.clone())),
            (None, None) => None,
        };
        match part {
            None => styled.own = Some(&shape.style),
            Some(part) => {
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
                    styled
                        .formats
                        .extend(part_chars(&part, timeline, id).into_iter().map(
                            |(paragraph, chars)| FormatPart {
                                paragraph,
                                chars,
                                format,
                            },
                        ));
                }
                if !s.text.is_empty() {
                    styled.parts.push((part, s));
                }
            }
        }
    }
    if elements.is_empty() {
        return Ok((None, skipped));
    }
    let mut out = list.clone();
    let mut drawn: BTreeMap<String, Vec<Item>> = BTreeMap::new();
    for (key, styled) in &elements {
        let own = styled.own;
        let text = |at: TextAt, c: ResolvedColor| {
            let mut c = own.map_or(c, |s| colour(&s.text, c));
            for (part, s) in &styled.parts {
                if part.covers(at) {
                    c = colour(&s.text, c);
                }
            }
            c
        };
        let (fill, line) = (styled.steps(|s| &s.fill), styled.steps(|s| &s.line));
        let fill = (!fill.is_empty()).then(|| recolour(&fill));
        let line = (!line.is_empty()).then(|| recolour(&line));
        let colours_text = own.is_some_and(|s| !s.text.is_empty()) || !styled.parts.is_empty();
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
        let items = redraw.element(key, &style).and_then(|frame| {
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
    Ok((Some(out), skipped))
}

/// The paragraphs and characters `part` (the part of a shape's text the target `id` names)
/// covers: a range of paragraphs whole, a word's or a letter's characters.
fn part_chars(part: &Part, timeline: &Timeline, id: &str) -> Vec<(usize, (usize, usize))> {
    match part {
        Part::Paragraphs(first, last) => {
            // A range never covers more paragraphs than the shape's text holds.
            let shape = timeline.ranges.get(id).map(|r| r.shape.as_str());
            let count = shape
                .and_then(|s| timeline.texts.get(s))
                .map_or(0, |t| t.paragraphs.len());
            (*first..=(*last).min(count.saturating_sub(1)))
                .filter(|_| count > 0)
                .map(|p| (p, (0, usize::MAX)))
                .collect()
        }
        Part::Units(units) => {
            let Some(text) = timeline
                .units
                .get(id)
                .and_then(|u| timeline.texts.get(&u.shape))
            else {
                return Vec::new();
            };
            // A letter's format runs over the white space after it, as a word's does:
            // PowerPoint 16.114 underlined the space between two letters underlined by letter
            // (`testing/vrt/cases/playback-iterated`).
            units
                .iter()
                .flat_map(|(paragraph, unit, indices)| {
                    indices.clone().map(move |index| (*paragraph, *unit, index))
                })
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
                .collect()
        }
    }
}

/// The colour `steps` make of the one a part rests in.
fn recolour(steps: &[ColourStep]) -> impl Fn(ResolvedColor) -> ResolvedColor + '_ {
    move |c| colour(steps, c)
}
