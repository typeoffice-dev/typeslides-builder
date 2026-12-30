//! The text styles PowerPoint applies where a deck states none.
//!
//! A style a deck states is the whole style, however little it says
//! ([`TextChain`](typecore_model::resolve::TextChain)). One it leaves out is one of these, as
//! PowerPoint 16.114 drew it (`testing/powerpoint-probes/text-styles`):
//!
//! - the title style of a slide master: 44 pt at 90 % line spacing, without a bullet, in the
//!   theme's major font;
//! - its body style: nine levels at 28, 24, 20 and then 18 pt, each with a `•` bullet, level `n`
//!   at a left margin of 18 + 36·(n − 1) pt with an 18 pt hanging indent, 10 pt before the first
//!   level and 5 pt before the others, at 90 % line spacing;
//! - the presentation's default text style and a master's other style: 18 pt, level `n` at a left
//!   margin of 36·(n − 1) pt;
//! - a notes master's notes style: the same at 12 pt.
//!
//! All are black (`tx1`) and aligned left, kern from 12 pt and let a Latin word break at any
//! character; those but the title's are in the theme's minor font. PowerPoint writes the plain
//! levels into a presentation it saves, and the title and body levels into the master it makes
//! for a damaged one.
//!
//! The words of a table cell take the theme's minor font in `tx1` over the master's other style,
//! whatever face and color that states.
//!
//! The words of a shape over a chart take no style of the master, the presentation or the chart.
//! PowerPoint 16.114 drew those that state nothing at 11 pt in the theme's minor font, black,
//! aligned left and unkerned, let a Latin word break at any character, and set level 2 at a left
//! margin of 36 pt (`testing/powerpoint-probes/theme-overrides`, `words`).
//!
//! The words of a SmartArt and of a locked canvas take no style of the deck and none of these
//! (`testing/powerpoint-probes/text-styles`, `diagram` and `canvas`).

use std::sync::LazyLock;

use typecore_model::schema::a;
use typecore_ooxml::read_fragment;

use super::MasterTextStyle;

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// The `a:lvl1pPr` of the built-in title style, as XML with the `a` prefix bound by the
/// enclosing element.
pub fn title_style_levels() -> String {
    "<a:lvl1pPr algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"1\" hangingPunct=\"1\"><a:lnSpc><a:spcPct val=\"90000\"/></a:lnSpc><a:spcBef><a:spcPct val=\"0\"/></a:spcBef><a:buNone/><a:defRPr sz=\"4400\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/><a:ea typeface=\"+mj-ea\"/><a:cs typeface=\"+mj-cs\"/></a:defRPr></a:lvl1pPr>".into()
}

/// The left margin of level `n` (1 to 9) of text that is no title or body, in EMU.
pub fn plain_margin(n: u32) -> u32 {
    457_200 * (n - 1)
}

/// The nine `a:lvlNpPr` elements that set text at `size` hundredths of a point in the theme's
/// minor font, a step further in per level, a Latin word breaking at any character where
/// `breaks_words`, as XML with the `a` prefix bound by the enclosing element.
pub fn plain_levels(size: u32, breaks_words: bool) -> String {
    let breaks = u8::from(breaks_words);
    (1..=9u32)
        .map(|n| {
            format!(
                "<a:lvl{n}pPr marL=\"{margin}\" algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"{breaks}\" hangingPunct=\"1\"><a:defRPr sz=\"{size}\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:defRPr></a:lvl{n}pPr>",
                margin = plain_margin(n),
            )
        })
        .collect()
}

/// The nine `a:lvlNpPr` elements of the built-in default text style of a presentation, which are
/// those of a master's built-in other style too, as XML with the `a` prefix bound by the
/// enclosing element.
pub fn default_text_levels() -> String {
    plain_levels(1800, true)
}

/// The nine `a:lvlNpPr` elements of the built-in body style, as XML with the `a` prefix bound
/// by the enclosing element.
pub fn body_style_levels() -> String {
    (1..=9u32).map(body_style_level).collect()
}

/// The element of level `n` (1 to 9) of the built-in body style.
pub fn body_style_level(n: u32) -> String {
    let mar = 228_600 + 457_200 * (n - 1);
    let size = match n {
        1 => 2800,
        2 => 2400,
        3 => 2000,
        _ => 1800,
    };
    let before = if n == 1 { 1000 } else { 500 };
    format!(
        "<a:lvl{n}pPr marL=\"{mar}\" indent=\"-228600\" algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"1\" hangingPunct=\"1\"><a:lnSpc><a:spcPct val=\"90000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"{before}\"/></a:spcBef><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/><a:defRPr sz=\"{size}\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:defRPr></a:lvl{n}pPr>"
    )
}

/// A list style read from its levels.
fn read(levels: &str) -> a::TextListStyle {
    let xml = format!("<a:lstStyle xmlns:a=\"{A}\">{levels}</a:lstStyle>");
    match read_fragment(xml.as_bytes()) {
        Ok(style) => style,
        Err(e) => panic!("a built-in text style is valid DrawingML: {e}"),
    }
}

static TITLE_STYLE: LazyLock<a::TextListStyle> = LazyLock::new(|| read(&title_style_levels()));
static BODY_STYLE: LazyLock<a::TextListStyle> = LazyLock::new(|| read(&body_style_levels()));
static DEFAULT_TEXT: LazyLock<a::TextListStyle> = LazyLock::new(|| read(&default_text_levels()));
static NOTES_STYLE: LazyLock<a::TextListStyle> = LazyLock::new(|| read(&plain_levels(1200, true)));

static OVER_CHART: LazyLock<a::TextListStyle> = LazyLock::new(|| {
    let levels: String = (1..=9u32)
        .map(|n| {
            format!(
                "<a:lvl{n}pPr marL=\"{}\" latinLnBrk=\"1\"><a:defRPr sz=\"1100\"><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:defRPr></a:lvl{n}pPr>",
                plain_margin(n)
            )
        })
        .collect();
    read(&levels)
});

static CELL_FONT: LazyLock<a::FontReference> = LazyLock::new(|| {
    let xml =
        format!("<a:fontRef xmlns:a=\"{A}\" idx=\"minor\"><a:schemeClr val=\"tx1\"/></a:fontRef>");
    match read_fragment(xml.as_bytes()) {
        Ok(reference) => reference,
        Err(e) => panic!("the font of table cells is valid DrawingML: {e}"),
    }
});

/// The built-in style of the words of a shape over a chart, below the shape's own list style and
/// font reference, read once.
pub(super) fn over_chart() -> &'static a::TextListStyle {
    &OVER_CHART
}

/// The built-in default text style of a presentation that states none, read once.
pub(crate) fn default_text() -> &'static a::TextListStyle {
    &DEFAULT_TEXT
}

/// The built-in notes style of a notes master that states none, read once.
pub(super) fn notes() -> &'static a::TextListStyle {
    &NOTES_STYLE
}

/// The font the words of every table cell take over the master's other style, read once.
pub(super) fn cell_font() -> &'static a::FontReference {
    &CELL_FONT
}

/// The built-in style of a slide master that states no `style`, read once.
pub(super) fn style(style: MasterTextStyle) -> &'static a::TextListStyle {
    match style {
        MasterTextStyle::Title => &TITLE_STYLE,
        MasterTextStyle::Body => &BODY_STYLE,
        MasterTextStyle::Other => &DEFAULT_TEXT,
    }
}

#[cfg(test)]
mod tests {
    use super::{MasterTextStyle, cell_font, default_text, notes, over_chart, style};

    #[test]
    fn every_level_is_read() {
        let title = style(MasterTextStyle::Title);
        assert!(title.lvl1p_pr.is_some());
        assert_eq!(title.unknown, Default::default());
        for nine in [
            style(MasterTextStyle::Body),
            style(MasterTextStyle::Other),
            default_text(),
            notes(),
            over_chart(),
        ] {
            assert!(nine.lvl1p_pr.is_some() && nine.lvl9p_pr.is_some());
            assert_eq!(nine.unknown, Default::default());
        }
        assert!(cell_font().idx.is_some() && cell_font().choice.is_some());
    }
}
