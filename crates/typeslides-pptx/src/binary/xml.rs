//! The DrawingML and PresentationML a binary shape is written as.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::Arc;

use super::Placeholder;
use super::body::{shown_number, stands_on_altered, text_body, wordart_body};
use super::bullets::Bullets;
use super::escher::{Color, prop};
use super::font::Fonts;
use super::language::Language;
use super::links::{Hyperlinks, link_xml};
use super::locks::{FRAME, GROUP, LINE, PICTURE, SHAPE, black_and_white, in_mode, locks_xml};
use super::look::{fill_xml, geometry_xml, line_xml, recolored, shadow_xml};
use super::media::Media;
use super::newer::pages::Place;
use super::newer::{Copies, Copy, Older};
use super::objects::Objects;
use super::preset::{preset, text_warp};
use super::shade::Tone;
use super::sheet::{EMU_PER_MASTER, HeadersFooters, Placeholder as Held, Scheme, Shape};
use super::shows::NamedShows;
use super::sounds::Sounds;
use super::table;
use super::tags::Tags;
use super::text::{MasterStyle, TextColor};
use super::unread::Left;
use crate::ids::ShapeNumbers;

/// The scheme colour names a binary scheme index is written as, under the colour map every
/// converted master states.
pub(crate) const SCHEME_NAMES: [&str; 8] = [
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

    /// The channels of a drawing colour; a system colour, which no scheme holds, is black.
    pub fn channels(&self, c: Color) -> [u8; 3] {
        match c {
            Color::Rgb(r, g, b) => [r, g, b],
            Color::Scheme(index) => {
                (self.scheme().get(usize::from(index)).copied()).unwrap_or([0; 3])
            }
            Color::System(_) => [0; 3],
        }
    }

    /// The channels of a text's colour.
    pub fn letters(&self, c: TextColor) -> [u8; 3] {
        self.channels(match c {
            TextColor::Rgb(r, g, b) => Color::Rgb(r, g, b),
            TextColor::Scheme(index) => Color::Scheme(index),
        })
    }

    fn scheme_color(&self, index: u8, alpha: Option<u32>) -> String {
        match self {
            Colors::Named(_) if (index as usize) < SCHEME_NAMES.len() => {
                color_xml("a:schemeClr", SCHEME_NAMES[index as usize], alpha)
            }
            _ => {
                let [r, g, b] = self.channels(Color::Scheme(index));
                rgb_xml(r, g, b, alpha)
            }
        }
    }

    /// A drawing colour; a system colour (the shape's own fill or line) is `own`.
    pub fn color(&self, c: Color, alpha: Option<u32>, own: Option<Color>) -> String {
        match c {
            Color::Rgb(r, g, b) => rgb_xml(r, g, b, alpha),
            Color::Scheme(i) => self.scheme_color(i, alpha),
            Color::System(_) => match own {
                Some(o) if !matches!(o, Color::System(_)) => self.color(o, alpha, None),
                _ => rgb_xml(0, 0, 0, alpha),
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

fn rgb_xml(r: u8, g: u8, b: u8, alpha: Option<u32>) -> String {
    color_xml("a:srgbClr", &format!("{r:02X}{g:02X}{b:02X}"), alpha)
}

/// The colour element `tag` of the value `value`, with what it lets through.
fn color_xml(tag: &str, value: &str, alpha: Option<u32>) -> String {
    match alpha {
        Some(a) if a < 65536 => format!(
            "<{tag} val=\"{value}\"><a:alpha val=\"{}\"/></{tag}>",
            opacity(a)
        ),
        _ => format!("<{tag} val=\"{value}\"/>"),
    }
}

/// An opacity in parts of 65536 in thousandths of a percent, rounded up as PowerPoint 16.114 does
/// (13107 is 20000, 26214 is 40000 and 52428 is 79999).
pub(crate) fn opacity(parts: u32) -> u64 {
    (u64::from(parts.min(65536)) * 100_000).div_ceil(65536)
}

/// EMU of a length in master units.
pub(crate) fn emu(master: f64) -> i64 {
    (master * EMU_PER_MASTER).round() as i64
}

/// The relationships a sheet's shapes need: pictures and hyperlinks, numbered from `rId2` (the
/// first is the layout or master).
#[derive(Debug, Clone, Default)]
pub(crate) struct Rels {
    pub entries: Vec<(String, String, String, bool)>,
    /// Where an entry of a kind and a target stands in `entries`.
    index: HashMap<(String, String), usize>,
    /// The entry of each target the presentation lists by number.
    numbered: HashMap<Numbered, String>,
}

/// A target the presentation lists by number, which a page may name any number of times.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Numbered {
    /// The hyperlink of the number, and whether its address is that of a file.
    Hyperlink(u32, bool),
    /// The film or the sound of the number.
    Media(u32),
    /// The file the object of the number is linked to.
    Object(u32),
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

    /// The identifier of the relationship of `kind` to the target outside the package that `number`
    /// stands for; `target` makes it the first time alone.
    pub fn numbered(
        &mut self,
        number: Numbered,
        kind: &str,
        target: impl FnOnce() -> String,
    ) -> String {
        if let Some(id) = self.numbered.get(&number) {
            return id.clone();
        }
        let id = self.add(kind, &target(), true);
        self.numbered.insert(number, id.clone());
        id
    }

    pub fn xml(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        );
        for (id, kind, target, external) in &self.entries {
            let _ = write!(
                out,
                "<Relationship Id=\"{id}\" Type=\"{}\" Target=\"{}\"{}/>",
                esc(kind),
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

pub(crate) const REL_HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
pub(crate) const REL_IMAGE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

/// What writing a sheet's shapes needs from the document.
pub(crate) struct Context<'a> {
    pub colors: Colors<'a>,
    /// What stands behind the shapes of the page.
    pub ground: Tone,
    pub fonts: &'a Fonts,
    /// The part name of each picture of the blip store, by one-based index.
    pub pictures: &'a [Option<String>],
    /// The pictures that stand as bullets.
    pub bullets: &'a Bullets,
    /// Hyperlink targets by `ExHyperlink` identifier, sorted by it: the address and the location.
    pub hyperlinks: &'a Hyperlinks,
    /// The part name of each slide by its slide identifier, sorted by it, for jump links.
    pub slide_parts: &'a [(u32, String)],
    /// The text styles of the master, by text type, for text outside placeholders.
    pub styles: &'a [(u16, Arc<MasterStyle>)],
    /// The rectangles of the layout's placeholders by placeholder type ([`rect_type`]): a
    /// slide's placeholder at its layout's rectangle states none of its own.
    pub master_rects: &'a [(&'static str, [i64; 4])],
    /// The placeholders of the slide's standard layout, whose text styles a slide's placeholder
    /// states over.
    pub layout: &'a [Placeholder],
    /// The placeholders of the slide's layout where that is a newer copy.
    pub places: &'a [Place],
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
    /// The steps left to the tables of the presentation (`table::steps`).
    pub table_steps: &'a Cell<usize>,
    /// Whether writing passed `cap` and stopped.
    pub exceeded: Cell<bool>,
    /// How many of each kind the writers found and could not write.
    pub left: RefCell<BTreeMap<Left, usize>>,
    /// The objects of other programs the shapes show.
    pub objects: &'a Objects,
    /// The films and sounds the shapes play.
    pub media: &'a Media,
    /// The newer copies of the shapes.
    pub copies: &'a Copies,
    /// The language of the text that states none of its own.
    pub language: Language,
    /// The sounds and the named shows that actions name.
    pub sounds: &'a Sounds<'a>,
    pub shows: &'a NamedShows,
    /// The settings whose header and footer the placeholders of a master or a layout say; none on a
    /// slide and its notes, which hold the texts of their own.
    pub said: Option<&'a HeadersFooters>,
    /// The tags of the shapes and the pages.
    pub tags: &'a Tags,
}

impl Context<'_> {
    /// Counts one of `left` that could not be written.
    pub fn leave(&self, left: Left) {
        *self.left.borrow_mut().entry(left).or_default() += 1;
    }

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
    let click = s
        .click
        .as_ref()
        .and_then(|c| link_xml("a:hlinkClick", c, cx, rels));
    let pointed = s
        .pointed
        .as_ref()
        .and_then(|c| link_xml("a:hlinkHover", c, cx, rels));
    let c_nv_pr = format!(
        "<p:cNvPr id=\"{id}\" name=\"{}\"{descr}{hidden}>{}{}</p:cNvPr>",
        esc(&name),
        click.unwrap_or_default(),
        pointed.unwrap_or_default()
    );
    let ph = placeholder_xml(s, cx);
    let tags = cx.tags.list(&s.tags, true, rels);
    let mode = black_and_white(&s.props);
    let locks = |kind, element, always: &[&str]| locks_xml(&s.props, kind, element, always);
    let table_locks = || locks(FRAME, "graphicFrameLocks", &["noGrp"]);
    let picture_locks = || locks(PICTURE, "picLocks", &["noChangeAspect"]);
    // PowerPoint 16.114 keeps a placeholder out of groups, but for the picture of the slide on its
    // notes, which has the locks it states.
    let shape_locks = || {
        let always: &[&str] = match s.placeholder.and_then(|p| placeholder_type(p.kind)) {
            None | Some("sldImg") => &[],
            Some(_) => &["noGrp"],
        };
        locks(SHAPE, "spLocks", always)
    };

    if !s.children.is_empty() || s.child_space.is_some() {
        let [x, y, w, h] = s.rect;
        if let Some((graphic, h)) = table::graphic(s, cx, rels) {
            let locks = table_locks();
            let _ = write!(
                out,
                "<p:graphicFrame><p:nvGraphicFramePr>{c_nv_pr}<p:cNvGraphicFramePr>{locks}</p:cNvGraphicFramePr><p:nvPr>{ph}{tags}</p:nvPr></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm>{graphic}</p:graphicFrame>"
            );
            return;
        }
        let [cx0, cy0, cw, ch] = s.child_space.unwrap_or(s.rect);
        let locks = locks(GROUP, "grpSpLocks", &[]);
        let mode = mode
            .map(|mode| format!(" bwMode=\"{mode}\""))
            .unwrap_or_default();
        let _ = write!(
            out,
            "<p:grpSp><p:nvGrpSpPr>{c_nv_pr}<p:cNvGrpSpPr>{locks}</p:cNvGrpSpPr><p:nvPr>{tags}</p:nvPr></p:nvGrpSpPr><p:grpSpPr{mode}><a:xfrm{}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/><a:chOff x=\"{cx0}\" y=\"{cy0}\"/><a:chExt cx=\"{cw}\" cy=\"{ch}\"/></a:xfrm></p:grpSpPr>",
            xfrm_attributes(s)
        );
        write_shapes(out, &s.children, cx, rels, ids);
        out.push_str("</p:grpSp>");
        return;
    }

    let mut played = None;
    if let Some(id) = s.object {
        let picture = blip_fill(s, cx, rels)
            .map(|fill| {
                format!(
                    "<p:pic><p:nvPicPr><p:cNvPr id=\"0\" name=\"\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>{fill}<p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
                    xfrm(s)
                )
            })
            .unwrap_or_default();
        match cx.objects.element(id, &picture, rels) {
            Some(Ok(object)) => {
                let [x, y, w, h] = s.rect;
                let locks = locks(FRAME, "graphicFrameLocks", &["noChangeAspect"]);
                let _ = write!(
                    out,
                    "<p:graphicFrame><p:nvGraphicFramePr>{c_nv_pr}<p:cNvGraphicFramePr>{locks}</p:cNvGraphicFramePr><p:nvPr>{ph}{tags}</p:nvPr></p:nvGraphicFramePr><p:xfrm{}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/presentationml/2006/ole\">{object}</a:graphicData></a:graphic></p:graphicFrame>",
                    xfrm_attributes(s)
                );
                return;
            }
            Some(Err(left)) => cx.leave(left),
            None => match cx.media.element(id, cx.sounds, rels) {
                Some(Ok(element)) => played = Some(element),
                Some(Err(left)) => cx.leave(left),
                None => {}
            },
        }
    }
    let copy = newer_look(s, cx, rels);
    if let Some(Copy::Frame(graphic)) = &copy {
        let [x, y, w, h] = s.rect;
        let locks = table_locks();
        let _ = write!(
            out,
            "<p:graphicFrame><p:nvGraphicFramePr>{c_nv_pr}<p:cNvGraphicFramePr>{locks}</p:cNvGraphicFramePr><p:nvPr>{ph}{tags}</p:nvPr></p:nvGraphicFramePr><p:xfrm{}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm>{graphic}</p:graphicFrame>",
            xfrm_attributes(s)
        );
        return;
    }
    if let Some(Copy::Shape { properties, text }) = &copy {
        let locks = shape_locks();
        let properties = in_mode(properties, mode);
        let _ = write!(
            out,
            "<p:sp><p:nvSpPr>{c_nv_pr}<p:cNvSpPr>{locks}</p:cNvSpPr><p:nvPr>{ph}{tags}</p:nvPr></p:nvSpPr>{properties}{text}</p:sp>"
        );
        return;
    }
    if let Some(Copy::Look {
        properties,
        picture: Some(fill),
        ..
    }) = &copy
    {
        let played = played.unwrap_or_default();
        let locks = picture_locks();
        let properties = in_mode(properties, mode);
        let _ = write!(
            out,
            "<p:pic><p:nvPicPr>{c_nv_pr}<p:cNvPicPr>{locks}</p:cNvPicPr><p:nvPr>{ph}{played}{tags}</p:nvPr></p:nvPicPr>{fill}{properties}</p:pic>"
        );
        return;
    }
    let picture = s.shape_type == 75 || (s.text.is_none() && preset(s.shape_type) == Some("rect"));
    let fill = match played {
        // What plays is a picture, one without its file too.
        Some(_) => Some(blip_fill(s, cx, rels).unwrap_or_else(|| {
            "<p:blipFill><a:stretch><a:fillRect/></a:stretch></p:blipFill>".to_string()
        })),
        None if picture => blip_fill(s, cx, rels),
        None => None,
    };
    if let Some(fill) = fill {
        let played = played.unwrap_or_default();
        let locks = picture_locks();
        let properties = format!(
            "<p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{}{}</p:spPr>",
            xfrm(s),
            line_xml(s, cx, false, "a:ln"),
            shadow_xml(&s.props, cx)
        );
        let properties = in_mode(&properties, mode);
        let _ = write!(
            out,
            "<p:pic><p:nvPicPr>{c_nv_pr}<p:cNvPicPr>{locks}</p:cNvPicPr><p:nvPr>{ph}{played}{tags}</p:nvPr></p:nvPicPr>{fill}{properties}</p:pic>"
        );
        return;
    }

    let connector = is_connector(s);
    let wordart = text_warp(s.shape_type).is_some();
    let (properties, words) = match copy {
        Some(Copy::Look {
            properties, words, ..
        }) => (properties, words),
        _ => {
            let look = older_look(s, cx, rels);
            (format!("<p:spPr>{}{look}</p:spPr>", place(s, cx)), None)
        }
    };
    let properties = in_mode(&properties, mode);
    if connector && s.text.is_none() {
        let locks = locks(LINE, "cxnSpLocks", &[]);
        let mut ends = String::new();
        for (tag, end) in ["stCxn", "endCxn"].into_iter().zip(s.attached) {
            if let Some((shape, site)) = end
                && ids.holds(shape)
            {
                let _ = write!(ends, "<a:{tag} id=\"{shape}\" idx=\"{site}\"/>");
            }
        }
        let _ = write!(
            out,
            "<p:cxnSp><p:nvCxnSpPr>{c_nv_pr}<p:cNvCxnSpPr>{locks}{ends}</p:cNvCxnSpPr><p:nvPr>{ph}{tags}</p:nvPr></p:nvCxnSpPr>{properties}</p:cxnSp>"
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
            .map(|t| {
                let words = words.filter(|words| words.agrees(t) && !stands_on_altered(t, cx));
                text_body(s, t, words.as_ref(), cx, rels, false)
            })
            .unwrap_or_default()
    };
    let locks = shape_locks();
    let _ = write!(
        out,
        "<p:sp><p:nvSpPr>{c_nv_pr}<p:cNvSpPr{tx_box}>{locks}</p:cNvSpPr><p:nvPr>{ph}{tags}</p:nvPr></p:nvSpPr>{properties}{body}</p:sp>"
    );
}

/// The place a shape states: none for a placeholder at the rectangle of its master's.
fn place(s: &Shape, cx: &Context<'_>) -> String {
    if at_master_rect(s, cx) {
        String::new()
    } else {
        xfrm(s)
    }
}

/// How `s` looks by its newer copy; none without one that a page can hold. WordArt keeps what the
/// older format states of its text.
fn newer_look(s: &Shape, cx: &Context<'_>, rels: &mut Rels) -> Option<Copy> {
    let data = s.props.complex(prop::NEWER_COPY)?;
    if text_warp(s.shape_type).is_some() {
        return None;
    }
    let older = Older {
        place: &place(s, cx),
        pictured: s.shape_type == 75,
        number: &shown_number(cx),
    };
    match cx.copies.shape(data, &older, rels) {
        Some(Copy::Sums) => None,
        Some(copy) => Some(copy),
        None => {
            cx.leave(Left::NewerCopy);
            None
        }
    }
}

/// The geometry, the fill, the line and the shadow the older format states for `s`.
fn older_look(s: &Shape, cx: &Context<'_>, rels: &mut Rels) -> String {
    let wordart = text_warp(s.shape_type).is_some();
    let connector = is_connector(s);
    // A placeholder states only what it sets itself; the rest it takes from its layout.
    let placeholder = s.placeholder.is_some();
    let geometry = if placeholder && s.props.get(prop::GEO_RIGHT).is_none() && s.shape_type == 1 {
        String::new()
    } else {
        geometry_xml(s)
    };
    let fill = if wordart || connector {
        "<a:noFill/>".to_string()
    } else if placeholder && s.props.flag(prop::FILL_BOOLEANS, 4).is_none() {
        String::new()
    } else {
        fill_xml(&s.props, cx, rels, s.shape_type != 202)
    };
    let line = if wordart {
        "<a:ln><a:noFill/></a:ln>".to_string()
    } else if placeholder && s.props.flag(prop::LINE_BOOLEANS, 3).is_none() {
        String::new()
    } else {
        line_xml(s, cx, !(s.shape_type == 202 || placeholder), "a:ln")
    };
    // The shadow of a WordArt text is the text's.
    let shadow = if wordart {
        String::new()
    } else {
        shadow_xml(&s.props, cx)
    };
    format!("{geometry}{fill}{line}{shadow}")
}

pub(crate) fn is_connector(s: &Shape) -> bool {
    (32..=40).contains(&s.shape_type) || s.shape_type == 20
}

/// The picture `s` shows, cropped as it states; none for a shape without one and for a picture that
/// could not be read.
fn blip_fill(s: &Shape, cx: &Context<'_>, rels: &mut Rels) -> Option<String> {
    let at = s.props.get(prop::PIB)?.saturating_sub(1);
    let part = cx.pictures.get(at as usize)?.as_ref()?;
    let rid = rels.add(REL_IMAGE, &relative(part), false);
    let crop = |p: u16| {
        s.props.get(p).map_or(0, |v| {
            (f64::from(v as i32) / 65536.0 * 100_000.0).round() as i64
        })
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
    Some(format!(
        "<p:blipFill><a:blip r:embed=\"{rid}\">{}</a:blip>{src}<a:stretch><a:fillRect/></a:stretch></p:blipFill>",
        recolored(&s.props)
    ))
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
    let stands_at = |rect: &[i64; 4]| rect.iter().zip(&s.rect).all(|(a, b)| (a - b).abs() <= 1);
    s.rotation == 0.0
        && !s.flip_h
        && !s.flip_v
        && match place_of(s, cx) {
            Some(place) => place.rect.as_ref().is_some_and(stands_at),
            None => cx
                .master_rects
                .iter()
                .any(|(t, rect)| *t == ty && stands_at(rect)),
        }
}

/// The placeholder of the slide's layout, a newer copy, that `s` takes: the one it names, else the
/// one of its type and index.
fn place_of<'a>(s: &Shape, cx: &Context<'a>) -> Option<&'a Place> {
    let placeholder = s.placeholder?;
    let ty = rect_type(placeholder_type(placeholder.kind)?);
    let named = s
        .follows
        .and_then(|id| cx.places.iter().find(|place| place.id == id));
    named.or_else(|| {
        cx.places.iter().find(|place| {
            place.rect_type == ty
                && (ty != "body"
                    || placeholder.position <= 0
                    || place.index == Some(i64::from(placeholder.position)))
        })
    })
}

/// The name PowerPoint 16.114 gives a converted shape that states none: its shape type's name
/// and its number in the drawing (measured on its conversions of Apache POI's binary decks,
/// placeholders included, which are rectangles in the binary format).
fn default_name(s: &Shape, id: u32) -> String {
    let base = match s.shape_type {
        1 => "Rectangle",
        3 => "Oval",
        _ if s.object.is_some() => "Object",
        75 => "Picture",
        202 => "Text Box",
        _ => "AutoShape",
    };
    let number = if s.spid > 1 { s.spid % 1024 } else { id - 1 };
    format!("{base} {number}")
}

/// A part name relative to `ppt/slides/` and its siblings.
pub(crate) fn relative(part: &str) -> String {
    format!("../{}", part.trim_start_matches("ppt/"))
}

/// The index of a slide's placeholder that takes none of its layout's.
const NO_PLACE: &str = " idx=\"4294967295\"";

fn placeholder_xml(s: &Shape, cx: &Context<'_>) -> String {
    let Some(p) = s.placeholder else {
        return String::new();
    };
    if let Some(place) = place_of(s, cx) {
        return place.element.clone();
    }
    match placeholder_type(p.kind) {
        Some("obj") if !cx.places.is_empty() => format!("<p:ph{NO_PLACE}/>"),
        Some(ty) if !cx.places.is_empty() => format!("<p:ph type=\"{ty}\"{NO_PLACE}/>"),
        Some(ty) => own_placeholder(ty, p),
        None => String::new(),
    }
}

/// The `p:ph` of the type `ty` by what its shape states.
fn own_placeholder(ty: &str, p: Held) -> String {
    let idx = if p.position > 0 && !matches!(ty, "title" | "ctrTitle") {
        format!(" idx=\"{}\"", p.position)
    } else {
        String::new()
    };
    let size = match p.size {
        1 => " sz=\"half\"",
        2 => " sz=\"quarter\"",
        _ => "",
    };
    format!("<p:ph type=\"{ty}\"{size}{idx}/>")
}

/// The date, footer and slide number `shapes` of a master as the places a slide takes on a layout
/// that shows them as they are.
pub(crate) fn footer_places(shapes: &[Shape]) -> Vec<Place> {
    shapes
        .iter()
        .filter_map(|shape| {
            let placeholder = shape.placeholder?;
            let ty = placeholder_type(placeholder.kind)?;
            Some(Place {
                id: shape.spid,
                element: own_placeholder(ty, placeholder),
                index: Some(i64::from(placeholder.position)),
                rect_type: rect_type(ty),
                rect: Some(shape.rect),
            })
        })
        .collect()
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
