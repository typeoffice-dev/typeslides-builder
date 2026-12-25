//! How a shape looks, as DrawingML: its geometry, its fill, its line and its shadow.

mod shade;
mod shadow;

use std::fmt::Write;

use shade::shade_xml;
pub(crate) use shadow::shadow_xml;

use super::escher::{Color, Props, prop};
use super::preset::{preset, takes_first_adjust};
use super::sheet::Shape;
use super::xml::{Context, REL_IMAGE, Rels, opacity as share, relative};

pub(crate) fn geometry_xml(s: &Shape) -> String {
    if let Some(name) = preset(s.shape_type) {
        let av = match s.props.get(prop::ADJUST_FIRST) {
            Some(v) if takes_first_adjust(name) => format!(
                "<a:gd name=\"adj\" fmla=\"val {}\"/>",
                i64::from(v as i32) * 100_000 / 21_600
            ),
            _ => String::new(),
        };
        return format!("<a:prstGeom prst=\"{name}\"><a:avLst>{av}</a:avLst></a:prstGeom>");
    }
    custom_geometry(&s.props)
        .unwrap_or_else(|| "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>".to_string())
}

/// The elements of an `IMsoArray` ([MS-ODRAW] 2.2.51): count, allocated count, element size,
/// then the elements.
fn array(data: &[u8]) -> Option<(usize, usize, &[u8])> {
    let count = super::record::u16_at(data, 0)? as usize;
    let size = match super::record::u16_at(data, 4)? {
        0xFFF0 => 4,
        n => n as usize,
    };
    Some((count, size, data.get(6..)?))
}

/// A path from a shape's vertices and segment information ([MS-ODRAW] 2.3.6).
fn custom_geometry(props: &Props) -> Option<String> {
    let (count, size, data) = array(props.complex(prop::VERTICES)?)?;
    let vertex = |i: usize| -> Option<(i64, i64)> {
        let at = i * size;
        match size {
            4 => Some((
                i64::from(super::record::u16_at(data, at)? as i16),
                i64::from(super::record::u16_at(data, at + 2)? as i16),
            )),
            8 => Some((
                i64::from(super::record::u32_at(data, at)? as i32),
                i64::from(super::record::u32_at(data, at + 4)? as i32),
            )),
            _ => None,
        }
    };
    let left = i64::from(props.get(prop::GEO_LEFT).unwrap_or(0) as i32);
    let top = i64::from(props.get(prop::GEO_TOP).unwrap_or(0) as i32);
    let w = i64::from(props.get(prop::GEO_RIGHT).unwrap_or(21_600) as i32) - left;
    let h = i64::from(props.get(prop::GEO_BOTTOM).unwrap_or(21_600) as i32) - top;
    let pt = |(x, y): (i64, i64)| format!("<a:pt x=\"{}\" y=\"{}\"/>", x - left, y - top);
    let mut path = String::new();
    let mut next = 0usize;
    // A segment never takes a vertex past the array's count, so a segment count that runs
    // past the vertices ends the path rather than spinning over nothing.
    let take = |n: usize, next: &mut usize, path: &mut String, tag: &str| {
        for _ in 0..n {
            if *next >= count {
                return;
            }
            if let Some(v) = vertex(*next) {
                let _ = write!(path, "<a:{tag}>{}</a:{tag}>", pt(v));
            }
            *next += 1;
        }
    };
    let segments = props.complex(prop::SEGMENTS).and_then(array);
    match segments {
        Some((n, 2, seg)) => {
            for i in 0..n {
                let Some(info) = super::record::u16_at(seg, i * 2) else {
                    break;
                };
                if next >= count {
                    break;
                }
                let kind = info >> 13;
                let segs = (info & 0x1FFF) as usize;
                match kind {
                    0 => take(segs.max(1), &mut next, &mut path, "lnTo"),
                    1 => {
                        for _ in 0..segs.max(1) {
                            if next >= count {
                                break;
                            }
                            let points: Vec<_> = (0..3).filter_map(|k| vertex(next + k)).collect();
                            next += 3;
                            if let [a, b, c] = points[..] {
                                let _ = write!(
                                    path,
                                    "<a:cubicBezTo>{}{}{}</a:cubicBezTo>",
                                    pt(a),
                                    pt(b),
                                    pt(c)
                                );
                            }
                        }
                    }
                    2 => take(1, &mut next, &mut path, "moveTo"),
                    3 => path.push_str("<a:close/>"),
                    4 => {}
                    // An escape: its vertex count is the low byte.
                    _ => next = next.saturating_add((info & 0xFF) as usize),
                }
            }
        }
        _ => {
            take(1, &mut next, &mut path, "moveTo");
            take(count.saturating_sub(1), &mut next, &mut path, "lnTo");
        }
    }
    if path.is_empty() {
        return None;
    }
    Some(format!(
        "<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/><a:pathLst><a:path w=\"{}\" h=\"{}\">{path}</a:path></a:pathLst></a:custGeom>",
        w.max(1),
        h.max(1)
    ))
}

/// Whether a shade or a picture that fills a shape turns with it.
fn turns_with_shape(props: &Props) -> bool {
    props.flag(prop::FILL_BOOLEANS, 5).unwrap_or(false)
}

/// The changes to the colours of a picture ([MS-ODRAW] 2.3.23), as the children of its `a:blip`.
pub(crate) fn recolored(props: &Props) -> String {
    let mut out = String::new();
    if let Some(clear) = props.get(prop::PICTURE_TRANSPARENT)
        && let Color::Rgb(r, g, b) = Color::read(clear)
    {
        let _ = write!(
            out,
            "<a:clrChange><a:clrFrom><a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\"/></a:clrFrom><a:clrTo><a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\"><a:alpha val=\"0\"/></a:srgbClr></a:clrTo></a:clrChange>"
        );
    }
    // A contrast is a gain: from 1 up its inverse is what is left to the full contrast.
    let gain = props
        .get(prop::PICTURE_CONTRAST)
        .map_or(1.0, |v| f64::from(v as i32) / 65536.0);
    let contrast = if gain > 1.0 {
        1.0 - 1.0 / gain
    } else {
        gain - 1.0
    };
    let bright = props
        .get(prop::PICTURE_BRIGHTNESS)
        .map_or(0.0, |v| f64::from(v as i32) / 32768.0);
    // The numbers are no finer than a hundredth of a percent.
    let percent = |part: f64| (part.clamp(-1.0, 1.0) * 10_000.0).round() as i64 * 10;
    let (bright, contrast) = (percent(bright), percent(contrast));
    if (bright, contrast) != (0, 0) {
        out.push_str("<a:lum");
        for (name, value) in [("bright", bright), ("contrast", contrast)] {
            if value != 0 {
                let _ = write!(out, " {name}=\"{value}\"");
            }
        }
        out.push_str("/>");
    }
    if props.flag(prop::PICTURE_BOOLEANS, 2) == Some(true) {
        out.push_str("<a:grayscl/>");
    }
    if props.flag(prop::PICTURE_BOOLEANS, 1) == Some(true) {
        out.push_str("<a:biLevel thresh=\"50000\"/>");
    }
    out
}

/// The fill of a property table; `default_filled` is whether an unstated fill is drawn.
pub(crate) fn fill_xml(
    props: &Props,
    cx: &Context<'_>,
    rels: &mut Rels,
    default_filled: bool,
) -> String {
    if !props.flag(prop::FILL_BOOLEANS, 4).unwrap_or(default_filled) {
        return "<a:noFill/>".into();
    }
    let color = Color::read(props.get(prop::FILL_COLOR).unwrap_or(0x00FF_FFFF));
    let back = Color::read(props.get(prop::FILL_BACK_COLOR).unwrap_or(0x00FF_FFFF));
    let opacity = props.get(prop::FILL_OPACITY);
    match props.get(prop::FILL_TYPE).unwrap_or(0) {
        1..=3 => {
            let blip = props
                .get(prop::FILL_BLIP)
                .and_then(|i| cx.pictures.get(i.saturating_sub(1) as usize))
                .and_then(Option::as_ref);
            match blip {
                Some(part) => {
                    let rid = rels.add(REL_IMAGE, &relative(part), false);
                    let ty = props.get(prop::FILL_TYPE);
                    let mode = if ty == Some(3) {
                        "<a:stretch><a:fillRect/></a:stretch>"
                    } else {
                        "<a:tile tx=\"0\" ty=\"0\" sx=\"100000\" sy=\"100000\" flip=\"none\" algn=\"tl\"/>"
                    };
                    // A pattern's bitmap is drawn in the fill colour where it is dark and the
                    // back colour where it is light, as a duotone of the two.
                    let recolor = if ty == Some(1) {
                        format!(
                            "<a:duotone>{}{}</a:duotone>",
                            cx.colors.color(color, None, None),
                            cx.colors.color(back, None, Some(color))
                        )
                    } else {
                        String::new()
                    };
                    let clear = opacity.map_or_else(String::new, |v| {
                        format!("<a:alphaModFix amt=\"{}\"/>", share(v))
                    });
                    let turns = u8::from(turns_with_shape(props));
                    format!(
                        "<a:blipFill dpi=\"0\" rotWithShape=\"{turns}\"><a:blip r:embed=\"{rid}\">{clear}{recolor}</a:blip><a:srcRect/>{mode}</a:blipFill>"
                    )
                }
                None => format!(
                    "<a:solidFill>{}</a:solidFill>",
                    cx.colors.color(color, opacity, None)
                ),
            }
        }
        ty @ 4..=8 => shade_xml(props, cx, ty),
        9 => "<a:noFill/>".into(),
        _ => format!(
            "<a:solidFill>{}</a:solidFill>",
            cx.colors.color(color, opacity, None)
        ),
    }
}

/// The widest line a package states, in EMU (ECMA-376 `ST_LineWidth`).
const WIDEST: u32 = 20_116_800;

/// Whether the lines of a shape of the type `shape_type` meet round where it does not state how:
/// those of ellipses, arcs, lines, and straight and curved connectors, as PowerPoint 16.114 reads
/// them. The others meet in a point.
fn meets_round(shape_type: u16) -> bool {
    matches!(shape_type, 3 | 19 | 20 | 32 | 37..=40)
}

/// The line of `s` as the element `tag`; `default_line` says whether a shape that states nothing
/// has one.
pub(crate) fn line_xml(s: &Shape, cx: &Context<'_>, default_line: bool, tag: &str) -> String {
    let props = &s.props;
    if !props.flag(prop::LINE_BOOLEANS, 3).unwrap_or(default_line) {
        return format!("<{tag}><a:noFill/></{tag}>");
    }
    let width = props.get(prop::LINE_WIDTH).unwrap_or(9525).min(WIDEST);
    let color = Color::read(props.get(prop::LINE_COLOR).unwrap_or(0));
    let fill_color = Color::read(props.get(prop::FILL_COLOR).unwrap_or(0x00FF_FFFF));
    let dash = match props.get(prop::LINE_DASHING).unwrap_or(0) {
        1 => "sysDash",
        2 => "sysDot",
        3 => "sysDashDot",
        4 => "sysDashDotDot",
        5 => "dot",
        6 => "dash",
        7 => "lgDash",
        8 => "dashDot",
        9 => "lgDashDot",
        10 => "lgDashDotDot",
        _ => "solid",
    };
    let compound = match props.get(prop::LINE_STYLE).unwrap_or(0) {
        1 => " cmpd=\"dbl\"",
        2 => " cmpd=\"thickThin\"",
        3 => " cmpd=\"thinThick\"",
        4 => " cmpd=\"tri\"",
        _ => "",
    };
    let head = |kind: u16, w: u16, l: u16, tag: &str| {
        let ty = match props.get(kind).unwrap_or(0) {
            1 => "triangle",
            2 => "stealth",
            3 => "diamond",
            4 => "oval",
            5 => "arrow",
            _ => return String::new(),
        };
        let size = |p: u16| match props.get(p).unwrap_or(1) {
            0 => "sm",
            2 => "lg",
            _ => "med",
        };
        format!(
            "<a:{tag} type=\"{ty}\" w=\"{}\" len=\"{}\"/>",
            size(w),
            size(l)
        )
    };
    let cap = match props.get(prop::LINE_CAP) {
        Some(0) => " cap=\"rnd\"",
        Some(1) => " cap=\"sq\"",
        _ => "",
    };
    // The whole line stands within the shape.
    let inside = match props.flag(prop::LINE_BOOLEANS, 6) {
        Some(true) => " algn=\"in\"",
        _ => "",
    };
    let join = match props.get(prop::LINE_JOIN) {
        Some(0) => "<a:bevel/>".to_string(),
        Some(2) => "<a:round/>".to_string(),
        None if meets_round(s.shape_type) => "<a:round/>".to_string(),
        _ => {
            let limit = props
                .get(prop::LINE_MITER_LIMIT)
                .map_or(8.0, |v| f64::from(v as i32) / 65536.0);
            let limit = (limit.max(0.0) * 100_000.0).round() as i64;
            format!("<a:miter lim=\"{}\"/>", limit.min(i64::from(i32::MAX)))
        }
    };
    format!(
        "<{tag} w=\"{width}\"{cap}{compound}{inside}><a:solidFill>{}</a:solidFill><a:prstDash val=\"{dash}\"/>{join}{}{}</{tag}>",
        cx.colors
            .color(color, props.get(prop::LINE_OPACITY), Some(fill_color)),
        head(
            prop::LINE_START_ARROW,
            prop::LINE_START_WIDTH,
            prop::LINE_START_LENGTH,
            "headEnd"
        ),
        head(
            prop::LINE_END_ARROW,
            prop::LINE_END_WIDTH,
            prop::LINE_END_LENGTH,
            "tailEnd"
        ),
    )
}

#[cfg(test)]
mod tests;
