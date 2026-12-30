//! Output that is not in the deck's colours: grayscale, and black and white alone. Each
//! element is drawn as its black-and-white mode (`bwMode`, `a:ST_BlackWhiteMode`) asks, as
//! PowerPoint 16.114 for Mac shows a slide in grayscale and prints one
//! (`testing/powerpoint-probes/bw-modes`).
//!
//! Each rule here is the measurement's. A colour's grey `L` is its Rec. 709 luma over the
//! sRGB values, `0.2126 R + 0.7152 G + 0.0722 B`, rounded. In grayscale:
//!
//! | mode | fill | line | picture |
//! | --- | --- | --- | --- |
//! | `clr` | as is | as is | as is |
//! | `auto`, none, `blackGray` | `L` | black | `L` |
//! | `gray` | `L` | `L` | `L` |
//! | `ltGray` | `(L + 255) / 2` | `(L + 255) / 2` | `(L + 255) / 2` |
//! | `invGray` | `255 - L` | `255 - L` | `255 - L` |
//! | `grayWhite` | white | A0A0A0 | white |
//! | `blackWhite` | white | black | white |
//! | `black` | black | black | black |
//! | `white` | white | white | white |
//! | `hidden` | not drawn | not drawn | not drawn |
//!
//! The words of a `hidden` shape are drawn in their colour's `L`, and in black and white alone
//! they are not drawn. A shape filled with a picture has that picture as its fill. A gradient
//! runs between what becomes of its stops.
//!
//! Words over a fill of their element or over a highlight are drawn in their colour's `L`
//! whatever the mode (those of `black` and of `clr` shapes alike); words over neither are
//! drawn as the mode draws a line, so an unfilled text box prints black words. A run's
//! underline and strikethrough go with its words.
//!
//! In black and white alone the modes that name a tone keep the table above, and an element
//! naming none loses its fill:
//!
//! | mode | fill | line | picture of its own | text |
//! | --- | --- | --- | --- | --- |
//! | `auto`, none | white | black | `L` | black |
//! | `blackGray` | `L` | black | `L` | black |
//! | `blackWhite` | white | black | white | black |
//! | every other | as in grayscale | as in grayscale | as in grayscale | as the line |
//!
//! A group's own mode is not read, its children state theirs; nor is an `a15:backgroundPr` of a
//! picture or of `p:bgPr`. A graphic frame's own mode is not read either, `hidden` included:
//!
//! | content | output | fill | line | text |
//! | --- | --- | --- | --- | --- |
//! | chart | grayscale | `L` | black | `L` |
//! | chart | black and white | `L` | `L` | black |
//! | table | grayscale | `L` | `L` | `L` |
//! | table | black and white | white | black | black |
//!
//! The slide's background is white unless `p:bg` states a mode of its own other than `hidden`.
//!
//! Glyph runs and warped text are the element's text; every other path is its fill or line by
//! the paint it takes, those a solid shows among them. A shadow, a glow and a picture's own
//! effects are toned with the element they are of:
//!
//! | mode | output | shadow, inner or outer | glow |
//! | --- | --- | --- | --- |
//! | `auto`, none | grayscale | `L` | as the fill |
//! | `auto`, none | black and white | black | as the fill |
//! | `blackGray` | both | `L` | as the fill |
//! | every other | both | as the line | as the fill |
//!
//! A 3D scene lights what a shape became, so a white one keeps the shades of its bevel: its fill
//! and its line take their tones first, the sides of its extrusion and its contour the tone of an
//! outer shadow. One whose mode makes it white with black lines is outlined in black where it
//! states no line.

use typecore_draw::{
    ColorMatrix, Filter, FilterSpace, GradientStop, Group, Input, Item, Paint, Primitive, Stops,
    Surface,
};
use typecore_model::schema::a::BlackWhiteMode;
use typecore_render::error::RenderError;
use typecore_render::fill::stops::eased_between;
use typecore_render::tones::{RaisedTones, Tone};

mod filters;
#[cfg(test)]
mod tests;
mod words;

/// How a slide's colours are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColourMode {
    /// In colour.
    #[default]
    Colour,
    /// In grayscale, each element by its `bwMode` (`p:prnPr@clrMode="gray"`).
    Grayscale,
    /// In black and white alone, each element by its `bwMode` (`p:prnPr@clrMode="bw"`).
    BlackAndWhite,
}

/// What one mode makes of an element's parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rules {
    fill: Tone,
    line: Tone,
    picture: Tone,
    /// Words over no fill.
    text: Tone,
    /// Words over their element's fill or over a highlight.
    text_on_fill: Tone,
    shadow: Tone,
    glow: Tone,
    /// Whether a path beside words is theirs, a highlight or a line under or through them. In
    /// a chart it is a mark of the chart's.
    lines_words: bool,
    /// Whether the paths that are no words' took their tone before a 3D scene lit them.
    is_lit: bool,
}

impl Rules {
    /// The same tone for every part.
    const fn all(tone: Tone) -> Self {
        Rules {
            fill: tone,
            line: tone,
            picture: tone,
            text: tone,
            text_on_fill: tone,
            shadow: tone,
            glow: tone,
            lines_words: true,
            is_lit: false,
        }
    }

    /// The tone of words, over a fill when `filled`.
    const fn words(&self, filled: bool) -> Tone {
        match filled {
            true => self.text_on_fill,
            false => self.text,
        }
    }
}

/// What an element shows, which settles the tones of its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown<'a> {
    /// A shape, a connector, a background or a frame none of the others is, by the mode it
    /// states.
    Shape(Option<&'a BlackWhiteMode>),
    /// A picture, or an object shown by its preview picture, by the mode it states.
    Picture(Option<&'a BlackWhiteMode>),
    /// A chart.
    Chart,
    /// A table.
    Table,
}

/// What becomes of the parts of an element showing `shown` in the colours of `output`; `None`
/// for one that is not drawn.
fn rules(output: ColourMode, shown: Shown<'_>) -> Option<Rules> {
    match (output, shown) {
        (ColourMode::Colour, _) => Some(Rules::all(Tone::Keep)),
        (ColourMode::Grayscale, Shown::Shape(mode) | Shown::Picture(mode)) => greys(mode),
        (ColourMode::BlackAndWhite, Shown::Shape(mode)) => blacks(mode).map(|rules| Rules {
            picture: rules.fill,
            ..rules
        }),
        (ColourMode::BlackAndWhite, Shown::Picture(mode)) => blacks(mode),
        (ColourMode::Grayscale, Shown::Table) => Some(Rules::all(Tone::Grey)),
        (ColourMode::Grayscale, Shown::Chart) => greys(None).map(|rules| Rules {
            text: Tone::Grey,
            lines_words: false,
            ..rules
        }),
        (ColourMode::BlackAndWhite, Shown::Table) => blacks(None),
        (ColourMode::BlackAndWhite, Shown::Chart) => Some(Rules {
            text: Tone::Fixed(0),
            text_on_fill: Tone::Fixed(0),
            lines_words: false,
            ..Rules::all(Tone::Grey)
        }),
    }
}

/// The parts of an element of `mode` in grayscale.
fn greys(mode: Option<&BlackWhiteMode>) -> Option<Rules> {
    use BlackWhiteMode as M;
    use Tone::{Fixed, Grey, Inverse, Keep, Light};
    let (fill, line, picture) = match mode {
        Some(M::Clr) => (Keep, Keep, Keep),
        None | Some(M::Auto | M::BlackGray | M::Unknown(_)) => (Grey, Fixed(0), Grey),
        Some(M::Gray) => (Grey, Grey, Grey),
        Some(M::LtGray) => (Light, Light, Light),
        Some(M::InvGray) => (Inverse, Inverse, Inverse),
        Some(M::GrayWhite) => (Fixed(255), Fixed(0xA0), Fixed(255)),
        Some(M::BlackWhite) => (Fixed(255), Fixed(0), Fixed(255)),
        Some(M::Black) => (Fixed(0), Fixed(0), Fixed(0)),
        Some(M::White) => (Fixed(255), Fixed(255), Fixed(255)),
        Some(M::Hidden) => return None,
    };
    let shadow = match mode {
        None | Some(M::Auto | M::BlackGray | M::Unknown(_)) => Grey,
        _ => line,
    };
    Some(Rules {
        fill,
        line,
        picture,
        text: line,
        text_on_fill: Grey,
        shadow,
        glow: fill,
        lines_words: true,
        is_lit: false,
    })
}

/// The parts of an element of `mode` in black and white alone.
fn blacks(mode: Option<&BlackWhiteMode>) -> Option<Rules> {
    use BlackWhiteMode as M;
    let grey = greys(mode)?;
    let (fill, shadow) = match mode {
        None | Some(M::Auto | M::Unknown(_)) => (Tone::Fixed(255), Tone::Fixed(0)),
        _ => (grey.fill, grey.shadow),
    };
    Some(Rules {
        fill,
        text_on_fill: grey.line,
        shadow,
        glow: fill,
        ..grey
    })
}

/// `paint` as `tone` makes it.
fn paint(paint: &mut Paint, tone: Tone) -> Result<(), RenderError> {
    let stops = |stops: &Stops| {
        if let Some(eased) = eased_between(stops, |color| tone.of(color))? {
            return Ok(eased);
        }
        Stops::new(
            stops
                .as_slice()
                .iter()
                .map(|s| GradientStop {
                    offset: s.offset,
                    color: tone.of(s.color),
                })
                .collect(),
        )
    };
    match paint {
        Paint::Solid(c) => *c = tone.of(*c),
        Paint::Linear(g) => g.stops = stops(&g.stops)?,
        Paint::Radial(g) => g.stops = stops(&g.stops)?,
        Paint::Pattern(p) => {
            for item in &mut p.items {
                walk(item, Rules::all(tone), false)?;
            }
        }
    }
    Ok(())
}

/// The colour matrix taking a picture to `tone`, over sRGB values.
fn matrix(tone: Tone) -> Option<ColorMatrix> {
    let (kr, kg, kb) = (0.2126, 0.7152, 0.0722);
    let (scale, offset) = match tone {
        Tone::Keep => return None,
        Tone::Grey => (1.0, 0.0),
        Tone::Light => (0.5, 0.5),
        Tone::Inverse => (-1.0, 1.0),
        Tone::Fixed(v) => (0.0, f64::from(v) / 255.0),
    };
    let row = [scale * kr, scale * kg, scale * kb, 0.0, offset];
    let mut m = [0.0; 20];
    for channel in 0..3 {
        m[channel * 5..channel * 5 + 5].copy_from_slice(&row);
    }
    m[18] = 1.0;
    Some(ColorMatrix::Matrix(Box::new(m)))
}

/// `item` with each of its parts toned by `rules`, over a fill of its element when `filled`.
fn walk(item: &mut Item, rules: Rules, filled: bool) -> Result<(), RenderError> {
    if rules == Rules::all(Tone::Keep) {
        return Ok(());
    }
    match item {
        Item::Path(_) if rules.is_lit => {}
        Item::Path(p) => {
            // A piece of a face outlined in its own paint closes the seam to the next piece.
            let seam = matches!((&p.fill, &p.stroke), (Some(f), Some(s)) if f.paint == s.paint);
            if let Some(f) = &mut p.fill {
                paint(&mut f.paint, rules.fill)?;
            }
            if let Some(s) = &mut p.stroke {
                paint(&mut s.paint, if seam { rules.fill } else { rules.line })?;
            }
        }
        Item::Glyphs(run) => {
            let tone = rules.words(filled);
            if let Some(f) = &mut run.fill {
                paint(&mut f.paint, tone)?;
            }
            if let Some(s) = &mut run.stroke {
                paint(&mut s.paint, tone)?;
            }
        }
        Item::Picture(p) => {
            if let Some(m) = matrix(rules.picture) {
                let region = p.dest();
                let filter = Filter::new(
                    region,
                    vec![Primitive::ColorMatrix {
                        input: Input::SourceGraphic,
                        matrix: m,
                    }],
                )?
                .with_space(FilterSpace::Srgb);
                let mut group = Group::new(vec![item.clone()]);
                group.filter = Some(Box::new(filter));
                *item = Item::Group(group);
            }
        }
        Item::Group(g) => within(g, rules, filled)?,
        Item::Warp(w) => {
            let rules = match w.surface_mut() {
                Surface::Sheet(_) => Rules::all(rules.words(filled)),
                Surface::Solid(solid) => {
                    // What the drawing does not cover of a solid in one mode with its words.
                    if !rules.is_lit {
                        *solid = solid.toned(|colour| rules.shadow.of(colour));
                    }
                    rules
                }
            };
            within(w.source_mut(), rules, filled)?;
        }
    }
    Ok(())
}

/// What `group` draws with each of its parts toned by `rules`, over a fill of its element when
/// `filled`.
fn within(group: &mut Group, rules: Rules, filled: bool) -> Result<(), RenderError> {
    // What a picture's own effects make of it is toned, not the picture they start from.
    let own = group.filter.as_deref().is_some_and(filters::recolours)
        && filters::pictures_alone(&group.items);
    if !own {
        match rules.lines_words && words::are_in(&group.items) {
            true => words::walk(&mut group.items, rules, filled)?,
            false => {
                let mut filled = filled;
                for child in &mut group.items {
                    let fills = words::fills(child);
                    walk(child, rules, filled)?;
                    filled |= fills;
                }
            }
        }
    }
    if let Some(filter) = &mut group.filter {
        let last = match own {
            true => rules.picture,
            false => Tone::Grey,
        };
        **filter = filters::toned(filter, rules, last)?;
    }
    Ok(())
}

/// The tones an element in a 3D scene showing `shown` takes in the colours of `output` before the
/// scene lights it; `None` for one that keeps its colours or is not drawn.
pub(crate) fn raised(output: ColourMode, shown: Shown<'_>) -> Option<RaisedTones> {
    let rules = rules(output, shown).filter(|rules| *rules != Rules::all(Tone::Keep))?;
    Some(RaisedTones {
        fill: rules.fill,
        line: rules.line,
        side: rules.shadow,
        outlined: matches!(shown, Shown::Shape(_))
            && rules.fill == Tone::Fixed(255)
            && rules.line == Tone::Fixed(0),
    })
}

/// `item`, an element showing `shown`, in the colours of `output`; `None` when nothing of it is
/// drawn.
///
/// An element in a 3D scene (`is_lit`) was drawn in the tones [`raised`] gives it, so its words,
/// its picture and its effects are left to tone.
pub(crate) fn element(
    mut item: Item,
    output: ColourMode,
    shown: Shown<'_>,
    is_lit: bool,
) -> Result<Option<Item>, RenderError> {
    let kept = Rules::all(Tone::Keep);
    let lit = |rules: Rules| Rules {
        is_lit: is_lit && rules != kept,
        ..rules
    };
    let Some(rules) = rules(output, shown).map(lit) else {
        let words = match output {
            ColourMode::Grayscale => words::alone(item),
            ColourMode::Colour | ColourMode::BlackAndWhite => None,
        };
        return match words {
            Some(mut words) => {
                walk(&mut words, Rules::all(Tone::Grey), false)?;
                Ok(Some(words))
            }
            None => Ok(None),
        };
    };
    walk(&mut item, rules, false)?;
    Ok(Some(item))
}

/// The slide's background item in the colours of `output`, which are not the deck's own: white
/// unless `p:bg` states a mode of its own that draws one.
pub(crate) fn background(
    item: Item,
    output: ColourMode,
    mode: Option<&BlackWhiteMode>,
) -> Result<Option<Item>, RenderError> {
    let mode = mode
        .filter(|mode| **mode != BlackWhiteMode::Hidden)
        .unwrap_or(&BlackWhiteMode::White);
    element(item, output, Shown::Shape(Some(mode)), false)
}
