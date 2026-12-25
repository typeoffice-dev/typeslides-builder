//! The DrawingML and PresentationML a binary shape is written as.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Write;

use super::escher::{Color, Props, prop};
use super::preset::{preset, takes_first_adjust, text_warp};
use super::sheet::{EMU_PER_MASTER, Interactive, Scheme, Shape};
use super::table;
use super::text::{Chars, Field, MasterStyle, Para, Text, TextColor};
use super::{LayoutText, Placeholder};
use crate::ids::ShapeNumbers;

/// The scheme colour names a binary scheme index is written as, under the colour map every
/// converted master states.
const SCHEME_NAMES: [&str; 8] = [
    "bg1", "tx1", "bg2", "tx2", "accent1", "accent2", "hlink", "folHlink",
];

/// XML text with the five predefined entities escaped, and characters XML cannot hold dropped.
pub(crate) fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// How scheme colours are written: by name, where the sheet uses its master's scheme, or
/// resolved to RGB against the sheet's own scheme.
#[derive(Clone, Copy)]
pub(crate) enum Colors<'a> {
    Named(&'a Scheme),
    Resolved(&'a Scheme),
}

impl Colors<'_> {
    fn scheme(&self) -> &Scheme {
        match self {
            Colors::Named(s) | Colors::Resolved(s) => s,
        }
    }

    fn scheme_color(&self, index: u8, alpha: Option<u32>) -> String {
        let alpha = alpha_child(alpha);
        match self {
            Colors::Named(_) if (index as usize) < SCHEME_NAMES.len() => format!(
                "<a:schemeClr val=\"{}\">{alpha}</a:schemeClr>",
                SCHEME_NAMES[index as usize]
            ),
            _ => {
                let [r, g, b] = self.scheme().get(index as usize).copied().unwrap_or([0; 3]);
                format!("<a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\">{alpha}</a:srgbClr>")
            }
        }
    }

    /// A drawing colour; a system colour (the shape's own fill or line) is `own`.
    pub fn color(&self, c: Color, alpha: Option<u32>, own: Option<Color>) -> String {
        match c {
            Color::Rgb(r, g, b) => format!(
                "<a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\">{}</a:srgbClr>",
                alpha_child(alpha)
            ),
            Color::Scheme(i) => self.scheme_color(i, alpha),
            Color::System(_) => match own {
                Some(o) if !matches!(o, Color::System(_)) => self.color(o, alpha, None),
                _ => format!(
                    "<a:srgbClr val=\"000000\">{}</a:srgbClr>",
                    alpha_child(alpha)
                ),
            },
        }
    }

    pub fn text_color(&self, c: TextColor) -> String {
        match c {
            TextColor::Rgb(r, g, b) => format!("<a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\"/>"),
            TextColor::Scheme(i) => self.scheme_color(i, None),
        }
    }
}

fn alpha_child(alpha: Option<u32>) -> String {
    match alpha {
        Some(a) if a < 65536 => format!("<a:alpha val=\"{}\"/>", u64::from(a) * 100_000 / 65536),
        _ => String::new(),
    }
}

/// EMU of a length in master units.
pub(crate) fn emu(master: f64) -> i64 {
    (master * EMU_PER_MASTER).round() as i64
}

/// The relationships a sheet's shapes need: pictures and hyperlinks, numbered from `rId2` (the
/// first is the layout or master).
#[derive(Default)]
pub(crate) struct Rels {
    pub entries: Vec<(String, String, String, bool)>,
    /// Where an entry of a kind and a target stands in `entries`.
    index: HashMap<(String, String), usize>,
}

impl Rels {
    /// The identifier of a relationship of `kind` to `target`, added when new.
    pub fn add(&mut self, kind: &str, target: &str, external: bool) -> String {
        let key = (kind.to_string(), target.to_string());
        if let Some(&at) = self.index.get(&key) {
            return self.entries[at].0.clone();
        }
        let id = format!("rId{}", self.entries.len() + 1);
        self.index.insert(key, self.entries.len());
        self.entries
            .push((id.clone(), kind.into(), target.into(), external));
        id
    }

    pub fn xml(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        );
        for (id, kind, target, external) in &self.entries {
            let _ = write!(
                out,
                "<Relationship Id=\"{id}\" Type=\"{kind}\" Target=\"{}\"{}/>",
                esc(target),
                if *external {
                    " TargetMode=\"External\""
                } else {
                    ""
                }
            );
        }
        out.push_str("</Relationships>");
        out
    }
}

pub(crate) const REL_IMAGE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
pub(crate) const REL_HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
pub(crate) const REL_SLIDE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide";

/// What writing a sheet's shapes needs from the document.
pub(crate) struct Context<'a> {
    pub colors: Colors<'a>,
    pub fonts: &'a [String],
    /// The part name of each picture of the blip store, by one-based index.
    pub pictures: &'a [Option<String>],
    /// Hyperlink targets by `ExHyperlink` identifier, sorted by it: the address and the location.
    pub hyperlinks: &'a [(u32, String, String)],
    /// The part name of each slide by its slide identifier, sorted by it, for jump links.
    pub slide_parts: &'a [(u32, String)],
    /// The text styles of the master, by text type, for text outside placeholders.
    pub styles: &'a [(u16, MasterStyle)],
    /// The rectangles of the layout's placeholders by placeholder type ([`rect_type`]): a
    /// slide's placeholder at its layout's rectangle states none of its own.
    pub master_rects: &'a [(&'static str, [i64; 4])],
    /// The placeholders of the slide's standard layout, whose text styles a slide's placeholder
    /// states over.
    pub layout: &'a [Placeholder],
    /// The anchoring (`ANCHOR_TEXT`) the master's placeholders state, by placeholder type
    /// ([`rect_type`]).
    pub master_anchors: &'a [(&'static str, u32)],
    /// The part written, which seeds the identifiers of its text fields.
    pub part: &'a str,
    /// The number of the slide written, which its slide number fields print; `None` on a
    /// master, a layout and a notes master, whose fields print the number placeholder.
    pub slide_number: Option<usize>,
    /// The bytes the part may hold at most, which writing stops at.
    pub cap: usize,
    /// Whether writing passed `cap` and stopped.
    pub exceeded: Cell<bool>,
    /// How many groups that say they are a table were written as groups, their shapes being none.
    pub groups_of_tables: Cell<usize>,
}

impl Context<'_> {
    /// Whether `written` bytes of the part pass its cap; once passed, every later answer is
    /// yes, so the writers return as they find out.
    pub(crate) fn over(&self, written: usize) -> bool {
        if written > self.cap {
            self.exceeded.set(true);
        }
        self.exceeded.get()
    }
}

/// A text field's identifier: a GUID made from the part, the shape and the character it stands
/// on, so the same deck gives the same identifiers.
pub(crate) fn field_id(part: &str, shape: u32, at: usize) -> String {
    use sha1::{Digest, Sha1};
    let h = Sha1::digest(format!("{part}:{shape}:{at}").as_bytes());
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:04X}-{:012X}}}",
        u32::from_be_bytes([h[0], h[1], h[2], h[3]]),
        u16::from_be_bytes([h[4], h[5]]),
        u16::from_be_bytes([h[6], h[7]]),
        u16::from_be_bytes([h[8], h[9]]),
        u64::from_be_bytes([0, 0, h[10], h[11], h[12], h[13], h[14], h[15]])
    )
}

/// The OOXML placeholder type of a binary placeholder.
pub(crate) fn placeholder_type(kind: u8) -> Option<&'static str> {
    Some(match kind {
        1 | 13 | 17 => "title",
        2 | 14 | 18 => "body",
        3 | 15 => "ctrTitle",
        4 | 16 => "subTitle",
        5 | 11 => "sldImg",
        6 | 12 => "body",
        7 => "dt",
        8 => "sldNum",
        9 => "ftr",
        10 => "hdr",
        19 | 25 => "obj",
        20 => "chart",
        21 => "tbl",
        22 => "clipArt",
        23 => "dgm",
        24 => "media",
        26 => "pic",
        _ => return None,
    })
}

/// The numbers of the shapes of a part, each shape's own numbers and those of its descendants.
pub(crate) fn shape_numbers(shapes: &[Shape]) -> ShapeNumbers {
    fn collect(shapes: &[Shape], out: &mut Vec<u32>) {
        for s in shapes {
            out.push(s.spid);
            collect(&s.children, out);
        }
    }
    let mut all = Vec::new();
    collect(shapes, &mut all);
    ShapeNumbers::new(all)
}

/// Writes `shapes` into `out`, each identified by its shape identifier as PowerPoint 16.114
/// converts it, and a shape without one, or with one another shape holds, numbered by `ids`.
pub(crate) fn write_shapes(
    out: &mut String,
    shapes: &[Shape],
    cx: &Context<'_>,
    rels: &mut Rels,
    ids: &mut ShapeNumbers,
) {
    for s in shapes {
        if cx.over(out.len()) {
            return;
        }
        write_shape(out, s, cx, rels, ids);
    }
}

fn write_shape(
    out: &mut String,
    s: &Shape,
    cx: &Context<'_>,
    rels: &mut Rels,
    ids: &mut ShapeNumbers,
) {
    let id = ids.claim(s.spid);
    let name = s
        .props
        .string(prop::NAME)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| default_name(s, id));
    let descr = s
        .props
        .string(prop::DESCRIPTION)
        .map(|d| format!(" descr=\"{}\"", esc(&d)))
        .unwrap_or_default();
    let hidden = if s.hidden { " hidden=\"1\"" } else { "" };
    let click = s.click.and_then(|c| link_xml("a:hlinkClick", c, cx, rels));
    let c_nv_pr = format!(
        "<p:cNvPr id=\"{id}\" name=\"{}\"{descr}{hidden}>{}</p:cNvPr>",
        esc(&name),
        click.unwrap_or_default()
    );
    let ph = placeholder_xml(s);

    if !s.children.is_empty() || s.child_space.is_some() {
        let [x, y, w, h] = s.rect;
        if let Some((graphic, h)) = table::graphic(s, cx, rels) {
            let _ = write!(
                out,
                "<p:graphicFrame><p:nvGraphicFramePr>{c_nv_pr}<p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr>{ph}</p:nvPr></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm>{graphic}</p:graphicFrame>"
            );
            return;
        }
        let [cx0, cy0, cw, ch] = s.child_space.unwrap_or(s.rect);
        let _ = write!(
            out,
            "<p:grpSp><p:nvGrpSpPr>{c_nv_pr}<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm{}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/><a:chOff x=\"{cx0}\" y=\"{cy0}\"/><a:chExt cx=\"{cw}\" cy=\"{ch}\"/></a:xfrm></p:grpSpPr>",
            xfrm_attributes(s)
        );
        write_shapes(out, &s.children, cx, rels, ids);
        out.push_str("</p:grpSp>");
        return;
    }

    let picture = s.props.get(prop::PIB).filter(|_| {
        s.shape_type == 75 || (s.text.is_none() && preset(s.shape_type) == Some("rect"))
    });
    if let Some(pib) = picture
        && let Some(Some(part)) = cx.pictures.get(pib.saturating_sub(1) as usize)
    {
        let rid = rels.add(REL_IMAGE, &relative(part), false);
        let crop = |p: u16| {
            s.props
                .get(p)
                .map(|v| i64::from(v as i32) * 100_000 / 65536)
                .unwrap_or(0)
        };
        let (t, b, l, r) = (
            crop(prop::CROP_TOP),
            crop(prop::CROP_BOTTOM),
            crop(prop::CROP_LEFT),
            crop(prop::CROP_RIGHT),
        );
        let src = if (t, b, l, r) == (0, 0, 0, 0) {
            String::new()
        } else {
            format!("<a:srcRect l=\"{l}\" t=\"{t}\" r=\"{r}\" b=\"{b}\"/>")
        };
        let _ = write!(
            out,
            "<p:pic><p:nvPicPr>{c_nv_pr}<p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr>{ph}</p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed=\"{rid}\"/>{src}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{}</p:spPr></p:pic>",
            xfrm(s),
            line_xml(&s.props, cx, false, "a:ln")
        );
        return;
    }

    let connector = (32..=40).contains(&s.shape_type) || s.shape_type == 20;
    let wordart = text_warp(s.shape_type).is_some();
    // A placeholder states only what it sets itself; the rest it takes from its layout.
    let placeholder = s.placeholder.is_some();
    let geometry = if placeholder && s.own.get(prop::GEO_RIGHT).is_none() && s.shape_type == 1 {
        String::new()
    } else {
        geometry_xml(s)
    };
    let fill = if wordart || connector {
        "<a:noFill/>".to_string()
    } else if placeholder && s.own.flag(prop::FILL_BOOLEANS, 4).is_none() {
        String::new()
    } else {
        fill_xml(&s.props, cx, rels, s.shape_type != 202)
    };
    let line = if wordart {
        "<a:ln><a:noFill/></a:ln>".to_string()
    } else if placeholder && s.own.flag(prop::LINE_BOOLEANS, 3).is_none() {
        String::new()
    } else {
        line_xml(&s.props, cx, !(s.shape_type == 202 || placeholder), "a:ln")
    };
    if connector && s.text.is_none() {
        let _ = write!(
            out,
            "<p:cxnSp><p:nvCxnSpPr>{c_nv_pr}<p:cNvCxnSpPr/><p:nvPr>{ph}</p:nvPr></p:nvCxnSpPr><p:spPr>{}{geometry}{fill}{line}</p:spPr></p:cxnSp>",
            xfrm(s)
        );
        return;
    }
    let tx_box = if s.shape_type == 202 && s.placeholder.is_none() {
        " txBox=\"1\""
    } else {
        ""
    };
    let body = if wordart {
        wordart_body(s, cx)
    } else {
        s.text
            .as_ref()
            .map(|t| text_body(s, t, cx, rels, false))
            .unwrap_or_default()
    };
    let _ = write!(
        out,
        "<p:sp><p:nvSpPr>{c_nv_pr}<p:cNvSpPr{tx_box}/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{}{geometry}{fill}{line}</p:spPr>{body}</p:sp>",
        if at_master_rect(s, cx) {
            String::new()
        } else {
            xfrm(s)
        }
    );
}

/// The placeholder type a rectangle is matched by: a content placeholder is a body.
pub(crate) fn rect_type(ty: &str) -> &'static str {
    match ty {
        "title" => "title",
        "ctrTitle" => "ctrTitle",
        "subTitle" => "subTitle",
        "dt" => "dt",
        "ftr" => "ftr",
        "sldNum" => "sldNum",
        "hdr" => "hdr",
        "sldImg" => "sldImg",
        "pic" => "pic",
        _ => "body",
    }
}

/// Whether a slide's placeholder sits at the rectangle of its master's placeholder of the same
/// type, unturned.
fn at_master_rect(s: &Shape, cx: &Context<'_>) -> bool {
    let Some(ty) = s.placeholder.and_then(|p| placeholder_type(p.kind)) else {
        return false;
    };
    let ty = rect_type(ty);
    s.rotation == 0.0
        && !s.flip_h
        && !s.flip_v
        && cx
            .master_rects
            .iter()
            .any(|(t, r)| *t == ty && r.iter().zip(&s.rect).all(|(a, b)| (a - b).abs() <= 1))
}

/// The name PowerPoint 16.114 gives a converted shape that states none: its shape type's name
/// and its number in the drawing (measured on its conversions of Apache POI's binary decks,
/// placeholders included, which are rectangles in the binary format).
fn default_name(s: &Shape, id: u32) -> String {
    let base = match s.shape_type {
        1 => "Rectangle",
        3 => "Oval",
        75 => "Picture",
        202 => "Text Box",
        _ => "AutoShape",
    };
    let number = if s.spid > 1 { s.spid % 1024 } else { id - 1 };
    format!("{base} {number}")
}

/// A part name relative to `ppt/slides/` and its siblings.
fn relative(part: &str) -> String {
    format!("../{}", part.trim_start_matches("ppt/"))
}

fn placeholder_xml(s: &Shape) -> String {
    let Some(p) = s.placeholder else {
        return String::new();
    };
    let Some(ty) = placeholder_type(p.kind) else {
        return String::new();
    };
    let ty_attr = if ty == "body" && !matches!(p.kind, 6 | 12) && p.position > 0 {
        String::new()
    } else {
        format!(" type=\"{ty}\"")
    };
    let idx = if p.position > 0 && !matches!(ty, "title" | "ctrTitle") {
        format!(" idx=\"{}\"", p.position)
    } else {
        String::new()
    };
    let size = if matches!(p.kind, 7..=10) {
        " sz=\"quarter\""
    } else {
        ""
    };
    format!("<p:ph{ty_attr}{size}{idx}/>")
}

fn xfrm_attributes(s: &Shape) -> String {
    let mut a = String::new();
    let rot = (s.rotation.rem_euclid(360.0) * 60000.0).round() as i64;
    if rot != 0 {
        let _ = write!(a, " rot=\"{rot}\"");
    }
    if s.flip_h {
        a.push_str(" flipH=\"1\"");
    }
    if s.flip_v {
        a.push_str(" flipV=\"1\"");
    }
    a
}

fn xfrm(s: &Shape) -> String {
    let [x, y, w, h] = s.rect;
    format!(
        "<a:xfrm{}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>",
        xfrm_attributes(s),
        w.max(0),
        h.max(0)
    )
}

fn geometry_xml(s: &Shape) -> String {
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

/// The elements of an `IMsoArray` ([MS-ODRAW] 2.2.?): count, allocated count, element size,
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
    let back_opacity = props.get(prop::FILL_BACK_OPACITY);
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
                    let blip = if recolor.is_empty() {
                        format!("<a:blip r:embed=\"{rid}\"/>")
                    } else {
                        format!("<a:blip r:embed=\"{rid}\">{recolor}</a:blip>")
                    };
                    format!(
                        "<a:blipFill dpi=\"0\" rotWithShape=\"0\">{blip}<a:srcRect/>{mode}</a:blipFill>"
                    )
                }
                None => format!(
                    "<a:solidFill>{}</a:solidFill>",
                    cx.colors.color(color, opacity, None)
                ),
            }
        }
        ty @ (5 | 6) => {
            // A shade from the focus out: the back colour at the focus rectangle (`fillToLeft`
            // to `fillToBottom`, fractions of the shape), the fill colour at the rectangle's
            // edges (5) or along the shape's outline (6), as PowerPoint 16.114 converts it
            // (POI's backgrounds.ppt).
            let fraction = |id: u16| {
                let v = props.get(id).map(|v| v as i32).unwrap_or(0);
                (f64::from(v) / 65536.0 * 100_000.0).round() as i64
            };
            let (l, t) = (fraction(prop::FILL_TO_LEFT), fraction(prop::FILL_TO_TOP));
            let (r, b) = (
                100_000 - fraction(prop::FILL_TO_RIGHT),
                100_000 - fraction(prop::FILL_TO_BOTTOM),
            );
            let inset = |name: &str, v: i64| {
                if v == 0 {
                    String::new()
                } else {
                    format!(" {name}=\"{v}\"")
                }
            };
            let path = if ty == 5 { "rect" } else { "shape" };
            format!(
                "<a:gradFill rotWithShape=\"0\"><a:gsLst><a:gs pos=\"0\">{}</a:gs><a:gs pos=\"100000\">{}</a:gs></a:gsLst><a:path path=\"{path}\"><a:fillToRect{}{}{}{}/></a:path></a:gradFill>",
                cx.colors.color(back, back_opacity, Some(color)),
                cx.colors.color(color, opacity, None),
                inset("l", l),
                inset("t", t),
                inset("r", r),
                inset("b", b)
            )
        }
        4..=8 => {
            // A shade from the fill colour to the back colour; the angle turns it.
            let angle = props
                .get(prop::FILL_ANGLE)
                .map(|v| f64::from(v as i32) / 65536.0)
                .unwrap_or(0.0);
            let focus = props.get(prop::FILL_FOCUS).map(|v| v as i32).unwrap_or(0);
            let ang = ((90.0 - angle).rem_euclid(360.0) * 60000.0).round() as i64;
            let (a, b) = (
                cx.colors.color(color, opacity, None),
                cx.colors.color(back, back_opacity, Some(color)),
            );
            // The back colour starts a shade of focus 0 and the fill colour ends it, as PowerPoint
            // 16.114 converts one (POI's backgrounds.ppt, slide 4); focus 100 runs the other way
            // and focus 50 puts the fill colour in the middle.
            let stops = match focus {
                100 => format!("<a:gs pos=\"0\">{a}</a:gs><a:gs pos=\"100000\">{b}</a:gs>"),
                50 | -50 => format!(
                    "<a:gs pos=\"0\">{b}</a:gs><a:gs pos=\"50000\">{a}</a:gs><a:gs pos=\"100000\">{b}</a:gs>"
                ),
                _ => format!("<a:gs pos=\"0\">{b}</a:gs><a:gs pos=\"100000\">{a}</a:gs>"),
            };
            format!(
                "<a:gradFill rotWithShape=\"0\"><a:gsLst>{stops}</a:gsLst><a:lin ang=\"{ang}\" scaled=\"0\"/></a:gradFill>"
            )
        }
        9 => "<a:noFill/>".into(),
        _ => format!(
            "<a:solidFill>{}</a:solidFill>",
            cx.colors.color(color, opacity, None)
        ),
    }
}

/// The line of `s` as the element `tag`; `default_line` says whether a shape that states nothing
/// has one.
pub(crate) fn line_xml(props: &Props, cx: &Context<'_>, default_line: bool, tag: &str) -> String {
    if !props.flag(prop::LINE_BOOLEANS, 3).unwrap_or(default_line) {
        return format!("<{tag}><a:noFill/></{tag}>");
    }
    let width = props.get(prop::LINE_WIDTH).unwrap_or(9525);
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
    let join = match props.get(prop::LINE_JOIN).unwrap_or(2) {
        0 => "<a:bevel/>",
        1 => "<a:miter lim=\"800000\"/>",
        _ => "<a:round/>",
    };
    format!(
        "<{tag} w=\"{width}\"{compound}><a:solidFill>{}</a:solidFill><a:prstDash val=\"{dash}\"/>{join}{}{}</{tag}>",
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

/// The body properties of a shape's text; `inherited_anchor` is the anchoring
/// (`ANCHOR_TEXT`) written when the shape states none.
fn body_properties(s: &Shape, extra: &str, inherited_anchor: Option<u32>) -> String {
    let p = &s.props;
    let inset = |id: u16, default: u32, name: &str| match p.get(id) {
        Some(v) if v != default => format!(" {name}=\"{}\"", v as i32),
        _ => String::new(),
    };
    let wrap = if p.get(prop::WRAP_TEXT) == Some(2) {
        " wrap=\"none\""
    } else {
        ""
    };
    let fit = if p.flag(prop::TEXT_BOOLEANS, 1) == Some(true) {
        "<a:spAutoFit/>"
    } else {
        ""
    };
    format!(
        "<a:bodyPr{}{}{}{}{wrap}{}{} rtlCol=\"0\">{extra}{fit}</a:bodyPr>",
        inset(prop::TEXT_LEFT, 91_440, "lIns"),
        inset(prop::TEXT_TOP, 45_720, "tIns"),
        inset(prop::TEXT_RIGHT, 91_440, "rIns"),
        inset(prop::TEXT_BOTTOM, 45_720, "bIns"),
        text_flow(p),
        anchoring(p.get(prop::ANCHOR_TEXT).or(inherited_anchor)),
    )
}

/// The attributes that place a text in its box for the anchoring `stated` (`ANCHOR_TEXT`).
pub(crate) fn anchoring(stated: Option<u32>) -> String {
    let anchor = match stated {
        Some(1 | 4 | 7) => " anchor=\"ctr\"",
        Some(2 | 5 | 8) => " anchor=\"b\"",
        Some(0 | 3 | 6 | 9) => " anchor=\"t\"",
        _ => "",
    };
    let centred = match stated {
        Some(3..=5) => " anchorCtr=\"1\"",
        _ => "",
    };
    format!("{anchor}{centred}")
}

/// The attribute for the direction of a text.
pub(crate) fn text_flow(props: &Props) -> &'static str {
    match props.get(prop::TEXT_FLOW) {
        Some(1 | 3) => " vert=\"vert\"",
        Some(2) => " vert=\"vert270\"",
        Some(5) => " vert=\"wordArtVert\"",
        _ => "",
    }
}

/// A WordArt shape's text: its string, in the shape's font and fill, under its warp.
fn wordart_body(s: &Shape, cx: &Context<'_>) -> String {
    let text = s.props.string(prop::GTEXT_UNICODE).unwrap_or_default();
    let warp = text_warp(s.shape_type).unwrap_or("textPlain");
    let font = s.props.string(prop::GTEXT_FONT);
    let size = s
        .props
        .get(prop::GTEXT_SIZE)
        .map(|v| (f64::from(v) / 65536.0 * 100.0).round() as i64)
        .unwrap_or(3600);
    let mut fill_rels = Rels::default();
    let fill = fill_xml(&s.props, cx, &mut fill_rels, true);
    let latin = font
        .map(|f| format!("<a:latin typeface=\"{}\"/>", esc(&f)))
        .unwrap_or_default();
    let mut paras = String::new();
    for line in text.split(['\r', '\n']) {
        let _ = write!(
            paras,
            "<a:p><a:pPr algn=\"ctr\"/><a:r><a:rPr lang=\"en-US\" sz=\"{size}\">{fill}{latin}</a:rPr><a:t>{}</a:t></a:r></a:p>",
            esc(line)
        );
    }
    format!(
        "<p:txBody>{}<a:lstStyle/>{paras}</p:txBody>",
        body_properties(
            s,
            &format!("<a:prstTxWarp prst=\"{warp}\"><a:avLst/></a:prstTxWarp>"),
            None
        )
    )
}

/// The DrawingML numbering scheme of a binary `TextAutoNumberSchemeEnum` value, in that
/// enumeration's order ([MS-PPT] 2.13.28).
fn auto_number_type(scheme: u16) -> Option<&'static str> {
    const TYPES: [&str; 41] = [
        "alphaLcPeriod",
        "alphaUcPeriod",
        "arabicParenR",
        "arabicPeriod",
        "romanLcParenBoth",
        "romanLcParenR",
        "romanLcPeriod",
        "romanUcPeriod",
        "alphaLcParenBoth",
        "alphaLcParenR",
        "alphaUcParenBoth",
        "alphaUcParenR",
        "arabicParenBoth",
        "arabicPlain",
        "romanUcParenBoth",
        "romanUcParenR",
        "ea1ChsPlain",
        "ea1ChsPeriod",
        "circleNumDbPlain",
        "circleNumWdWhitePlain",
        "circleNumWdBlackPlain",
        "ea1ChtPlain",
        "ea1ChtPeriod",
        "arabic1Minus",
        "arabic2Minus",
        "hebrew2Minus",
        "ea1JpnKorPlain",
        "ea1JpnKorPeriod",
        "arabicDbPlain",
        "arabicDbPeriod",
        "thaiAlphaPeriod",
        "thaiAlphaParenR",
        "thaiAlphaParenBoth",
        "thaiNumPeriod",
        "thaiNumParenR",
        "thaiNumParenBoth",
        "hindiAlphaPeriod",
        "hindiNumPeriod",
        "ea1JpnChsDbPeriod",
        "hindiNumParenR",
        "hindiAlpha1Period",
    ];
    TYPES.get(usize::from(scheme)).copied()
}

/// The paragraph properties of `p` at outline level `level`.
pub(crate) fn para_props(p: &Para, level: u16, cx: &Context<'_>, tag: &str, chars: &str) -> String {
    let mut a = String::new();
    if level > 0 {
        let _ = write!(a, " lvl=\"{}\"", level.min(8));
    }
    if let Some(m) = p.left_margin {
        let _ = write!(a, " marL=\"{}\"", emu(f64::from(m)));
    }
    if let (Some(i), Some(m)) = (p.indent, p.left_margin) {
        let _ = write!(a, " indent=\"{}\"", emu(f64::from(i)) - emu(f64::from(m)));
    } else if let Some(i) = p.indent {
        let _ = write!(a, " indent=\"{}\"", emu(f64::from(i)));
    }
    if let Some(al) = p.align {
        let v = match al {
            1 => "ctr",
            2 => "r",
            3 => "just",
            4 | 5 => "dist",
            6 => "justLow",
            _ => "l",
        };
        let _ = write!(a, " algn=\"{v}\"");
    }
    let mut inner = String::new();
    let spacing = |v: i16, tag: &str| {
        if v >= 0 {
            format!(
                "<a:{tag}><a:spcPct val=\"{}\"/></a:{tag}>",
                i64::from(v) * 1000
            )
        } else {
            format!(
                "<a:{tag}><a:spcPts val=\"{}\"/></a:{tag}>",
                -i64::from(v) * 100 / 8
            )
        }
    };
    if let Some(v) = p.line_spacing {
        inner.push_str(&spacing(v, "lnSpc"));
    }
    if let Some(v) = p.space_before {
        inner.push_str(&spacing(v, "spcBef"));
    }
    if let Some(v) = p.space_after {
        inner.push_str(&spacing(v, "spcAft"));
    }
    let number = p
        .auto_number
        .and_then(|(scheme, start)| Some((auto_number_type(scheme)?, start)));
    let number_xml = |(ty, start): (&str, i16)| {
        let start = if start > 1 {
            format!(" startAt=\"{start}\"")
        } else {
            String::new()
        };
        format!("<a:buAutoNum type=\"{ty}\"{start}/>")
    };
    // The bullet's colour, size and font, its own or the text's, stand wherever the bullet is
    // not turned off.
    if p.bullet != Some(false) {
        match (p.bullet_has_color, p.bullet_color) {
            (Some(false), _) => inner.push_str("<a:buClrTx/>"),
            (_, Some(c)) => {
                let _ = write!(inner, "<a:buClr>{}</a:buClr>", cx.colors.text_color(c));
            }
            _ => {}
        }
        match (p.bullet_has_size, p.bullet_size) {
            (Some(false), _) => inner.push_str("<a:buSzTx/>"),
            (_, Some(v)) if v > 0 => {
                let _ = write!(inner, "<a:buSzPct val=\"{}\"/>", i64::from(v) * 1000);
            }
            (_, Some(v)) if v < 0 => {
                let _ = write!(inner, "<a:buSzPts val=\"{}\"/>", -i64::from(v) * 100);
            }
            _ => {}
        }
        // A number is in the text's font whatever font the bullet takes, as PowerPoint 16.114
        // converts a numbered paragraph whose bullet has its own (POI's numbers.ppt).
        match (
            number,
            p.bullet_has_font,
            p.bullet_font.and_then(|f| cx.fonts.get(f as usize)),
        ) {
            (Some(_), _, _) | (None, Some(false), _) => inner.push_str("<a:buFontTx/>"),
            (None, _, Some(f)) => {
                let _ = write!(inner, "<a:buFont typeface=\"{}\"/>", esc(f));
            }
            _ => {}
        }
    }
    match p.bullet {
        Some(true) => match number {
            Some(n) => inner.push_str(&number_xml(n)),
            None => {
                let c = p.bullet_char.unwrap_or('\u{2022}');
                let _ = write!(inner, "<a:buChar char=\"{}\"/>", esc(&c.to_string()));
            }
        },
        Some(false) => inner.push_str("<a:buNone/>"),
        // A numbered paragraph whose bullet the style turns on numbers in the style's place.
        None => {
            if let Some(n) = number {
                inner.push_str(&number_xml(n));
            }
        }
    }
    inner.push_str(chars);
    if a.is_empty() && inner.is_empty() {
        return String::new();
    }
    if inner.is_empty() {
        format!("<a:{tag}{a}/>")
    } else {
        format!("<a:{tag}{a}>{inner}</a:{tag}>")
    }
}

/// The character properties of `c` as the content of an `a:rPr` (or `a:defRPr`) element:
/// its attributes and its children.
pub(crate) fn char_props(c: &Chars, cx: &Context<'_>) -> (String, String) {
    let mut a = String::new();
    if let Some(sz) = c.size {
        let _ = write!(a, " sz=\"{}\"", u32::from(sz) * 100);
    }
    if let Some(b) = c.bold {
        let _ = write!(a, " b=\"{}\"", u8::from(b));
    }
    if let Some(i) = c.italic {
        let _ = write!(a, " i=\"{}\"", u8::from(i));
    }
    if let Some(u) = c.underline {
        a.push_str(if u { " u=\"sng\"" } else { " u=\"none\"" });
    }
    if let Some(p) = c.position.filter(|p| *p != 0) {
        let _ = write!(a, " baseline=\"{}\"", i64::from(p) * 1000);
    }
    let mut inner = String::new();
    if let Some(col) = c.color {
        let _ = write!(
            inner,
            "<a:solidFill>{}</a:solidFill>",
            cx.colors.text_color(col)
        );
    }
    if c.shadow == Some(true) {
        inner.push_str("<a:effectLst><a:outerShdw blurRad=\"38100\" dist=\"38100\" dir=\"2700000\" algn=\"tl\"><a:srgbClr val=\"000000\"><a:alpha val=\"43137\"/></a:srgbClr></a:outerShdw></a:effectLst>");
    }
    let face = |i: Option<u16>| i.and_then(|i| cx.fonts.get(i as usize));
    if let Some(f) = face(c.font) {
        let _ = write!(inner, "<a:latin typeface=\"{}\"/>", esc(f));
    }
    if let Some(f) = face(c.east_asian_font) {
        let _ = write!(inner, "<a:ea typeface=\"{}\"/>", esc(f));
    }
    if let Some(f) = face(c.symbol_font) {
        let _ = write!(inner, "<a:sym typeface=\"{}\"/>", esc(f));
    }
    (a, inner)
}

/// The text body of a shape.
/// The master style of text type `ty`.
fn master_style<'a>(cx: &Context<'a>, ty: u32) -> Option<&'a MasterStyle> {
    cx.styles
        .iter()
        .find(|(t, _)| u32::from(*t) == ty)
        .map(|(_, st)| st)
}

/// Level `i` of the master style text type `ty` takes: a centre or partial type ([MS-PPT]
/// `TextTypeEnum` 5 to 8) states what it changes over the title or body type.
fn whole_level(cx: &Context<'_>, ty: u32, i: usize) -> (Para, Chars) {
    let level = |ty: u32| {
        master_style(cx, ty)
            .and_then(|st| st.levels.get(i).cloned())
            .unwrap_or_default()
    };
    match ty {
        5..=8 => {
            let (base_para, base_chars) = level(if ty == 6 { 0 } else { 1 });
            let (para, chars) = level(ty);
            (base_para.over(&para), base_chars.over(&chars))
        }
        _ => level(ty),
    }
}

/// The text style of the slide's layout placeholder a slide's placeholder takes: the one of its
/// index, or of its type when it has none.
fn layout_text(s: &Shape, cx: &Context<'_>) -> LayoutText {
    let Some(p) = s.placeholder else {
        return LayoutText::Inherited;
    };
    let Some(ty) = placeholder_type(p.kind) else {
        return LayoutText::Inherited;
    };
    let found = if p.position > 0 && !matches!(ty, "title" | "ctrTitle") {
        cx.layout
            .iter()
            .find(|l| l.idx().and_then(|i| i32::try_from(i).ok()) == Some(p.position))
    } else {
        cx.layout.iter().find(|l| l.rect_type() == rect_type(ty))
    };
    found.map_or(LayoutText::Inherited, |l| l.text)
}

/// What a placeholder's text states over the slide master's style of its kind, which the
/// converted master's title or body style carries, and its layout's: the properties its centre
/// or partial text type ([MS-PPT] `TextTypeEnum` 5 to 8) states over the title or body type,
/// and the ones the layout's style states, at the values the binary styles give them.
fn placeholder_style(s: &Shape, t: &Text, cx: &Context<'_>) -> Option<MasterStyle> {
    let layout = layout_text(s, cx);
    let own = (5..=8)
        .contains(&t.text_type)
        .then(|| master_style(cx, t.text_type))
        .flatten();
    if own.is_none() && matches!(layout, LayoutText::Inherited | LayoutText::Vertical) {
        return None;
    }
    let levels = (0..5)
        .map(|i| {
            let (mut para, mut chars) = own
                .and_then(|o| o.levels.get(i).cloned())
                .unwrap_or_default();
            let (whole_para, whole_chars) = whole_level(cx, t.text_type, i);
            match layout {
                LayoutText::Title { centred, .. } if i == 0 => {
                    chars.size = whole_chars.size;
                    if centred {
                        para.align = whole_para.align;
                    }
                }
                LayoutText::Levels {
                    unbulleted,
                    centred,
                    bold,
                    ..
                } => {
                    chars.size = whole_chars.size;
                    if bold {
                        chars.bold = whole_chars.bold;
                    }
                    if centred {
                        para.align = whole_para.align;
                    }
                    if unbulleted {
                        para.left_margin = whole_para.left_margin;
                        para.indent = whole_para.indent;
                        para.bullet = whole_para.bullet;
                        para.bullet_has_font = whole_para.bullet_has_font;
                        para.bullet_has_color = whole_para.bullet_has_color;
                        para.bullet_has_size = whole_para.bullet_has_size;
                        para.bullet_char = whole_para.bullet_char;
                        para.bullet_font = whole_para.bullet_font;
                        para.bullet_size = whole_para.bullet_size;
                        para.bullet_color = whole_para.bullet_color;
                    }
                }
                _ => {}
            }
            (para, chars)
        })
        .collect();
    Some(MasterStyle { levels })
}

/// The text `t` of the shape `s`, or of the table cell `s`, whose place and margins the cell's own
/// properties state.
pub(crate) fn text_body(
    s: &Shape,
    t: &Text,
    cx: &Context<'_>,
    rels: &mut Rels,
    cell: bool,
) -> String {
    // Text outside a placeholder takes the master style of its text type; a placeholder's
    // states what its kind and its layout change.
    let base = if s.placeholder.is_none() {
        master_style(cx, t.text_type).cloned()
    } else {
        placeholder_style(s, t, cx)
    };
    // A layout that anchors its placeholder at the bottom leaves the slide's placeholder at
    // its master's anchoring, the top where the master states none.
    let inherited_anchor = match layout_text(s, cx) {
        LayoutText::Title { .. } | LayoutText::Levels { bottom: true, .. } => Some(
            s.placeholder
                .and_then(|p| placeholder_type(p.kind))
                .and_then(|ty| {
                    // A centred title or a subtitle takes the master's title or body.
                    let ty = match rect_type(ty) {
                        "ctrTitle" => "title",
                        "subTitle" => "body",
                        t => t,
                    };
                    cx.master_anchors.iter().find(|(t, _)| *t == ty)
                })
                .map_or(0, |(_, a)| *a),
        ),
        _ => None,
    };
    let mut out = if cell {
        String::from("<a:txBody><a:bodyPr/><a:lstStyle/>")
    } else {
        let body = body_properties(s, "", inherited_anchor);
        format!("<p:txBody>{body}<a:lstStyle/>")
    };
    let mut text: Vec<u16> = t.chars.clone();
    if text.last() == Some(&0x0D) {
        text.pop();
    }
    let paragraphs: Vec<&[u16]> = text.split(|c| *c == 0x0D).collect();
    // Where each character run ends, so finding a character's run is a search, not a walk.
    let run_ends = ends_of(&t.runs);
    let run_of = |at: usize| run_ends.partition_point(|end| *end <= at);
    // Where each paragraph run ends (counts include each paragraph's mark), so finding a
    // paragraph's run is a search too.
    let para_ends = ends_of(&t.paras);
    // The first field placed on each character, sorted by character.
    let mut fields: Vec<(usize, Field)> = t.fields.clone();
    fields.sort_by_key(|(k, _)| *k);
    fields.dedup_by_key(|(k, _)| *k);
    let field_at = |at: usize| {
        fields
            .binary_search_by_key(&at, |(k, _)| *k)
            .ok()
            .map(|n| fields[n].1)
            .filter(|_| text.get(at) == Some(&u16::from(b'*')))
    };
    let link_of = link_index(&s.text_links, text.len());
    let mut start = 0usize;
    for chars in paragraphs {
        if cx.over(out.len()) {
            return out;
        }
        let end = start + chars.len();
        let run = para_run(t, &para_ends, start);
        let level = run.map(|r| r.level).unwrap_or(0);
        let own = run.map(|r| r.props.clone()).unwrap_or_default();
        let style = base.as_ref().and_then(|b| b.levels.get(level as usize));
        // The text's ruler sets a level's margin and indent between the style and the
        // paragraph's own properties.
        let own = match t.ruler.get(usize::from(level)) {
            Some(&(left_margin, indent)) if left_margin.is_some() || indent.is_some() => Para {
                left_margin,
                indent,
                ..Para::default()
            }
            .over(&own),
            _ => own,
        };
        let mut para = match style {
            Some((p, _)) => p.over(&own),
            None => own,
        };
        // A paragraph's indent is written from its left margin, so a paragraph that states one
        // of the two states the other at its master's value; a bullet font, colour or size
        // applies only where the bullet takes its own, which the master may decide.
        if para.left_margin.is_some() != para.indent.is_some()
            || (para.bullet_font.is_some() && para.bullet_has_font.is_none())
            || (para.bullet_color.is_some() && para.bullet_has_color.is_none())
            || (para.bullet_size.is_some() && para.bullet_has_size.is_none())
        {
            let (whole, _) = whole_level(cx, t.text_type, usize::from(level));
            if para.left_margin.is_some() != para.indent.is_some() {
                para.left_margin = para.left_margin.or(whole.left_margin);
                para.indent = para.indent.or(whole.indent);
            }
            if para.bullet_font.is_some() {
                para.bullet_has_font = para.bullet_has_font.or(whole.bullet_has_font);
            }
            if para.bullet_color.is_some() {
                para.bullet_has_color = para.bullet_has_color.or(whole.bullet_has_color);
            }
            if para.bullet_size.is_some() {
                para.bullet_has_size = para.bullet_has_size.or(whole.bullet_has_size);
            }
        }
        let style_chars = style.map(|(_, c)| c.clone());
        out.push_str("<a:p>");
        out.push_str(&para_props(&para, level, cx, "pPr", ""));
        let mut i = start;
        while i < end {
            if cx.over(out.len()) {
                return out;
            }
            let props = char_run_at(t, &run_ends, i);
            let props = match &style_chars {
                Some(sc) => sc.over(&props),
                None => props,
            };
            let link_at = |k: usize| link_of.get(k).copied().flatten();
            let link =
                link_at(i).and_then(|n| link_xml("a:hlinkClick", s.text_links[n].2, cx, rels));
            let (attrs, inner) = char_props(&props, cx);
            // A field stands on its own character, which the field's text replaces.
            if let Some(field) = field_at(i) {
                if let Some((ty, shown)) = field_text(field, cx) {
                    let _ = write!(
                        out,
                        "<a:fld id=\"{}\" type=\"{ty}\"><a:rPr lang=\"en-US\"{attrs} dirty=\"0\">{inner}{}</a:rPr><a:t>{}</a:t></a:fld>",
                        field_id(cx.part, s.spid, i),
                        link.clone().unwrap_or_default(),
                        esc(&shown)
                    );
                }
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < end
                && run_of(j) == run_of(i)
                && link_at(j) == link_at(i)
                && field_at(j).is_none()
            {
                j += 1;
            }
            let segment = &text[i..j];
            for (k, piece) in segment.split(|c| *c == 0x0B).enumerate() {
                if k > 0 {
                    let _ = write!(
                        out,
                        "<a:br><a:rPr lang=\"en-US\"{attrs}>{inner}</a:rPr></a:br>"
                    );
                }
                if piece.is_empty() {
                    continue;
                }
                let _ = write!(
                    out,
                    "<a:r><a:rPr lang=\"en-US\"{attrs} dirty=\"0\">{inner}{}</a:rPr><a:t>{}</a:t></a:r>",
                    link.clone().unwrap_or_default(),
                    esc(&String::from_utf16_lossy(piece))
                );
            }
            i = j;
        }
        let end_props = char_run_at(t, &run_ends, end);
        let end_props = match &style_chars {
            Some(sc) => sc.over(&end_props),
            None => end_props,
        };
        let (attrs, inner) = char_props(&end_props, cx);
        let _ = write!(
            out,
            "<a:endParaRPr lang=\"en-US\"{attrs} dirty=\"0\">{inner}</a:endParaRPr></a:p>"
        );
        start = end + 1;
    }
    out.push_str(if cell { "</a:txBody>" } else { "</p:txBody>" });
    out
}

/// For each of `len` characters, the index of the first of `links` (a start, an end and an
/// action) whose range covers it. Ranges may overlap and run past the text: a character takes
/// the first link that reaches it, and each character is visited once, through a pointer to the
/// next character no link has taken yet.
pub(super) fn link_index(links: &[(usize, usize, Interactive)], len: usize) -> Vec<Option<usize>> {
    let mut taken: Vec<Option<usize>> = vec![None; len];
    let mut next: Vec<usize> = (0..=len).collect();
    let root = |next: &mut Vec<usize>, mut at: usize| {
        let mut top = at;
        while next[top] != top {
            top = next[top];
        }
        while next[at] != top {
            let after = next[at];
            next[at] = top;
            at = after;
        }
        top
    };
    for (n, (start, end, _)) in links.iter().enumerate() {
        let end = (*end).min(len);
        let mut at = root(&mut next, (*start).min(len));
        while at < end {
            taken[at] = Some(n);
            next[at] = at + 1;
            at = root(&mut next, at + 1);
        }
    }
    taken
}

/// Where each of `runs` ends in the text, counting each run's characters from the start.
pub(super) fn ends_of<T>(runs: &[super::text::Run<T>]) -> Vec<usize> {
    runs.iter()
        .scan(0usize, |end, r| {
            *end = end.saturating_add(r.count);
            Some(*end)
        })
        .collect()
}

/// The paragraph run that covers character `at`, the last run past them all; `para_ends` is
/// where each run ends.
pub(super) fn para_run<'a>(
    t: &'a Text,
    para_ends: &[usize],
    at: usize,
) -> Option<&'a super::text::Run<Para>> {
    t.paras
        .get(para_ends.partition_point(|end| *end <= at))
        .or(t.paras.last())
}

/// The properties of the character run that covers `at`, the last run past them all;
/// `run_ends` is where each run ends.
fn char_run_at(t: &Text, run_ends: &[usize], at: usize) -> Chars {
    t.runs
        .get(run_ends.partition_point(|end| *end <= at))
        .or(t.runs.last())
        .map(|r| r.props.clone())
        .unwrap_or_default()
}

/// A field's type and the text it shows: a slide number field shows the slide's number, or the
/// number placeholder on a master; a date field shows no stored date, since the binary file
/// stores none and the renderer prints the date of the day it draws; a header or footer field
/// has no field type and shows nothing.
fn field_text(field: Field, cx: &Context<'_>) -> Option<(String, String)> {
    match field {
        Field::SlideNumber => Some((
            "slidenum".into(),
            cx.slide_number
                .map_or_else(|| "\u{2039}#\u{203A}".to_string(), |n| n.to_string()),
        )),
        Field::DateTime(index) => {
            Some((format!("datetime{}", u32::from(index) + 1), String::new()))
        }
        Field::GenericDate => Some(("datetime".into(), String::new())),
        Field::HeaderFooter => None,
    }
}

/// A hyperlink element for an interactive action: an address, a slide, or a show jump.
pub(crate) fn link_xml(
    tag: &str,
    l: Interactive,
    cx: &Context<'_>,
    rels: &mut Rels,
) -> Option<String> {
    match l.action {
        3 => {
            let jump = match l.jump {
                1 => "nextslide",
                2 => "previousslide",
                3 => "firstslide",
                4 => "lastslide",
                5 => "lastslideviewed",
                6 => "endshow",
                _ => return None,
            };
            Some(format!(
                "<{tag} r:id=\"\" action=\"ppaction://hlinkshowjump?jump={jump}\"/>"
            ))
        }
        4 => {
            let (_, address, location) = cx
                .hyperlinks
                .binary_search_by_key(&l.hyperlink, |(id, ..)| *id)
                .ok()
                .map(|n| &cx.hyperlinks[n])?;
            if address.is_empty() {
                // A link to a slide in this presentation: the location is
                // "slide identifier,slide number,title".
                let id: u32 = location.split(',').next()?.trim().parse().ok()?;
                let (_, part) = cx
                    .slide_parts
                    .binary_search_by_key(&id, |(sid, _)| *sid)
                    .ok()
                    .map(|n| &cx.slide_parts[n])?;
                let rid = rels.add(
                    REL_SLIDE,
                    &format!("../slides/{}", part.rsplit('/').next()?),
                    false,
                );
                return Some(format!(
                    "<{tag} r:id=\"{rid}\" action=\"ppaction://hlinksldjump\"/>"
                ));
            }
            let target = if location.is_empty() {
                address.clone()
            } else {
                format!("{address}#{location}")
            };
            let rid = rels.add(REL_HYPERLINK, &target, true);
            Some(format!("<{tag} r:id=\"{rid}\"/>"))
        }
        _ => None,
    }
}

/// The text style levels of a master text style as `a:lvlNpPr` elements.
pub(crate) fn style_levels(style: &MasterStyle, cx: &Context<'_>) -> String {
    let mut out = String::new();
    for (i, (para, chars)) in style.levels.iter().enumerate() {
        let (attrs, inner) = char_props(chars, cx);
        let def = format!("<a:defRPr{attrs}>{inner}</a:defRPr>");
        let tag = format!("lvl{}pPr", i + 1);
        let mut p = para_props(para, 0, cx, &tag, &def);
        if p.is_empty() {
            p = format!("<a:{tag}>{def}</a:{tag}>");
        }
        out.push_str(&p);
    }
    out
}
