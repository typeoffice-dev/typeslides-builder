//! The text styles PowerPoint applies to a slide master that states none.
//!
//! A master without `p:bodyStyle` still draws its body placeholders bulleted: PowerPoint 16.114
//! drew the nine levels of a body placeholder at 28, 24, 20 and then 18 pt, each with a `•`
//! bullet, level `n` set at a left margin of 18 + 36·(n − 1) pt with an 18 pt hanging indent,
//! 10 pt before the first level and 5 pt before the others, at 90 % line spacing, and broke
//! Latin words at any character. A master without `p:titleStyle` drew its title at 44 pt with
//! 90 % line spacing and no bullet. The presentation's `p:defaultTextStyle` changed neither.
//! A text box under a master without `p:otherStyle` took the presentation's default text style
//! where it had one, and otherwise set level `n` at a left margin of 36·(n − 1) pt in 18 pt.
//! The title and body levels are the styles of the master PowerPoint writes when it repairs a
//! damaged one.
//!
//! The words of a shape over a chart take no style of the master, the presentation or the chart.
//! PowerPoint 16.114 drew those that state nothing at 11 pt in the theme's minor font, black and
//! aligned left, and set level 2 at a left margin of 36 pt
//! (`testing/powerpoint-probes/theme-overrides`, `words`).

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

/// The left margin of level `n` (1 to 9) of text that is not a placeholder's, in EMU.
pub fn other_margin(n: u32) -> u32 {
    457_200 * (n - 1)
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
static OTHER_STYLE: LazyLock<a::TextListStyle> = LazyLock::new(|| {
    let levels: String = (1..=9u32)
        .map(|n| format!("<a:lvl{n}pPr marL=\"{}\"/>", other_margin(n)))
        .collect();
    read(&levels)
});

static OVER_CHART: LazyLock<a::TextListStyle> = LazyLock::new(|| {
    let levels: String = (1..=9u32)
        .map(|n| {
            format!(
                "<a:lvl{n}pPr marL=\"{}\"><a:defRPr sz=\"1100\"><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:defRPr></a:lvl{n}pPr>",
                other_margin(n)
            )
        })
        .collect();
    read(&levels)
});

/// The built-in style of the words of a shape over a chart, below the shape's own list style and
/// font reference, read once.
pub(super) fn over_chart() -> &'static a::TextListStyle {
    &OVER_CHART
}

/// The built-in style a slide master stating no `style` takes, read once. The title and body
/// styles stand where the master's would; the other style stands below the presentation's
/// default text style.
pub(super) fn style(style: MasterTextStyle) -> &'static a::TextListStyle {
    match style {
        MasterTextStyle::Title => &TITLE_STYLE,
        MasterTextStyle::Body => &BODY_STYLE,
        MasterTextStyle::Other => &OTHER_STYLE,
    }
}

#[cfg(test)]
mod tests {
    use super::{MasterTextStyle, over_chart, style};

    #[test]
    fn every_level_is_read() {
        for kind in [
            MasterTextStyle::Title,
            MasterTextStyle::Body,
            MasterTextStyle::Other,
        ] {
            let s = style(kind);
            assert!(s.lvl1p_pr.is_some(), "{kind:?}");
            assert_eq!(s.unknown, Default::default());
        }
        for kind in [MasterTextStyle::Body, MasterTextStyle::Other] {
            assert!(style(kind).lvl9p_pr.is_some(), "{kind:?}");
        }
        assert!(over_chart().lvl1p_pr.is_some() && over_chart().lvl9p_pr.is_some());
        assert_eq!(over_chart().unknown, Default::default());
    }
}
