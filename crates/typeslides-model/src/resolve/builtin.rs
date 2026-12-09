//! The body text style PowerPoint applies to a slide master that states none.
//!
//! A master without `p:bodyStyle` still draws its body placeholders bulleted: PowerPoint 16.114
//! drew the nine levels of a body placeholder at 28, 24, 20 and then 18 pt, each with a `•`
//! bullet, level `n` set at a left margin of 18 + 36·(n − 1) pt with an 18 pt hanging indent,
//! 10 pt before the first level and 5 pt before the others, at 90 % line spacing, and broke
//! Latin words at any character; the presentation's `p:defaultTextStyle` did not change any of
//! these. The same levels are the body style of the master PowerPoint writes when it repairs
//! a damaged one.

use std::sync::LazyLock;

use typecore_model::schema::a;
use typecore_ooxml::read_fragment;

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// The nine `a:lvlNpPr` elements of the built-in body style, as XML with the `a` prefix bound
/// by the enclosing element.
pub fn body_style_levels() -> String {
    (1..=9u32)
        .map(|n| {
            let mar = 228_600 + 457_200 * (n - 1);
            let size = [2800, 2400, 2000, 1800, 1800, 1800, 1800, 1800, 1800][n as usize - 1];
            let before = if n == 1 { 1000 } else { 500 };
            format!(
                "<a:lvl{n}pPr marL=\"{mar}\" indent=\"-228600\" algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"1\" hangingPunct=\"1\"><a:lnSpc><a:spcPct val=\"90000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"{before}\"/></a:spcBef><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/><a:defRPr sz=\"{size}\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:defRPr></a:lvl{n}pPr>"
            )
        })
        .collect()
}

static BODY_STYLE: LazyLock<a::TextListStyle> = LazyLock::new(|| {
    let xml = format!(
        "<a:lstStyle xmlns:a=\"{A}\">{}</a:lstStyle>",
        body_style_levels()
    );
    match read_fragment(xml.as_bytes()) {
        Ok(style) => style,
        Err(e) => panic!("the built-in body style is valid DrawingML: {e}"),
    }
});

/// The built-in body style, read once.
pub(super) fn body_style() -> &'static a::TextListStyle {
    &BODY_STYLE
}

#[cfg(test)]
mod tests {
    use super::body_style;

    #[test]
    fn every_level_is_read() {
        let style = body_style();
        let levels = [
            &style.lvl1p_pr,
            &style.lvl2p_pr,
            &style.lvl3p_pr,
            &style.lvl4p_pr,
            &style.lvl5p_pr,
            &style.lvl6p_pr,
            &style.lvl7p_pr,
            &style.lvl8p_pr,
            &style.lvl9p_pr,
        ];
        assert!(levels.iter().all(|l| l.is_some()));
        assert_eq!(style.unknown, Default::default());
    }
}
