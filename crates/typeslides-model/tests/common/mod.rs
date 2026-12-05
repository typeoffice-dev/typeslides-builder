//! Decks written as XML parts, shared by the resolver's tests.
#![allow(dead_code)]

use typecore_model::schema::a;
use typeslides_model::deck::{Deck, Layout, Master, Slide};
use typeslides_model::read_part;
use typeslides_model::schema::p;

pub const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

pub fn tree(shapes: &str) -> String {
    tree_with("", shapes)
}

/// A shape tree inside `p:cSld`, after a background.
pub fn tree_with(bg: &str, shapes: &str) -> String {
    format!(
        r#"<p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>"#
    )
}

/// A shape: its `p:nvPr` content (a `p:ph` or nothing), its `p:spPr` content, and its
/// text body, or none.
pub fn sp(id: u32, ph: &str, sp_pr: &str, body: Option<&str>) -> String {
    let body = body.map_or(String::new(), |b| format!("<p:txBody>{b}</p:txBody>"));
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="s{id}"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{sp_pr}</p:spPr>{body}</p:sp>"#
    )
}

/// A text body: `a:bodyPr` content, `a:lstStyle` content, paragraphs.
pub fn body(body_pr: &str, lst: &str, paras: &str) -> String {
    format!("<a:bodyPr {body_pr}/><a:lstStyle>{lst}</a:lstStyle>{paras}")
}

pub const ONE_RUN: &str = "<a:p><a:r><a:t>x</a:t></a:r></a:p>";

#[derive(Default)]
pub struct Fixture {
    pub master: String,
    pub tx_styles: String,
    pub layout: String,
    pub slide: String,
    pub default_text_style: Option<String>,
    pub theme_fonts: Option<String>,
    /// `a:fmtScheme`'s content, for style references.
    pub fmt_scheme: Option<String>,
    /// `a:clrScheme`'s content, for scheme colours.
    pub clr_scheme: Option<String>,
    /// A `p:bg` for the master, the layout and the slide.
    pub master_bg: String,
    pub layout_bg: String,
    pub slide_bg: String,
    /// Attributes on `p:sldLayout` and `p:sld` (`showMasterSp="0"`).
    pub layout_attrs: String,
    pub slide_attrs: String,
    /// What follows `p:cSld` in the layout and the slide (`p:clrMapOvr`).
    pub layout_after: String,
    pub slide_after: String,
}

pub const THEME_FONTS: &str = r#"<a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Hang" typeface="Malgun Gothic"/><a:font script="Viet" typeface="Times New Roman"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Hang" typeface="Malgun Gothic"/><a:font script="Viet" typeface="Times New Roman"/></a:minorFont>"#;

impl Fixture {
    pub fn deck(&self) -> Deck {
        let master: p::SlideMaster = read_part(
            format!(
                r#"<p:sldMaster {NS}>{}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:txStyles>{}</p:txStyles></p:sldMaster>"#,
                tree_with(&self.master_bg, &self.master),
                self.tx_styles
            )
            .as_bytes(),
        )
        .unwrap();
        let layout: p::SlideLayout = read_part(
            format!(
                "<p:sldLayout {NS} {}>{}{}</p:sldLayout>",
                self.layout_attrs,
                tree_with(&self.layout_bg, &self.layout),
                self.layout_after
            )
            .as_bytes(),
        )
        .unwrap();
        let slide: p::Slide = read_part(
            format!(
                "<p:sld {NS} {}>{}{}</p:sld>",
                self.slide_attrs,
                tree_with(&self.slide_bg, &self.slide),
                self.slide_after
            )
            .as_bytes(),
        )
        .unwrap();
        let presentation: p::Presentation = read_part(
            format!(
                "<p:presentation {NS}>{}</p:presentation>",
                self.default_text_style
                    .as_deref()
                    .map_or(String::new(), |d| format!(
                        "<p:defaultTextStyle>{d}</p:defaultTextStyle>"
                    ))
            )
            .as_bytes(),
        )
        .unwrap();
        let fonts = self.theme_fonts.as_deref().unwrap_or(THEME_FONTS);
        let theme: a::OfficeStyleSheet = read_part(
            format!(
                r#"<a:theme {NS} name="t"><a:themeElements>{clr}<a:fontScheme name="f">{fonts}</a:fontScheme>{fmt}</a:themeElements></a:theme>"#,
                clr = self
                    .clr_scheme
                    .as_deref()
                    .map_or(String::new(), |c| format!(r#"<a:clrScheme name="c">{c}</a:clrScheme>"#)),
                fmt = self
                    .fmt_scheme
                    .as_deref()
                    .map_or(String::new(), |f| format!(r#"<a:fmtScheme name="f">{f}</a:fmtScheme>"#))
            )
            .as_bytes(),
        )
        .unwrap();
        Deck {
            presentation,
            masters: vec![Master {
                key: "m".into(),
                master,
                theme,
                layouts: vec![Layout {
                    key: "l".into(),
                    layout,
                    ..Layout::default()
                }],
                ..Master::default()
            }],
            slides: vec![Slide::shared(Slide {
                key: "s".into(),
                layout: "l".into(),
                slide,
                ..Slide::default()
            })],
            ..Deck::default()
        }
    }
}

/// The shapes of a shape tree, groups entered, in document order.
pub fn shapes_in(group: &p::GroupShape) -> Vec<&p::Shape> {
    let mut out = Vec::new();
    for child in &group.choice {
        match child {
            p::GroupShapeChoiceChoice::Sp(s) => out.push(s.as_ref()),
            p::GroupShapeChoiceChoice::GrpSp(g) => out.extend(shapes_in(g)),
            _ => {}
        }
    }
    out
}

pub fn slide_shapes(deck: &Deck) -> Vec<&p::Shape> {
    shapes_in(
        deck.slides[0]
            .slide
            .c_sld
            .as_deref()
            .unwrap()
            .sp_tree
            .as_deref()
            .unwrap(),
    )
}
