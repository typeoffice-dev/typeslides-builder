//! The insert icons a slide layout's picture shows on its empty content placeholders, as the
//! 「새 슬라이드」 gallery of PowerPoint 16.114 draws them (measured on its gallery).
//!
//! - a picture, clip art, chart, table, media or SmartArt placeholder shows one icon box at its
//!   centre;
//! - a content placeholder (`obj`, or one of no type) shows six in three columns and two rows,
//!   one row of three when it is too short for two, one picture box when it is too narrow for
//!   three;
//! - every other placeholder shows nothing, and no placeholder shows its outline or prompt.
//!
//! The boxes keep their size whatever the placeholder's: measured in a gallery picture 176
//! pixels wide, a box is 14 pixels and two boxes stand 25 pixels apart, so they are drawn as
//! those parts of the slide's width; a placeholder narrower than a box takes a box its width.
//! The glyphs inside are TypeSlides's own.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    EdgeMode, Fill, FillRule, Item, Paint, Path, PathBuilder, PathItem, Point, Rect, Stroke,
};
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;

use typecore_render::error::RenderError;
use typecore_render::units::emu_px;

/// A box's side, as a part of the slide's width (14 of the gallery picture's 176 pixels).
const BOX: f64 = 14.0 / 176.0;
/// The gap between two boxes of the six (11 of 176 pixels: they stand 25 apart).
const GAP: f64 = 11.0 / 176.0;
/// The gap between the boxes of a single row of three (2.5 of 176 pixels).
const ROW_GAP: f64 = 2.5 / 176.0;
/// A box's outline and corners (1 and 2 of 176 pixels), and the part of it its glyph fills.
const OUTLINE: f64 = 1.0 / 176.0;
const CORNER: f64 = 2.0 / 176.0;
const GLYPH: f64 = 8.0 / 14.0;

/// The box's outline (measured `#EDEDED`) and the glyphs' colours.
const BOX_LINE: Rgb = Rgb::new(0xED, 0xED, 0xED);
const BLUE: Rgb = Rgb::new(0x4A, 0x8F, 0xC8);
const GREY: Rgb = Rgb::new(0x68, 0x68, 0x66);
const GREEN: Rgb = Rgb::new(0x56, 0x9A, 0x57);

/// What an insert button offers, each with a glyph of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InsertGlyph {
    /// A picture from a file.
    Picture,
    /// A SmartArt graphic.
    SmartArt,
    /// A picture from online.
    Online,
    /// A camera feed.
    Cameo,
    /// A video or audio clip.
    Media,
    /// A table.
    Table,
    /// A chart.
    Chart,
}

/// The six of a content placeholder, row by row.
const CONTENT: [InsertGlyph; 6] = [
    InsertGlyph::Picture,
    InsertGlyph::SmartArt,
    InsertGlyph::Online,
    InsertGlyph::Media,
    InsertGlyph::Table,
    InsertGlyph::Chart,
];

/// The boxes the layout of `scope` shows on its empty content placeholders, `width` the
/// slide's width.
pub(super) fn draw(
    scope: &Scope<'_>,
    tree: Option<&p::GroupShape>,
    width: f64,
) -> Result<Vec<Item>, RenderError> {
    let mut items = Vec::new();
    let Some(tree) = tree else {
        return Ok(items);
    };
    for choice in &tree.choice {
        let p::GroupShapeChoiceChoice::Sp(shape) = choice else {
            continue;
        };
        let node = Placed::Shape(shape);
        let Some(ph) = node.placeholder() else {
            continue;
        };
        let Some(xfrm) = scope.transform(node) else {
            continue;
        };
        let xfrm = xfrm.value;
        let (Some(off), Some(ext)) = (xfrm.off.as_deref(), xfrm.ext.as_deref()) else {
            continue;
        };
        let frame = Rect::new(emu_px(off.x), emu_px(off.y), emu_px(ext.cx), emu_px(ext.cy));
        for (icon, at) in placed(ph.type_.clone(), frame, width) {
            items.extend(icon_box(icon, at, width)?);
        }
    }
    Ok(items)
}

/// The boxes a placeholder of type `kind` (none: a content placeholder) in `frame` shows.
fn placed(kind: Option<p::PlaceholderType>, frame: Rect, width: f64) -> Vec<(InsertGlyph, Rect)> {
    use p::PlaceholderType as T;
    let one = match kind {
        Some(T::Pic | T::ClipArt) => Some(InsertGlyph::Picture),
        Some(T::Chart) => Some(InsertGlyph::Chart),
        Some(T::Tbl) => Some(InsertGlyph::Table),
        Some(T::Media) => Some(InsertGlyph::Media),
        Some(T::Dgm) => Some(InsertGlyph::SmartArt),
        None | Some(T::Obj) => None,
        Some(_) => return Vec::new(),
    };
    let side = BOX * width;
    let centre = Point::new(frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
    let single = |icon: InsertGlyph| {
        let side = side.min(frame.width);
        vec![(
            icon,
            Rect::new(centre.x - side / 2.0, centre.y - side / 2.0, side, side),
        )]
    };
    if let Some(icon) = one {
        return single(icon);
    }
    let (gap, row_gap) = (GAP * width, ROW_GAP * width);
    let (columns_gap, rows) = if frame.width >= 3.0 * side + 2.0 * gap {
        let rows = if frame.height >= 2.0 * side + gap {
            2
        } else {
            1
        };
        (gap, rows)
    } else if frame.width >= 3.0 * side + 2.0 * row_gap {
        (row_gap, 1)
    } else {
        return single(InsertGlyph::Picture);
    };
    let across = 3.0 * side + 2.0 * columns_gap;
    let down = f64::from(rows) * side + f64::from(rows - 1) * gap;
    let left = centre.x - across / 2.0;
    let top = centre.y - down / 2.0;
    CONTENT
        .iter()
        .take(3 * rows as usize)
        .enumerate()
        .map(|(i, icon)| {
            let (row, column) = (i / 3, i % 3);
            let x = left + column as f64 * (side + columns_gap);
            let y = top + row as f64 * (side + gap);
            (*icon, Rect::new(x, y, side, side))
        })
        .collect()
}

fn solid(rgb: Rgb) -> Paint {
    Paint::Solid(ResolvedColor::opaque(rgb))
}

fn filled(path: Path, rgb: Rgb) -> Item {
    Item::Path(PathItem::filled(
        path,
        Fill {
            paint: solid(rgb),
            rule: FillRule::NonZero,
        },
    ))
}

fn stroked(path: Path, rgb: Rgb, width: f64) -> Result<Item, RenderError> {
    Ok(Item::Path(PathItem::stroked(
        path,
        Stroke::new(solid(rgb), width)?,
    )))
}

/// A rectangle with corners of radius `r`.
fn rounded(rect: Rect, r: f64) -> Result<Path, RenderError> {
    let (x0, y0, x1, y1) = (rect.x, rect.y, rect.x + rect.width, rect.y + rect.height);
    let r = r.min(rect.width / 2.0).min(rect.height / 2.0);
    let mut b = PathBuilder::new();
    b.move_to(x0 + r, y0)
        .line_to(x1 - r, y0)
        .quad_to(Point::new(x1, y0), Point::new(x1, y0 + r))
        .line_to(x1, y1 - r)
        .quad_to(Point::new(x1, y1), Point::new(x1 - r, y1))
        .line_to(x0 + r, y1)
        .quad_to(Point::new(x0, y1), Point::new(x0, y1 - r))
        .line_to(x0, y0 + r)
        .quad_to(Point::new(x0, y0), Point::new(x0 + r, y0))
        .close();
    Ok(b.finish()?)
}

/// A polygon through `points`.
fn polygon(points: &[(f64, f64)]) -> Result<Path, RenderError> {
    let mut b = PathBuilder::new();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            b.move_to(*x, *y);
        } else {
            b.line_to(*x, *y);
        }
    }
    b.close();
    Ok(b.finish()?)
}

/// One box at `at`: white with a light outline, and the glyph of `icon` inside.
fn icon_box(icon: InsertGlyph, at: Rect, width: f64) -> Result<Vec<Item>, RenderError> {
    let line = (OUTLINE * width).min(at.width / 8.0);
    let outline = rounded(at, CORNER * width)?;
    let mut face = PathItem::filled(
        outline.clone(),
        Fill {
            paint: solid(Rgb::new(0xFF, 0xFF, 0xFF)),
            rule: FillRule::NonZero,
        },
    );
    face.stroke = Some(Stroke::new(solid(BOX_LINE), line)?);
    face.edges = EdgeMode::default();
    let mut items = vec![Item::Path(face)];
    let s = at.width * GLYPH;
    let g = Rect::new(
        at.x + (at.width - s) / 2.0,
        at.y + (at.height - s) / 2.0,
        s,
        s,
    );
    items.extend(insert_glyph(icon, g)?);
    Ok(items)
}

/// The glyph of `icon` drawn in the square `g`.
///
/// # Errors
///
/// [`RenderError`] when a path of the glyph cannot be built, which a square of no size gives.
pub fn insert_glyph(icon: InsertGlyph, g: Rect) -> Result<Vec<Item>, RenderError> {
    let mut items = Vec::new();
    let s = g.width;
    let thin = (s / 10.0).max(f64::EPSILON);
    let (x0, y0, x1, y1) = (g.x, g.y, g.x + g.width, g.y + g.height);
    let at_x = |f: f64| x0 + f * s;
    let at_y = |f: f64| y0 + f * s;
    match icon {
        InsertGlyph::Picture => {
            items.push(stroked(Path::rect(g)?, GREY, thin)?);
            items.push(filled(
                polygon(&[
                    (at_x(0.1), y1 - thin),
                    (at_x(0.45), at_y(0.45)),
                    (at_x(0.75), y1 - thin),
                ])?,
                BLUE,
            ));
            items.push(filled(
                Path::rect(Rect::new(at_x(0.65), at_y(0.15), 0.2 * s, 0.2 * s))?,
                BLUE,
            ));
        }
        InsertGlyph::Chart => {
            for (i, h) in [0.45, 0.8, 0.6].into_iter().enumerate() {
                let x = at_x(0.1 + i as f64 * 0.3);
                items.push(filled(
                    Path::rect(Rect::new(x, y1 - h * s, 0.22 * s, h * s))?,
                    BLUE,
                ));
            }
        }
        InsertGlyph::Table => {
            items.push(stroked(Path::rect(g)?, GREY, thin)?);
            for f in [1.0 / 3.0, 2.0 / 3.0] {
                items.push(filled(
                    Path::rect(Rect::new(x0, at_y(f) - thin / 2.0, s, thin))?,
                    GREY,
                ));
                items.push(filled(
                    Path::rect(Rect::new(at_x(f) - thin / 2.0, y0, thin, s))?,
                    GREY,
                ));
            }
        }
        InsertGlyph::Media => {
            items.push(stroked(Path::rect(g)?, GREY, thin)?);
            items.push(filled(
                polygon(&[
                    (at_x(0.35), at_y(0.25)),
                    (at_x(0.75), at_y(0.5)),
                    (at_x(0.35), at_y(0.75)),
                ])?,
                BLUE,
            ));
        }
        InsertGlyph::SmartArt => {
            let n = 0.3 * s;
            items.push(filled(Path::rect(Rect::new(at_x(0.35), y0, n, n))?, GREEN));
            items.push(filled(Path::rect(Rect::new(x0, y1 - n, n, n))?, GREEN));
            items.push(filled(Path::rect(Rect::new(x1 - n, y1 - n, n, n))?, GREEN));
            items.push(filled(
                Path::rect(Rect::new(at_x(0.5) - thin / 2.0, y0 + n, thin, s - 2.0 * n))?,
                GREY,
            ));
        }
        InsertGlyph::Cameo => {
            items.push(stroked(Path::rect(g)?, GREY, thin)?);
            items.push(filled(
                Path::rect(Rect::new(at_x(0.4), at_y(0.2), 0.2 * s, 0.2 * s))?,
                BLUE,
            ));
            items.push(filled(
                polygon(&[
                    (at_x(0.25), y1 - thin),
                    (at_x(0.35), at_y(0.5)),
                    (at_x(0.65), at_y(0.5)),
                    (at_x(0.75), y1 - thin),
                ])?,
                BLUE,
            ));
        }
        InsertGlyph::Online => {
            items.push(stroked(
                Path::rect(Rect::new(x0, y0, 0.8 * s, 0.7 * s))?,
                GREY,
                thin,
            )?);
            let c = (at_x(0.8), at_y(0.8));
            items.push(filled(
                Path::rect(Rect::new(c.0 - 0.2 * s, c.1 - thin, 0.4 * s, 2.0 * thin))?,
                BLUE,
            ));
            items.push(filled(
                Path::rect(Rect::new(c.0 - thin, c.1 - 0.2 * s, 2.0 * thin, 0.4 * s))?,
                BLUE,
            ));
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f64 = 960.0;

    fn kinds(kind: Option<p::PlaceholderType>, frame: Rect) -> Vec<InsertGlyph> {
        placed(kind, frame, W).into_iter().map(|(i, _)| i).collect()
    }

    #[test]
    fn a_large_content_placeholder_shows_six_boxes_a_short_one_three_a_small_one_one() {
        // The measured placeholders, in a 960 by 540 slide.
        let large = Rect::new(36.0, 120.0, 640.0, 380.0);
        assert_eq!(kinds(None, large), CONTENT);
        assert_eq!(kinds(Some(p::PlaceholderType::Obj), large), CONTENT);
        let short = Rect::new(36.0, 60.0, 300.0, 120.0);
        assert_eq!(kinds(None, short), CONTENT[..3]);
        let small = Rect::new(380.0, 220.0, 120.0, 90.0);
        assert_eq!(kinds(None, small), [InsertGlyph::Picture]);
    }

    #[test]
    fn a_kind_shows_its_own_box_at_the_centre_and_text_placeholders_none() {
        let frame = Rect::new(36.0, 120.0, 640.0, 380.0);
        let boxes = placed(Some(p::PlaceholderType::Chart), frame, W);
        assert_eq!(boxes.len(), 1);
        let (icon, at) = boxes[0];
        assert_eq!(icon, InsertGlyph::Chart);
        assert!((at.x + at.width / 2.0 - 356.0).abs() < 1e-9);
        assert!((at.width - W * BOX).abs() < 1e-9, "the box keeps its size");
        for kind in [
            p::PlaceholderType::Body,
            p::PlaceholderType::Title,
            p::PlaceholderType::Ftr,
            p::PlaceholderType::SldNum,
        ] {
            assert!(placed(Some(kind), frame, W).is_empty());
        }
        let tiny = Rect::new(380.0, 220.0, 40.0, 30.0);
        let (_, at) = placed(Some(p::PlaceholderType::Chart), tiny, W)[0];
        assert!(
            (at.width - 40.0).abs() < 1e-9,
            "a box no wider than its placeholder"
        );
    }
}
