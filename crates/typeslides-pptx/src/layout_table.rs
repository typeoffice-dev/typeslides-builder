//! The slide layouts PowerPoint writes of its own, as tables: each layout's type, name and
//! placeholders, each placeholder's `p:ph` attributes, rectangle and the text style it states
//! over its master's. The binary conversion's standard layouts and the default master's layouts
//! are both written from these.

use std::fmt::Write;

/// `emu` as the side of a slide: the least and the greatest a package can state
/// (`ST_SlideSizeCoordinate`).
pub(crate) fn slide_side(emu: i64) -> i64 {
    emu.clamp(914_400, 51_206_400)
}

/// A layout of a table: its type, name and placeholders.
pub(crate) struct StandardLayout {
    pub(crate) kind: &'static str,
    pub(crate) name: &'static str,
    pub(crate) placeholders: &'static [Placeholder],
}

/// A placeholder of a layout: its `p:ph` attributes, the rectangle it states on the slide its
/// table is written for (scaled to the slide) or none where it takes the master's, and the text
/// style it states over the master's.
#[derive(Clone, Copy)]
pub(crate) struct Placeholder {
    pub(crate) attributes: &'static str,
    pub(crate) rect: Option<[i64; 4]>,
    pub(crate) text: LayoutText,
}

/// The body and list style a layout's placeholder states.
#[derive(Clone, Copy)]
pub(crate) enum LayoutText {
    /// The master's, unchanged.
    Inherited,
    /// Vertical East Asian text, the master's style otherwise.
    Vertical,
    /// The first level's size in hundredths of a point, centred or not, anchored at the bottom.
    Title { size: u32, centred: bool },
    /// Each level's size in hundredths of a point (the fourth's for the fifth to the ninth), each
    /// level without a bullet at its step of half an inch where `unbulleted`.
    Levels {
        sizes: [u32; 4],
        unbulleted: bool,
        centred: bool,
        bold: bool,
        bottom: bool,
        /// Each level's text in the text colour lightened to 82 percent.
        muted: bool,
    },
}

impl LayoutText {
    /// The `a:bodyPr` and `a:lstStyle` elements of this style.
    pub(crate) fn xml(self) -> String {
        let level = |i: usize, attributes: &str, inner: &str| {
            format!("<a:lvl{n}pPr{attributes}>{inner}</a:lvl{n}pPr>", n = i + 1)
        };
        match self {
            LayoutText::Inherited => "<a:bodyPr/><a:lstStyle/>".into(),
            LayoutText::Vertical => "<a:bodyPr vert=\"eaVert\"/><a:lstStyle/>".into(),
            LayoutText::Title { size, centred } => format!(
                "<a:bodyPr anchor=\"b\"/><a:lstStyle>{}</a:lstStyle>",
                level(
                    0,
                    if centred { " algn=\"ctr\"" } else { "" },
                    &format!("<a:defRPr sz=\"{size}\"/>")
                )
            ),
            LayoutText::Levels {
                sizes,
                unbulleted,
                centred,
                bold,
                bottom,
                muted,
            } => {
                let mut out = String::from(if bottom {
                    "<a:bodyPr anchor=\"b\"/><a:lstStyle>"
                } else {
                    "<a:bodyPr/><a:lstStyle>"
                });
                for i in 0..9 {
                    let mut attributes = String::new();
                    let mut inner = String::new();
                    if unbulleted {
                        let _ = write!(attributes, " marL=\"{}\" indent=\"0\"", i * 457_200);
                        inner.push_str("<a:buNone/>");
                    }
                    if centred {
                        attributes.push_str(" algn=\"ctr\"");
                    }
                    let size = sizes[i.min(3)];
                    let bold = if bold { " b=\"1\"" } else { "" };
                    if muted {
                        let _ = write!(
                            inner,
                            "<a:defRPr sz=\"{size}\"{bold}><a:solidFill><a:schemeClr val=\"tx1\"><a:tint val=\"82000\"/></a:schemeClr></a:solidFill></a:defRPr>"
                        );
                    } else {
                        let _ = write!(inner, "<a:defRPr sz=\"{size}\"{bold}/>");
                    }
                    out.push_str(&level(i, &attributes, &inner));
                }
                out.push_str("</a:lstStyle>");
                out
            }
        }
    }
}

/// A placeholder with the master's text style.
pub(crate) const fn at(attributes: &'static str, rect: Option<[i64; 4]>) -> Placeholder {
    styled(attributes, rect, LayoutText::Inherited)
}

/// A placeholder with a text style of its own.
pub(crate) const fn styled(
    attributes: &'static str,
    rect: Option<[i64; 4]>,
    text: LayoutText,
) -> Placeholder {
    Placeholder {
        attributes,
        rect,
        text,
    }
}

/// The levels of a placeholder without bullets, each at its step of half an inch.
pub(crate) const fn unbulleted(sizes: [u32; 4], bold: bool, bottom: bool) -> LayoutText {
    LayoutText::Levels {
        sizes,
        unbulleted: true,
        centred: false,
        bold,
        bottom,
        muted: false,
    }
}

/// The date, footer and slide number placeholders every standard layout holds.
pub(crate) const FOOTERS: [Placeholder; 3] = [
    at("type=\"dt\" sz=\"half\" idx=\"10\"", None),
    at("type=\"ftr\" sz=\"quarter\" idx=\"11\"", None),
    at("type=\"sldNum\" sz=\"quarter\" idx=\"12\"", None),
];
