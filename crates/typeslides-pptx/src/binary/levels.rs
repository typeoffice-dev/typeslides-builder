//! The levels of a text style the older format has none for: it states five at most, and a
//! presentation has nine.
//!
//! PowerPoint 16.114 takes the sixth to the ninth from the newer copy of the styles. A level the
//! copy leaves out repeats the last one the style has, each of the four half an inch further in.
//! Where a master has no copy they are those of a new presentation, and its titles repeat theirs.

use typeslides_model::resolve::{body_style_level, plain_margin};

use super::body::{level_letters, level_xml};
use super::newer::words::Look;
use super::text::{MasterStyle, Para};
use super::xml::{Context, Rels};

/// The levels the older format can state.
const STATED: usize = 5;
/// The levels a presentation has.
const LEVELS: usize = 9;
/// Half an inch in the units of the older format.
const STEP: u16 = 288;

/// The levels six to nine as the newer copy of a text style states them, each one element.
pub(crate) type Deep = [Option<String>; LEVELS - STATED];

/// Where the levels six to nine of a text style come from.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Deeper<'a> {
    /// The newer copy.
    Copy(&'a Deep),
    /// The last level the style has.
    Last,
    /// The body text of a new presentation.
    NewBody,
    /// The text of a new presentation that is no title and no body, of this size in hundredths of
    /// a point.
    NewText(u32),
    /// The text of a new presentation, in the letters of the last level.
    Letters,
}

/// The levels of `style` behind those it states, whose looks are `looks`.
pub(crate) fn further_levels(
    style: &MasterStyle,
    looks: &[Look],
    deeper: Deeper<'_>,
    cx: &Context<'_>,
    rels: &mut Rels,
) -> String {
    let own = style.levels.len();
    let Some((para, chars)) = style.levels.last() else {
        return String::new();
    };
    let look = looks.get(own - 1);
    let mut out = String::new();
    for n in own + 1..=LEVELS {
        let beyond = n.checked_sub(STATED + 1);
        out += &match (beyond, deeper) {
            (Some(at), Deeper::Copy(deep)) if deep[at].is_some() => {
                deep[at].clone().unwrap_or_default()
            }
            (Some(_), Deeper::NewBody) => body_style_level(n as u32),
            (Some(_), Deeper::NewText(size)) => text_level(
                n,
                &format!(" sz=\"{size}\""),
                "<a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/>",
            ),
            (Some(_), Deeper::Letters) => {
                let (attrs, inner) = level_letters(chars, look, cx);
                text_level(n, &attrs, &inner)
            }
            _ => {
                let further = beyond.map_or(0, |at| STEP * (at as u16 + 1));
                level_xml(&moved(para, further), chars, look, n, cx, rels)
            }
        };
    }
    out
}

/// `para` with its lines `further` in.
fn moved(para: &Para, further: u16) -> Para {
    if further == 0 {
        return para.clone();
    }
    Para {
        left_margin: Some(para.left_margin.unwrap_or(0).saturating_add(further)),
        indent: para.indent.map(|indent| indent.saturating_add(further)),
        ..para.clone()
    }
}

/// The level `n` of a new presentation's text, with the attributes `attrs` of its letters and what
/// they hold, `inner`.
fn text_level(n: usize, attrs: &str, inner: &str) -> String {
    let margin = plain_margin(n as u32);
    let kerned = if attrs.contains(" kern=\"") {
        ""
    } else {
        " kern=\"1200\""
    };
    format!(
        "<a:lvl{n}pPr marL=\"{margin}\" algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"1\" hangingPunct=\"1\"><a:defRPr{attrs}{kerned}>{inner}</a:defRPr></a:lvl{n}pPr>"
    )
}
