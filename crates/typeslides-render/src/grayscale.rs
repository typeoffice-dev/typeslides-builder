//! Grayscale output: each element drawn as its black-and-white mode (`bwMode`,
//! `a:ST_BlackWhiteMode`) asks, as PowerPoint 16.114 for Mac shows a slide in grayscale
//! (`testing/powerpoint-probes/bw-modes`).
//!
//! Each rule here is the measurement's. A colour's grey `L` is its Rec. 709 luma over the
//! sRGB values, `0.2126 R + 0.7152 G + 0.0722 B`, rounded:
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
//! | `hidden` | nothing drawn | | |
//!
//! Text is drawn in its colour's `L` whatever the mode (the words of `black` and of `clr`
//! shapes alike). The slide's background is white unless `p:bg` states a mode of its own.
//!
//! The `bwMode` of a graphic frame and of a group changes nothing, `hidden` included: a table is
//! drawn as `gray` draws a shape, its borders in their `L`, a chart as no mode does, its lines
//! black, and a group's children by their own modes. Nor does an `a15:backgroundPr` (`bwMode`,
//! `bwPure`, `bwNormal`) of a picture or of `p:bgPr`.
//!
//! Glyph runs and warped text are the element's text; every other path is its fill or line by
//! the paint it takes. A filter's own colours (a shadow's, a glow's) are kept.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    ColorMatrix, Filter, FilterSpace, GradientStop, Group, Input, Item, Paint, Primitive, Stops,
};
use typecore_model::schema::a::BlackWhiteMode;

use typecore_render::error::RenderError;

/// How a slide's colours are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColourMode {
    /// In colour.
    #[default]
    Colour,
    /// In grayscale, each element by its `bwMode` (`p:prnPr@clrMode="gray"`).
    Grayscale,
}

/// What one mode makes of a fill, a line and a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Keep,
    Grey,
    Light,
    Inverse,
    Fixed(u8),
}

/// A mode's rules: fill, line, picture; `None` for a mode that draws nothing.
fn rules(mode: Option<&BlackWhiteMode>) -> Option<(Tone, Tone, Tone)> {
    use BlackWhiteMode as M;
    use Tone::{Fixed, Grey, Inverse, Keep, Light};
    Some(match mode {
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
    })
}

/// The Rec. 709 luma of `rgb`, unrounded.
fn luma(rgb: Rgb) -> f64 {
    0.2126 * f64::from(rgb.r) + 0.7152 * f64::from(rgb.g) + 0.0722 * f64::from(rgb.b)
}

/// `color` as `tone` makes it, its alpha kept.
fn toned(color: ResolvedColor, tone: Tone) -> ResolvedColor {
    let l = luma(color.rgb);
    let v = match tone {
        Tone::Keep => return color,
        Tone::Grey => l,
        Tone::Light => (l + 255.0) / 2.0,
        Tone::Inverse => 255.0 - l,
        Tone::Fixed(v) => f64::from(v),
    };
    // Within 0 to 255 by construction.
    let v = v.round().clamp(0.0, 255.0) as u8;
    ResolvedColor::new(Rgb::new(v, v, v), color.alpha)
}

/// `paint` as `tone` makes it.
fn paint(paint: &mut Paint, tone: Tone) -> Result<(), RenderError> {
    let stops = |stops: &Stops| {
        Stops::new(
            stops
                .as_slice()
                .iter()
                .map(|s| GradientStop {
                    offset: s.offset,
                    color: toned(s.color, tone),
                })
                .collect(),
        )
    };
    match paint {
        Paint::Solid(c) => *c = toned(*c, tone),
        Paint::Linear(g) => g.stops = stops(&g.stops)?,
        Paint::Radial(g) => g.stops = stops(&g.stops)?,
        Paint::Pattern(p) => {
            for item in &mut p.items {
                walk(item, (tone, tone, tone))?;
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

/// `item` with its fills, lines and pictures toned by `(fill, line, picture)` and its text
/// grey.
fn walk(item: &mut Item, (fill, line, picture): (Tone, Tone, Tone)) -> Result<(), RenderError> {
    match item {
        Item::Path(p) => {
            if let Some(f) = &mut p.fill {
                paint(&mut f.paint, fill)?;
            }
            if let Some(s) = &mut p.stroke {
                paint(&mut s.paint, line)?;
            }
        }
        Item::Glyphs(run) => {
            if let Some(f) = &mut run.fill {
                paint(&mut f.paint, Tone::Grey)?;
            }
            if let Some(s) = &mut run.stroke {
                paint(&mut s.paint, Tone::Grey)?;
            }
        }
        Item::Picture(p) => {
            if let Some(m) = matrix(picture) {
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
        Item::Group(g) => {
            for child in &mut g.items {
                walk(child, (fill, line, picture))?;
            }
        }
        Item::Warp(w) => {
            for child in &mut w.source_mut().items {
                walk(child, (Tone::Grey, Tone::Grey, Tone::Grey))?;
            }
        }
    }
    Ok(())
}

/// `item`, an element stating `mode`, as grayscale output draws it; `None` for a hidden one.
pub(crate) fn element(
    mut item: Item,
    mode: Option<&BlackWhiteMode>,
) -> Result<Option<Item>, RenderError> {
    let Some(rules) = rules(mode) else {
        return Ok(None);
    };
    walk(&mut item, rules)?;
    Ok(Some(item))
}

/// The slide's background item as grayscale output draws it: white unless `p:bg` states a
/// mode of its own.
pub(crate) fn background(
    item: Item,
    mode: Option<&BlackWhiteMode>,
) -> Result<Option<Item>, RenderError> {
    element(item, Some(mode.unwrap_or(&BlackWhiteMode::White)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(hex: u32) -> ResolvedColor {
        ResolvedColor::new(
            Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
            1.0,
        )
    }

    fn grey(c: ResolvedColor) -> u8 {
        assert!(c.rgb.r == c.rgb.g && c.rgb.g == c.rgb.b, "{c:?}");
        c.rgb.r
    }

    /// The fills and lines PowerPoint 16.114 showed in grayscale
    /// (`testing/powerpoint-probes/bw-modes`, slides 1, 5, 6 and 7).
    #[test]
    fn modes_tone_fills_and_lines_as_measured() {
        use BlackWhiteMode as M;
        let cases: [(Option<M>, u32, u8, u8); 10] = [
            (None, 0xFF0000, 0x36, 0x00),
            (Some(M::Auto), 0x00B050, 0x84, 0x00),
            (Some(M::Gray), 0xFF0000, 0x36, 0x36),
            (Some(M::LtGray), 0x00B050, 0xC1, 0xC1),
            (Some(M::LtGray), 0x000000, 0x80, 0x80),
            (Some(M::InvGray), 0xFF0000, 0xC9, 0xC9),
            (Some(M::GrayWhite), 0x000000, 0xFF, 0xA0),
            (Some(M::BlackWhite), 0x000000, 0xFF, 0x00),
            (Some(M::Black), 0xFFFFFF, 0x00, 0x00),
            (Some(M::Gray), 0x5B9BD5, 0x92, 0x92),
        ];
        for (mode, colour, fill, line) in cases {
            let (f, l, _) = rules(mode.as_ref()).expect("drawn");
            assert_eq!(
                grey(toned(rgb(colour), f)),
                fill,
                "{mode:?} fill {colour:06X}"
            );
            assert_eq!(
                grey(toned(rgb(colour), l)),
                line,
                "{mode:?} line {colour:06X}"
            );
        }
        assert_eq!(rules(Some(&M::Hidden)), None);
        assert_eq!(
            rules(Some(&M::Clr)),
            Some((Tone::Keep, Tone::Keep, Tone::Keep))
        );
    }

    /// Text is grey whatever the mode: 70AD47 drew 999999 under every mode.
    #[test]
    fn text_is_grey_under_every_mode() {
        use typecore_draw::{DisplayList, FaceRef, Fill, FillRule, GlyphRun, Point};
        let face = DisplayList::new(100.0, 100.0)
            .expect("a list")
            .add_face(FaceRef {
                family: "Calibri".into(),
                weight: 400,
                italic: false,
            })
            .expect("a face");
        for mode in [
            BlackWhiteMode::Black,
            BlackWhiteMode::White,
            BlackWhiteMode::Clr,
        ] {
            let mut run =
                GlyphRun::new(face, 12.0, Point::new(0.0, 0.0), String::new(), Vec::new())
                    .expect("a run");
            run.fill = Some(Fill {
                paint: Paint::Solid(rgb(0x70AD47)),
                rule: FillRule::NonZero,
            });
            let Some(Item::Glyphs(run)) = element(Item::Glyphs(run), Some(&mode)).unwrap() else {
                panic!("a run");
            };
            let Some(Paint::Solid(c)) = run.fill.map(|f| f.paint) else {
                panic!("a solid fill");
            };
            assert_eq!(grey(c), 0x99, "{mode:?}");
        }
    }

    /// The paints of the drawn slide's items, in order, groups opened.
    fn paints(items: &[Item], out: &mut Vec<(bool, ResolvedColor)>) {
        for item in items {
            match item {
                Item::Path(p) => {
                    if let Some(Paint::Solid(c)) = p.fill.as_ref().map(|f| &f.paint) {
                        out.push((true, *c));
                    }
                    if let Some(Paint::Solid(c)) = p.stroke.as_ref().map(|s| &s.paint) {
                        out.push((false, *c));
                    }
                }
                Item::Group(g) => paints(&g.items, out),
                _ => {}
            }
        }
    }

    /// A slide drawn in grayscale: the background white whatever its colour, each shape by
    /// its `bwMode`, a hidden one left out; in colour nothing changes.
    #[test]
    fn a_slide_in_grayscale_tones_each_shape_by_its_mode() {
        use crate::slide::{RenderOptions, render_slide};
        use crate::test_support::{Fixture, rect_shape};
        let shape = |id, x, mode: &str| {
            rect_shape(
                id,
                (x, 0, 50, 50),
                "",
                r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="38100"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln>"#,
            )
            .replacen("<p:spPr>", &format!("<p:spPr{mode}>"), 1)
        };
        let f = Fixture {
            slide: [
                shape(2, 0, ""),
                shape(3, 60, r#" bwMode="gray""#),
                shape(4, 120, r#" bwMode="hidden""#),
                shape(5, 180, r#" bwMode="clr""#),
            ]
            .concat(),
            slide_bg: r#"<p:bg><p:bgPr><a:solidFill><a:srgbClr val="5B9BD5"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#.into(),
            ..Fixture::default()
        };
        let deck = f.deck();
        let grey = RenderOptions {
            colour: ColourMode::Grayscale,
            ..RenderOptions::default()
        };
        let drawn = render_slide(&deck, 0, &grey).expect("drawn");
        let mut out = Vec::new();
        paints(&drawn.list.items, &mut out);
        let hex = |c: &ResolvedColor| format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b);
        let got: Vec<(bool, String)> = out.iter().map(|(f, c)| (*f, hex(c))).collect();
        let want: Vec<(bool, String)> = [
            (true, "FFFFFF"),
            (true, "363636"),
            (false, "000000"),
            (true, "363636"),
            (false, "848484"),
            (true, "FF0000"),
            (false, "00B050"),
        ]
        .iter()
        .map(|(f, c)| (*f, (*c).to_owned()))
        .collect();
        assert_eq!(got, want);
        let colour = render_slide(&deck, 0, &RenderOptions::default()).expect("drawn");
        let mut out = Vec::new();
        paints(&colour.list.items, &mut out);
        assert_eq!(hex(&out[0].1), "5B9BD5");
        assert_eq!(out.len(), 9, "four shapes and the background");
    }

    /// A frame's own `bwMode` changes nothing: a table's fills and borders are in their grey
    /// under every mode, `hidden` included (`bw-modes`, slide 2 of `frames`).
    #[test]
    fn a_table_is_drawn_in_its_greys_whatever_mode_its_frame_states() {
        use crate::slide::{RenderOptions, render_slide};
        use crate::table::tests::{frame_at, tbl, tc};
        use crate::test_support::Fixture;
        let border = |tag: &str, hex: &str| {
            format!(
                r#"<a:{tag} w="38100"><a:solidFill><a:srgbClr val="{hex}"/></a:solidFill></a:{tag}>"#
            )
        };
        let cell = tc(
            "",
            &format!(
                r#"<a:tcPr>{}{}{}{}<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></a:tcPr>"#,
                border("lnL", "FF0000"),
                border("lnR", "FF0000"),
                border("lnT", "00B050"),
                border("lnB", "00B050")
            ),
        );
        let table = tbl(">", &[80], &[(40, vec![cell])]);
        let options = RenderOptions {
            colour: ColourMode::Grayscale,
            ..RenderOptions::default()
        };
        for mode in [
            "",
            "clr",
            "invGray",
            "blackWhite",
            "black",
            "white",
            "hidden",
        ] {
            let attr = if mode.is_empty() {
                String::new()
            } else {
                format!(r#" bwMode="{mode}""#)
            };
            let f = Fixture {
                slide: frame_at((10, 10), &table).replacen(
                    "<p:graphicFrame>",
                    &format!("<p:graphicFrame{attr}>"),
                    1,
                ),
                ..Fixture::default()
            };
            let drawn = render_slide(&f.deck(), 0, &options).expect("drawn");
            let mut out = Vec::new();
            paints(&drawn.list.items, &mut out);
            let greys = |filled: bool| {
                let mut greys: Vec<u8> = out
                    .iter()
                    .filter(|(fill, _)| *fill == filled)
                    .map(|(_, c)| grey(*c))
                    .collect();
                greys.sort_unstable();
                greys.dedup();
                greys
            };
            assert_eq!(
                greys(true),
                [0x6E, 0xFF],
                "{mode}: the cell and the background"
            );
            assert_eq!(greys(false), [0x36, 0x84], "{mode}: the borders");
        }
    }
}
