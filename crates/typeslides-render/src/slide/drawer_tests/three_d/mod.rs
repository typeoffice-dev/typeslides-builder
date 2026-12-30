//! 3-D shapes, pictures and lines drawn on a slide.

mod contours;
mod effects;
mod fronts;
mod lines;
mod pictures;
mod placement;
mod slide;
mod styles;
mod turned;

use typecore_draw::{Item, Solid, Surface};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use crate::grayscale::ColourMode;
use crate::slide::drawer_tests::picture::{BLIP, STRETCH};
use crate::slide::{RenderOptions, render_slide};
use crate::test_support::{Fixture, encoded_png};

/// A camera that sees the front straight on, and one that sees its left side and its top.
const FRONT: &str = "orthographicFront";
const TURNED: &str = "isometricOffAxis1Right";

/// The box every element of these tests stands in, in px.
const AT: (i64, i64, i64, i64) = (300, 200, 200, 140);

fn scene(camera: &str) -> String {
    format!(
        r#"<a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#
    )
}

/// A 3-D format of a top bevel 10 by 5 px and an extrusion `depth` px deep.
fn raised(depth: u32) -> String {
    format!(
        r#"<a:sp3d extrusionH="{}"><a:bevelT w="95250" h="47625"/></a:sp3d>"#,
        depth * 9525
    )
}

fn solid_fill(colour: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>"#)
}

/// A line `width` px wide in `colour`, with `rest` after its fill.
fn line(width: u32, colour: &str, rest: &str) -> String {
    format!(
        r#"<a:ln w="{}">{}{rest}</a:ln>"#,
        width * 9525,
        solid_fill(colour)
    )
}

fn frame((x, y, w, h): (i64, i64, i64, i64), attributes: &str, geometry: &str) -> String {
    let [x, y, w, h] = [x, y, w, h].map(|v| v * 9525);
    format!(
        r#"<a:xfrm{attributes}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom>"#
    )
}

/// A picture of the file [`quarters`] draws, its `p:spPr` holding `properties`.
fn picture(properties: &str) -> String {
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="7" name="e"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>{BLIP}{STRETCH}</p:blipFill><p:spPr>{properties}</p:spPr></p:pic>"#
    )
}

/// A shape whose `p:spPr` holds `properties`.
fn shape(properties: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="7" name="e"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{properties}</p:spPr></p:sp>"#
    )
}

/// A connector whose `p:spPr` holds `properties`.
fn connector(properties: &str) -> String {
    format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="7" name="e"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>{properties}</p:spPr></p:cxnSp>"#
    )
}

/// A group in the box [`AT`] whose `p:grpSpPr` holds `properties` after its place, around
/// `children`.
fn group(properties: &str, children: &str) -> String {
    let [x, y, w, h] = [AT.0, AT.1, AT.2, AT.3].map(|v| v * 9525);
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="8" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="{x}" y="{y}"/><a:chExt cx="{w}" cy="{h}"/></a:xfrm>{properties}</p:grpSpPr>{children}</p:grpSp>"#
    )
}

/// A picture file 40 by 28 px: its quarters red, green, blue and yellow, clear along the 4 px of
/// its left side and round its middle.
fn quarters() -> Vec<u8> {
    let (w, h) = (40u32, 28u32);
    let mut bytes = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let middle = (15..25).contains(&x) && (9..19).contains(&y);
            let colour: [u8; 3] = match (x < w / 2, y < h / 2) {
                (true, true) => [192, 0, 0],
                (false, true) => [0, 160, 80],
                (true, false) => [68, 114, 196],
                (false, false) => [255, 192, 0],
            };
            bytes.extend(colour);
            bytes.push(if middle || x < 4 { 0 } else { 255 });
        }
    }
    encoded_png(w, h, png::ColorType::Rgba, png::BitDepth::Eight, &bytes)
}

/// The first solid among `items`, groups opened.
fn solid_in(items: &[Item]) -> Option<&Solid> {
    items.iter().find_map(|item| match item {
        Item::Group(group) => solid_in(&group.items),
        Item::Warp(warp) => match warp.surface() {
            Surface::Solid(solid) => Some(solid),
            Surface::Sheet(_) => None,
        },
        Item::Path(_) | Item::Glyphs(_) | Item::Picture(_) => None,
    })
}

/// The pixels of a slide.
struct Pixels {
    width: usize,
    bytes: Vec<u8>,
}

impl Pixels {
    /// A slide of `elements` over the white of its page, one pixel to a px.
    fn of(elements: &str) -> Self {
        Self::seen(elements, None, ColourMode::Colour)
    }

    /// The same in `colour`, in a theme of the format scheme `styles`.
    fn seen(elements: &str, styles: Option<String>, colour: ColourMode) -> Self {
        Self::drawn(elements, styles, colour, 1.0)
    }

    /// The slide [`Pixels::of`] draws, `scale` pixels to a px.
    fn scaled(elements: &str, scale: f64) -> Self {
        Self::drawn(elements, None, ColourMode::Colour, scale)
    }

    fn drawn(elements: &str, styles: Option<String>, colour: ColourMode, scale: f64) -> Self {
        let deck = Fixture {
            slide: elements.to_owned(),
            fmt_scheme: styles,
            assets: vec![("media/p.png".into(), quarters())],
            slide_rels: vec![Relationship {
                id: "rIdP".into(),
                kind: RelKind::Image,
                target: RelTarget::Asset("media/p.png".into()),
            }],
            ..Fixture::default()
        }
        .deck();
        let options = RenderOptions {
            colour,
            ..RenderOptions::default()
        };
        let slide = render_slide(&deck, 0, &options).expect("a slide");
        let drawn =
            typecore_raster::render(&slide.list, slide.faces.as_slice(), scale).expect("pixels");
        Self {
            width: drawn.width() as usize,
            bytes: drawn.premultiplied().to_vec(),
        }
    }

    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let at = (y * self.width + x) * 4;
        [self.bytes[at], self.bytes[at + 1], self.bytes[at + 2]]
    }

    fn is_paper(&self, x: usize, y: usize) -> bool {
        self.at(x, y) == [255; 3]
    }

    /// How many pixels differ from those of `other` by more than `by` levels in a channel.
    fn apart(&self, other: &Self, by: u8) -> usize {
        self.bytes
            .chunks(4)
            .zip(other.bytes.chunks(4))
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > by))
            .count()
    }

    /// The first and the last column and row that show more than the page.
    fn extent(&self) -> [usize; 4] {
        let shown = |(k, pixel): (usize, &[u8])| {
            (pixel[..3] != [255; 3]).then_some((k % self.width, k / self.width))
        };
        let nothing = [usize::MAX, usize::MAX, 0, 0];
        self.bytes
            .chunks(4)
            .enumerate()
            .filter_map(shown)
            .fold(nothing, |[x0, y0, x1, y1], (x, y)| {
                [x0.min(x), y0.min(y), x1.max(x), y1.max(y)]
            })
    }
}
