//! The text of a shape as DrawingML: its body, its paragraphs and its runs.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::LayoutText;
use super::escher::{Props, prop};
use super::further::Mark;
use super::links::{TextLink, link_index, link_xml};
use super::look::{fill_xml, line_xml, shadow_xml};
use super::newer::words::{Look, Words};
use super::preset::text_warp;
use super::shade::{Backdrop, Tone};
use super::sheet::Shape;
use super::text::{Chars, Field, MasterStyle, Para, Text, TextColor};
use super::xml::{Context, REL_IMAGE, Rels, emu, esc, field_id, placeholder_type, rect_type};
use crate::merge::relative;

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
        Some(1) => " vert=\"eaVert\"",
        Some(3) => " vert=\"vert\"",
        Some(2) => " vert=\"vert270\"",
        Some(5) => " vert=\"wordArtVert\"",
        _ => "",
    }
}

/// A WordArt shape's text: its string, in the shape's font and fill, under its warp.
pub(crate) fn wordart_body(s: &Shape, cx: &Context<'_>) -> String {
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
    let mut looks = String::new();
    for (bit, name) in [(5, "b"), (4, "i")] {
        if s.props.flag(prop::GTEXT_BOOLEANS, bit) == Some(true) {
            let _ = write!(looks, " {name}=\"1\"");
        }
    }
    // The line and the shadow of the shape are those of its letters.
    let line = line_xml(s, cx, true, "a:ln");
    let shadow = shadow_xml(&s.props, cx);
    let mut paras = String::new();
    // Every line states the look of the whole again.
    for text in text.split(['\r', '\n']) {
        if cx.over(paras.len()) {
            break;
        }
        let _ = write!(
            paras,
            "<a:p><a:pPr algn=\"ctr\"/><a:r><a:rPr lang=\"en-US\" sz=\"{size}\"{looks}>{line}{fill}{shadow}{latin}</a:rPr><a:t>{}</a:t></a:r></a:p>",
            esc(text)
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

/// The element that puts the picture `number` before a paragraph; none where the presentation has no
/// such picture.
fn picture_bullet(number: u16, cx: &Context<'_>, rels: &mut Rels) -> Option<String> {
    let rid = rels.add(
        REL_IMAGE,
        &relative(cx.part, cx.bullets.part(number)?),
        false,
    );
    Some(format!("<a:buBlip><a:blip r:embed=\"{rid}\"/></a:buBlip>"))
}

/// The paragraph properties of `p` at outline level `level`.
pub(crate) fn para_props(
    p: &Para,
    level: u16,
    cx: &Context<'_>,
    rels: &mut Rels,
    tag: &str,
    chars: &str,
) -> String {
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
            4 => "dist",
            5 => "thaiDist",
            6 => "justLow",
            _ => "l",
        };
        let _ = write!(a, " algn=\"{v}\"");
    }
    if let Some(size) = p.default_tab {
        let _ = write!(a, " defTabSz=\"{}\"", emu(f64::from(size)));
    }
    if let Some(align) = p.font_align {
        let v = match align {
            1 => "t",
            2 => "ctr",
            3 => "b",
            _ => "base",
        };
        let _ = write!(a, " fontAlgn=\"{v}\"");
    }
    // A line that breaks only between words is one that breaks no Latin word.
    for (name, stated) in [
        ("rtl", p.right_to_left),
        ("eaLnBrk", p.asian_breaks),
        ("latinLnBrk", p.word_breaks.map(|only| !only)),
        ("hangingPunct", p.hanging),
    ] {
        if let Some(stated) = stated {
            let _ = write!(a, " {name}=\"{}\"", u8::from(stated));
        }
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
    let number = match p.mark {
        Some(Mark::Number(scheme, start)) => auto_number_type(scheme).map(|ty| (ty, start)),
        _ => None,
    };
    let mark = match p.mark {
        Some(Mark::Picture(picture)) => picture_bullet(picture, cx, rels),
        _ => number.map(|(ty, start)| {
            let start = if start > 1 {
                format!(" startAt=\"{start}\"")
            } else {
                String::new()
            };
            format!("<a:buAutoNum type=\"{ty}\"{start}/>")
        }),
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
        // A number that no bullet font is stated for is in the text's font.
        match (
            number,
            p.bullet_has_font,
            p.bullet_font.and_then(|f| cx.fonts.own(f)),
        ) {
            (_, Some(false), _) => inner.push_str("<a:buFontTx/>"),
            (None, _, Some(f)) | (Some(_), Some(true), Some(f)) => {
                inner.push_str(&f.element("buFont"));
            }
            (Some(_), _, _) => inner.push_str("<a:buFontTx/>"),
            _ => {}
        }
    }
    match p.bullet {
        Some(true) => match mark {
            Some(mark) => inner.push_str(&mark),
            None => {
                let c = p.bullet_char.unwrap_or('\u{2022}');
                let _ = write!(inner, "<a:buChar char=\"{}\"/>", esc(&c.to_string()));
            }
        },
        Some(false) => inner.push_str("<a:buNone/>"),
        // A mark of a paragraph whose bullet the style turns on stands in the style's place.
        None => inner.push_str(&mark.unwrap_or_default()),
    }
    if let Some(stops) = &p.tabs {
        inner.push_str("<a:tabLst>");
        for stop in stops {
            let align = match stop.kind {
                1 => "ctr",
                2 => "r",
                3 => "dec",
                _ => "l",
            };
            let _ = write!(
                inner,
                "<a:tab pos=\"{}\" algn=\"{align}\"/>",
                emu(f64::from(stop.at))
            );
        }
        inner.push_str("</a:tabLst>");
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
pub(crate) fn char_props(
    c: &Chars,
    look: Option<&Look>,
    behind: Backdrop,
    cx: &Context<'_>,
) -> (String, String) {
    let mut a = String::new();
    if let Some(upright) = c.kumimoji {
        let _ = write!(a, " kumimoji=\"{}\"", u8::from(upright));
    }
    if let Some(sz) = c.size {
        let whole = i64::from(sz) * 100;
        if let Some(size) = look.map_or(Some(whole), |look| look.size(whole)) {
            let _ = write!(a, " sz=\"{size}\"");
        }
    }
    if let Some(b) = c.bold {
        let _ = write!(a, " b=\"{}\"", u8::from(b));
    }
    if let Some(i) = c.italic {
        let _ = write!(a, " i=\"{}\"", u8::from(i));
    }
    if let Some(u) = c.underline {
        let line = look.and_then(|look| look.underline.as_deref());
        let line = if u { line.unwrap_or("sng") } else { "none" };
        let _ = write!(a, " u=\"{line}\"");
    }
    if let Some(p) = c.position.filter(|p| *p != 0) {
        let whole = i64::from(p) * 1000;
        let raised = look.and_then(|look| look.raised).unwrap_or(whole);
        let _ = write!(a, " baseline=\"{raised}\"");
    }
    let mut inner = String::new();
    if let Some(look) = look {
        a.push_str(&look.attributes);
        // The letters of a run are kerned from the size their style states.
        let kern = look.kern.as_deref();
        if let Some(kern) = kern.filter(|kern| look.of_level || *kern != KERNED_FROM) {
            let _ = write!(a, " kern=\"{}\"", esc(kern));
        }
        inner.push_str(&look.line);
    }
    if let Some(fill) = look.and_then(|look| look.fill(c.color.is_some())) {
        inner.push_str(fill);
    } else if let Some(col) = c.color {
        let _ = write!(
            inner,
            "<a:solidFill>{}</a:solidFill>",
            cx.colors.text_color(col)
        );
    }
    if let Some(look) = look.filter(|look| !look.effects.is_empty()) {
        inner.push_str(&look.effects);
    } else if c.shadow == Some(true) {
        inner.push_str(&behind.shadow(c.color, &cx.colors));
    }
    if let Some(look) = look {
        inner.push_str(&look.marks);
    }
    let own = |font: Option<u16>| font.and_then(|f| cx.fonts.own(f));
    let further = |font: Option<u16>| font.and_then(|f| cx.fonts.further(f));
    // The one older font stands for both scripts: its character set says for which of them.
    let (east_asian, complex) = match c.further {
        Some(fonts) => (further(fonts.east_asian), further(fonts.complex)),
        None => match own(c.east_asian_font) {
            Some(font) if !font.is_east_asian() => (None, Some(font)),
            font => (font, None),
        },
    };
    // A font of the theme stands in the older run by its name.
    let theme = |n: usize| look.and_then(|look| look.theme_fonts[n].as_deref());
    let of_level = look.is_some_and(|look| look.of_level);
    for (font, tag, theme) in [
        (own(c.font), "latin", theme(0)),
        (east_asian, "ea", theme(1)),
        (complex, "cs", theme(2)),
        (own(c.symbol_font), "sym", None),
    ] {
        match (font, theme) {
            (font, Some(theme)) if font.is_some() || of_level => {
                let _ = write!(inner, "<a:{tag} typeface=\"{theme}\"/>");
            }
            (Some(font), _) => inner.push_str(&font.element(tag)),
            (None, _) => {}
        }
    }
    (a, inner)
}

/// The colour of letters no style states one for: that of the scheme's text.
const LETTERS: TextColor = TextColor::Scheme(1);

/// The master style of text type `ty`.
fn master_style<'a>(cx: &Context<'a>, ty: u32) -> Option<&'a MasterStyle> {
    cx.styles
        .iter()
        .find(|(t, _)| u32::from(*t) == ty)
        .map(|(_, st)| &**st)
}

/// Level `i` of the master style text type `ty` takes: a centre or partial type ([MS-PPT]
/// `TextTypeEnum` 5 to 8) states what it changes over the title or body type.
fn whole_level(cx: &Context<'_>, ty: u32, i: usize) -> (Para, Chars) {
    let level = |ty: u32| {
        master_style(cx, ty)
            .and_then(|st| st.levels.get(i).cloned())
            .unwrap_or_default()
    };
    match whole_type(ty) {
        whole if whole != ty => {
            let (base_para, base_chars) = level(whole);
            let (para, chars) = level(ty);
            (base_para.over(&para), base_chars.over(&chars))
        }
        _ => level(ty),
    }
}

/// The text type whose master style the one of `ty` states its changes over: the title's for a
/// centre title, the body's for a centre or partial body, else its own.
fn whole_type(ty: u32) -> u32 {
    match ty {
        6 => 0,
        5 | 7 | 8 => 1,
        whole => whole,
    }
}

/// Whether a paragraph of `t` stands on a level of its master's style that was altered after the
/// newer copies were made ([`MasterStyle::altered`]).
pub(crate) fn stands_on_altered(t: &Text, cx: &Context<'_>) -> bool {
    let altered = master_style(cx, whole_type(t.text_type)).map_or(0, |style| style.altered);
    let on = |level: u16| altered.checked_shr(u32::from(level)).unwrap_or(0) & 1 == 1;
    altered != 0 && (t.paras.is_empty() && on(0) || t.paras.iter().any(|run| on(run.level)))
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
    Some(MasterStyle { levels, altered: 0 })
}

/// The type of the texts of shapes that are no placeholder ([MS-PPT] 2.13.33 `Tx_TYPE_OTHER`).
const OTHER: u32 = 4;

/// The text `t` of the shape `s`, or of the table cell `s`, whose place and margins the cell's own
/// properties state. `words` says how it looks by the shape's newer copy.
pub(crate) fn text_body(
    s: &Shape,
    t: &Text,
    words: Option<&Words>,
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
        // A frame that grows with its text by the older format does not shrink it.
        let grows = s.props.flag(prop::TEXT_BOOLEANS, 1) == Some(true);
        let fit = words.filter(|_| !grows).map_or("", Words::fit);
        let body = body_properties(s, fit, inherited_anchor);
        format!("<p:txBody>{body}<a:lstStyle/>")
    };
    // A text of more characters than the part may hold bytes is not gone through.
    if cx.over(t.chars.len()) {
        return out;
    }
    let mut text: Vec<u16> = t.chars.clone();
    if let Some(words) = words {
        words.restore_small(&mut text);
    }
    let paragraphs: Vec<&[u16]> = text.split(|c| *c == 0x0D).collect();
    // Where each character run ends, so finding a character's run is a search, not a walk.
    let run_ends = ends_of(&t.runs);
    // The languages have runs of their own; past them all text is in the document's.
    let language_ends = ends_of(&t.languages);
    let language_run = |at: usize| language_ends.partition_point(|end| *end <= at);
    let language_at = |at: usize| {
        t.languages
            .get(language_run(at))
            .map_or(cx.language, |run| run.props)
            .attributes(cx.language)
    };
    let run_of = |at: usize| {
        (
            run_ends.partition_point(|end| *end <= at),
            language_run(at),
            words.map(|words| words.stretch(at)),
        )
    };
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
    let links_of = |pointed: bool| -> (Vec<&TextLink>, Vec<Option<usize>>) {
        let links: Vec<_> = t.links.iter().filter(|l| l.pointed == pointed).collect();
        let ranges: Vec<_> = links.iter().map(|l| (l.start, l.end)).collect();
        // A text without links needs no place for each of its characters.
        let index = if ranges.is_empty() {
            Vec::new()
        } else {
            link_index(&ranges, text.len())
        };
        (links, index)
    };
    let ((clicks, click_of), (points, point_of)) = (links_of(false), links_of(true));
    // The element of each link, made for the first piece of text it stands on.
    let (mut clicks_made, mut points_made) = (BTreeMap::new(), BTreeMap::new());
    // Whether a shape that says nothing of its fill has one.
    let filled = cell || (s.shape_type != 202 && s.placeholder.is_none());
    let ground = Tone::of_fill(&s.props, filled, &cx.colors).unwrap_or(cx.ground);
    let mut start = 0usize;
    for (n, chars) in paragraphs.into_iter().enumerate() {
        if cx.over(out.len()) {
            return out;
        }
        let end = start + chars.len();
        let run = para_run(t, &para_ends, start);
        let level = run.map(|r| r.level).unwrap_or(0);
        let own = run.map(|r| r.props.clone()).unwrap_or_default();
        let style = base.as_ref().and_then(|b| b.levels.get(level as usize));
        // The text's ruler sets a level's margin and indent and the tab stops between the style
        // and the paragraph's own properties.
        let (left_margin, indent) = t.ruler.get(usize::from(level)).copied().unwrap_or_default();
        let own = Para {
            left_margin,
            indent,
            default_tab: t.default_tab,
            tabs: t.tabs.clone(),
            ..Para::default()
        }
        .over(&own);
        let mut para = match style {
            Some((p, _)) => p.over(&own),
            None => own,
        };
        if let Some([lines, before, after]) = words.and_then(|words| words.spacings(n)) {
            (para.line_spacing, para.space_before, para.space_after) = (lines, before, after);
        }
        // A paragraph's indent is written from its left margin, so a paragraph that states one
        // of the two states the other at its master's value; a bullet font, colour or size
        // applies only where the bullet takes its own, which the master may decide. A paragraph that
        // turns its bullet on and states no mark or no character has those of its level; one that
        // states either and leaves the bullet to its level has it where the level does.
        let (whole, letters) = whole_level(cx, t.text_type, usize::from(level));
        let marked = para.mark.is_some() || para.bullet_char.is_some();
        if marked && para.bullet.is_none() && whole.bullet == Some(true) {
            para.bullet = Some(true);
        }
        let unmarked = para.bullet == Some(true) && para.mark.is_none();
        if unmarked
            || para.left_margin.is_some() != para.indent.is_some()
            || (para.bullet_font.is_some() && para.bullet_has_font.is_none())
            || (para.bullet_color.is_some() && para.bullet_has_color.is_none())
            || (para.bullet_size.is_some() && para.bullet_has_size.is_none())
        {
            if unmarked {
                para.mark = whole.mark;
                para.bullet_char = para.bullet_char.or(whole.bullet_char);
            }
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
        // PowerPoint 16.114 numbers a placeholder's paragraph in the text's font where its bullet
        // takes the font its level states for bullets it leaves in the text's; a text box keeps it.
        if matches!(para.mark, Some(Mark::Number(..)))
            && t.text_type != OTHER
            && para.bullet_has_font == Some(true)
            && whole.bullet_has_font != Some(true)
            && para.bullet_font.is_some()
            && para.bullet_font == whole.bullet_font
        {
            para.bullet_has_font = Some(false);
        }
        let style_chars = style.map(|(_, c)| c.clone());
        let behind = Backdrop {
            ground,
            letters: letters.color.unwrap_or(LETTERS),
        };
        out.push_str("<a:p>");
        out.push_str(&para_props(&para, level, cx, rels, "pPr", ""));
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
            let links_at = |k: usize| {
                let at = |index: &[Option<usize>]| index.get(k).copied().flatten();
                (at(&click_of), at(&point_of))
            };
            let field = field_at(i);
            let shown = field.and_then(|field| field_text(field, cx));
            // A field that shows nothing is passed over, with what stands on it.
            if field.is_some() && shown.is_none() {
                i += 1;
                continue;
            }
            let (click, point) = links_at(i);
            let clicked = made_once(&mut clicks_made, click, |n| {
                link_xml("a:hlinkClick", &clicks[n].action, cx, rels)
            });
            let pointed = made_once(&mut points_made, point, |n| {
                link_xml("a:hlinkMouseOver", &points[n].action, cx, rels)
            });
            let look = words.and_then(|words| words.look(i));
            let (attrs, inner) = char_props(&props, look, behind, cx);
            let attrs = language_at(i) + &attrs;
            // A field stands on its own character, which the field's text replaces.
            if let Some((ty, shown)) = shown {
                let Some(ty) = ty else {
                    let _ = write!(
                        out,
                        "<a:r><a:rPr{attrs} dirty=\"0\">{inner}{clicked}{pointed}</a:rPr><a:t>{}</a:t></a:r>",
                        esc(&shown)
                    );
                    i += 1;
                    continue;
                };
                let _ = write!(
                    out,
                    "<a:fld id=\"{}\" type=\"{ty}\"><a:rPr{attrs} dirty=\"0\">{inner}{clicked}{pointed}</a:rPr><a:t>{}</a:t></a:fld>",
                    field_id(cx.part, s.spid, i),
                    esc(&shown)
                );
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < end
                && run_of(j) == run_of(i)
                && links_at(j) == links_at(i)
                && field_at(j).is_none()
            {
                j += 1;
            }
            let segment = &text[i..j];
            for (k, piece) in segment.split(|c| *c == 0x0B).enumerate() {
                // Every line states the look and the link of the whole again.
                if cx.over(out.len()) {
                    return out;
                }
                if k > 0 {
                    let _ = write!(out, "<a:br><a:rPr{attrs}>{inner}</a:rPr></a:br>");
                }
                if piece.is_empty() {
                    continue;
                }
                let _ = write!(
                    out,
                    "<a:r><a:rPr{attrs} dirty=\"0\">{inner}{clicked}{pointed}</a:rPr><a:t>{}</a:t></a:r>",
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
        let look = words.and_then(|words| words.look(end));
        let (attrs, inner) = char_props(&end_props, look, behind, cx);
        let attrs = language_at(end) + &attrs;
        let _ = write!(
            out,
            "<a:endParaRPr{attrs} dirty=\"0\">{inner}</a:endParaRPr></a:p>"
        );
        start = end + 1;
    }
    out.push_str(if cell { "</a:txBody>" } else { "</p:txBody>" });
    out
}

/// The element of the link `n`, made by `make` for the first piece of text it stands on and kept in
/// `made`; empty for none.
fn made_once(
    made: &mut BTreeMap<usize, String>,
    n: Option<usize>,
    make: impl FnOnce(usize) -> Option<String>,
) -> &str {
    let Some(n) = n else {
        return "";
    };
    made.entry(n).or_insert_with(|| make(n).unwrap_or_default())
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

/// What a slide number field shows: the slide's number, or the number placeholder on a master.
pub(crate) fn shown_number(cx: &Context<'_>) -> String {
    cx.slide_number
        .map_or_else(|| "\u{2039}#\u{203A}".to_string(), |n| n.to_string())
}

/// A field's type and the text it shows: a date field shows no stored date, since the binary file
/// stores none and the renderer prints the date of the day it draws; a header or footer field
/// has no field type and shows nothing.
fn field_text(field: Field, cx: &Context<'_>) -> Option<(Option<String>, String)> {
    let said = |ty: &str| {
        let text = cx.said.filter(|said| said.shows(ty))?.text(ty);
        Some((None, text.to_string()))
    };
    match field {
        Field::SlideNumber => Some((Some("slidenum".into()), shown_number(cx))),
        Field::DateTime(index) => Some((
            Some(format!("datetime{}", u32::from(index) + 1)),
            String::new(),
        )),
        Field::GenericDate => Some((Some("datetime".into()), String::new())),
        Field::Header => said("hdr"),
        Field::Footer => said("ftr"),
    }
}

/// The size from which PowerPoint kerns the letters of a style that says none of its own, in
/// hundredths of a point.
pub(crate) const KERNED_FROM: &str = "1200";

/// The levels of a text style whose letters are kerned where no newer copy says from which size,
/// as PowerPoint 16.114 writes them of an older file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kerned {
    /// The first level, in titles.
    First,
    /// Every level, in the other styles.
    Every,
}

impl Kerned {
    /// Those of the texts of type `ty` ([MS-PPT] 2.13.33 `TextTypeEnum`).
    pub fn of(ty: u16) -> Kerned {
        if ty == 0 {
            Kerned::First
        } else {
            Kerned::Every
        }
    }

    /// Whether level `n`, from 1, is one of them.
    fn holds(self, n: usize) -> bool {
        self == Kerned::Every || n == 1
    }
}

/// The text style levels of a master text style as `a:lvlNpPr` elements.
pub(crate) fn style_levels(
    style: &MasterStyle,
    looks: &[Look],
    kerned: Kerned,
    cx: &Context<'_>,
    rels: &mut Rels,
) -> String {
    let mut out = String::new();
    for (i, level) in style.levels.iter().enumerate() {
        out.push_str(&level_xml(level, looks.get(i), i + 1, kerned, cx, rels));
    }
    out
}

/// The element of level `n`, from 1, of a text style: its paragraphs and its letters, which look as
/// `look` says where that is the level the copy was made of.
pub(crate) fn level_xml(
    (para, chars): &(Para, Chars),
    look: Option<&Look>,
    n: usize,
    kerned: Kerned,
    cx: &Context<'_>,
    rels: &mut Rels,
) -> String {
    let look = look.filter(|look| look.stands_for(chars));
    let (mut attrs, inner) = level_letters(chars, look, cx);
    if look.is_none() && kerned.holds(n) {
        let _ = write!(attrs, " kern=\"{KERNED_FROM}\"");
    }
    let def = format!("<a:defRPr{attrs}>{inner}</a:defRPr>");
    let tag = format!("lvl{n}pPr");
    let p = para_props(para, 0, cx, rels, &tag, &def);
    if p.is_empty() {
        format!("<a:{tag}>{def}</a:{tag}>")
    } else {
        p
    }
}

/// The attributes of the letters of a level of a text style and what they hold. `look` is what the
/// newer copy says of them, where it stands for the level.
pub(crate) fn level_letters(
    chars: &Chars,
    look: Option<&Look>,
    cx: &Context<'_>,
) -> (String, String) {
    let behind = Backdrop {
        ground: cx.ground,
        letters: LETTERS,
    };
    char_props(chars, look, behind, cx)
}
