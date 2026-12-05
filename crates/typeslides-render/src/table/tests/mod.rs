//! Tables drawn end to end from decks written as XML (SlideGlance 1's
//! `table/render.rs` tests, their SVG assertions rewritten on items).

mod cells;
mod edges;
mod grid;
mod words;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::kurbo::{PathEl, Shape as _};
use typecore_draw::{Affine, Group, Item, Paint, PathItem, Point, Rect};

use crate::slide::drawer_tests::text::{Fonts, all, walk};
use crate::slide::{RenderOptions, Rendered, render_slide};
use crate::test_support::Fixture;

/// EMU to the px.
pub(crate) const E: i64 = 9525;

/// A table frame at `(x, y)` px holding `tbl`.
pub(crate) fn frame_at((x, y): (i64, i64), tbl: &str) -> String {
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Table 1"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{}" y="{}"/><a:ext cx="{E}" cy="{E}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">{tbl}</a:graphicData></a:graphic></p:graphicFrame>"#,
        x * E,
        y * E
    )
}

/// An `a:tbl` whose `a:tblPr` holds `pr` (its attributes, a `>`, then its
/// children), with columns `columns` px wide and rows of `(height px,
/// cells)`.
pub(crate) fn tbl(pr: &str, columns: &[i64], rows: &[(i64, Vec<String>)]) -> String {
    let grid: String = columns
        .iter()
        .map(|w| format!(r#"<a:gridCol w="{}"/>"#, w * E))
        .collect();
    let rows: String = rows
        .iter()
        .map(|(h, cells)| format!(r#"<a:tr h="{}">{}</a:tr>"#, h * E, cells.concat()))
        .collect();
    format!("<a:tbl><a:tblPr {pr}</a:tblPr><a:tblGrid>{grid}</a:tblGrid>{rows}</a:tbl>")
}

/// An `a:tc` with `attrs`, holding `inner` (a `a:txBody`, a `a:tcPr`).
pub(crate) fn tc(attrs: &str, inner: &str) -> String {
    format!("<a:tc {attrs}>{inner}</a:tc>")
}

/// A `a:tcPr` holding `inner`.
pub(super) fn tc_pr(inner: &str) -> String {
    format!("<a:tcPr>{inner}</a:tcPr>")
}

/// A text body of one paragraph of one run of `text` with `r_pr`'s
/// attributes, in Calibri: a table cell's run that names no face takes
/// none from the theme (`typeslides_model::resolve`, run faces).
pub(crate) fn words(r_pr: &str, text: &str) -> String {
    format!(
        r#"<a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1800" {r_pr}><a:latin typeface="Calibri"/></a:rPr><a:t>{text}</a:t></a:r></a:p></a:txBody>"#
    )
}

pub(super) fn solid(hex: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{hex}"/></a:solidFill>"#)
}

/// A 1 pt line `tag` (`a:lnL`, `a:top`'s `a:ln`) in `hex`.
pub(super) fn line(tag: &str, hex: &str) -> String {
    format!(r#"<a:{tag} w="12700">{}</a:{tag}>"#, solid(hex))
}

/// A table style stated inside `a:tblPr`, holding `parts`.
pub(super) fn inline_style(parts: &str) -> String {
    format!(
        r#"<a:tableStyle styleId="{{ABCDEF00-0000-0000-0000-000000000000}}" styleName="Probe">{parts}</a:tableStyle>"#
    )
}

pub(super) fn colour(hex: &str) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), 1.0)
}

/// `slide` drawn with no fonts.
pub(super) fn render(slide: String) -> Rendered {
    render_with(slide, &RenderOptions::default())
}

/// `slide` drawn in DejaVu Sans as Calibri.
pub(super) fn render_text(slide: String) -> Rendered {
    let fonts = Fonts::new();
    render_with(slide, &fonts.options())
}

fn render_with(slide: String, options: &RenderOptions<'_>) -> Rendered {
    render_slide(
        &Fixture {
            slide,
            ..Fixture::default()
        }
        .deck(),
        0,
        options,
    )
    .expect("a slide")
}

/// The table's own group: the slide's first element.
pub(super) fn table_group(drawn: &Rendered) -> &Group {
    drawn
        .list
        .items
        .iter()
        .find_map(|i| match i {
            Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == "slide/0") => Some(g),
            _ => None,
        })
        .expect("the table's group")
}

/// Every path item under the table's group, with the map from its space to
/// the table's, in drawing order.
fn paths(drawn: &Rendered) -> Vec<(Affine, &PathItem)> {
    let table = table_group(drawn);
    let mut out = Vec::new();
    walk(&table.items, Affine::IDENTITY, &mut out);
    out.into_iter()
        .filter_map(|(at, i)| match i {
            Item::Path(p) => Some((at, p)),
            _ => None,
        })
        .collect()
}

fn solid_of(paint: &Paint) -> Option<ResolvedColor> {
    match paint {
        Paint::Solid(c) => Some(*c),
        _ => None,
    }
}

/// Each filled path's colour and its box in the table's px, in drawing
/// order.
pub(super) fn fills(drawn: &Rendered) -> Vec<(ResolvedColor, Rect)> {
    paths(drawn)
        .into_iter()
        .filter_map(|(at, p)| {
            let colour = solid_of(&p.fill.as_ref()?.paint)?;
            let b = p.path.to_kurbo().bounding_box();
            let rect = at.covering(Rect::new(b.x0, b.y0, b.x1 - b.x0, b.y1 - b.y0));
            Some((colour, rect))
        })
        .collect()
}

/// A stroked segment: its colour, its ends in the table's px, its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Segment {
    pub colour: ResolvedColor,
    pub from: Point,
    pub to: Point,
    pub width: f64,
}

/// Every stroked path's colour and ends, in drawing order.
pub(super) fn segments(drawn: &Rendered) -> Vec<Segment> {
    paths(drawn)
        .into_iter()
        .filter_map(|(at, p)| {
            let stroke = p.stroke.as_ref()?;
            let colour = solid_of(&stroke.paint)?;
            let points: Vec<Point> = p
                .path
                .to_kurbo()
                .elements()
                .iter()
                .filter_map(|el| match el {
                    PathEl::MoveTo(q) | PathEl::LineTo(q) => {
                        Some(at.apply(Point { x: q.x, y: q.y }))
                    }
                    _ => None,
                })
                .collect();
            Some(Segment {
                colour,
                from: *points.first()?,
                to: *points.last()?,
                width: stroke.width(),
            })
        })
        .collect()
}

/// The segments stroked in `hex`.
pub(super) fn stroked(drawn: &Rendered, hex: &str) -> Vec<Segment> {
    segments(drawn)
        .into_iter()
        .filter(|s| s.colour == colour(hex))
        .collect()
}

/// The left of the rectangle filled `hex`.
pub(super) fn filled_x(drawn: &Rendered, hex: &str) -> f64 {
    fills(drawn)
        .into_iter()
        .find(|(c, _)| *c == colour(hex))
        .unwrap_or_else(|| panic!("no fill {hex}"))
        .1
        .x
}

/// Every item of the drawing at any depth with its map to the slide.
pub(super) fn everything(drawn: &Rendered) -> Vec<(Affine, &Item)> {
    all(drawn)
}
