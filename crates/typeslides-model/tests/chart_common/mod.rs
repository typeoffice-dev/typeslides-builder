//! A chart part read under a slide's theme, shared by the chart reader's tests.
#![allow(dead_code)]

use typecore_color::Rgb;
use typecore_model::chart::{ChartData, read};
use typecore_model::resolve::Fill;
use typecore_model::schema::{a, c};
use typeslides_model::deck::Deck;
use typeslides_model::read_part;
use typeslides_model::resolve::Scope;

#[path = "../common/mod.rs"]
mod common;

/// The colour scheme SlideGlance 1's parser tests read under.
pub const SCHEME: [(&str, &str); 12] = [
    ("dk1", "000000"),
    ("lt1", "FFFFFF"),
    ("dk2", "000000"),
    ("lt2", "FFFFFF"),
    ("accent1", "4472C4"),
    ("accent2", "ED7D31"),
    ("accent3", "A5A5A5"),
    ("accent4", "FFC000"),
    ("accent5", "5B9BD5"),
    ("accent6", "70AD47"),
    ("hlink", "000000"),
    ("folHlink", "000000"),
];

/// A deck and a chart part, which [`Held::data`] reads.
pub struct Held {
    deck: Deck,
    space: c::ChartSpace,
}

impl Held {
    pub fn deck(&self) -> &Deck {
        &self.deck
    }

    pub fn space(&self) -> &c::ChartSpace {
        &self.space
    }

    /// The chart read under the slide's theme.
    pub fn data(&self) -> ChartData<'_> {
        let scope = Scope::slide(&self.deck, 0).expect("the slide");
        read(&scope.theme(), &self.space)
            .expect("its colours resolve")
            .expect("a chart")
    }
}

/// A `c:chartSpace` of `body` under the scheme with `changes` made to it.
pub fn space_under(changes: &[(&str, &str)], body: &str) -> Held {
    let scheme: String = SCHEME
        .iter()
        .map(|(slot, hex)| {
            let hex = changes
                .iter()
                .find(|(s, _)| s == slot)
                .map_or(*hex, |(_, h)| *h);
            format!(r#"<a:{slot}><a:srgbClr val="{hex}"/></a:{slot}>"#)
        })
        .collect();
    let deck = common::Fixture {
        clr_scheme: Some(scheme),
        fmt_scheme: Some(FMT.into()),
        ..common::Fixture::default()
    }
    .deck();
    let space = read_part(
        format!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{body}</c:chartSpace>"#
        )
        .as_bytes(),
    )
    .expect("a chart part");
    Held { deck, space }
}

/// A `c:chartSpace` of `body`.
pub fn space(body: &str) -> Held {
    space_under(&[], body)
}

/// A `c:plotArea` of `body`.
pub fn plot(body: &str) -> Held {
    space(&format!(
        "<c:chart><c:plotArea>{body}</c:plotArea></c:chart>"
    ))
}

/// A theme format scheme whose first line style is 9525 EMU wide.
const FMT: &str = r#"<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="25400"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="38100"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>"#;

pub const RED_LINE: &str = concat!(
    r#"<c:spPr><a:ln w="19050"><a:solidFill><a:srgbClr val="FF0000"/>"#,
    r#"</a:solidFill></a:ln></c:spPr>"#
);

/// The width a stated line states.
pub fn width(line: Option<&a::LineProperties>) -> Option<i64> {
    line?.w.map(|w| w.0)
}

/// The `a:srgbClr` a solid colour states.
fn srgb(color: Option<&a::SolidColorFillPropertiesChoiceChoice>) -> Option<Rgb> {
    match color? {
        a::SolidColorFillPropertiesChoiceChoice::SrgbClr(c) => {
            Rgb::from_hex(c.val.as_deref()?).ok()
        }
        _ => None,
    }
}

/// The colour a line's solid fill states.
pub fn line_rgb(line: Option<&a::LineProperties>) -> Option<Rgb> {
    match line?.choice.as_ref()? {
        a::LinePropertiesChoiceChoice::SolidFill(f) => srgb(f.choice.as_ref()),
        _ => None,
    }
}

/// The colour a solid fill states.
pub fn fill_rgb(fill: Option<Fill<'_>>) -> Option<Rgb> {
    match fill? {
        Fill::Solid(f) => srgb(f.choice.as_ref()),
        _ => None,
    }
}

/// The text of the first run of a body's first paragraph.
pub fn first_run(body: Option<&a::TextBody>) -> Option<&str> {
    body?.p.first()?.choice.iter().find_map(|r| match r {
        a::TextParagraphChoiceChoice::R(r) => r.t.as_deref(),
        _ => None,
    })
}
