//! Model values written as XML for the renderer's tests.

use typecore_draw::{Item, Picture};
use typecore_model::parts::{Chart, ChartDrawing};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::Element;
pub(crate) use typecore_render::test_support::{CLR_SCHEME, encoded_png, pixels_of, png};
use typeslides_model::deck::{Deck, Layout, Master, Slide};
use typeslides_model::read_part;
use typeslides_model::schema::p;

/// The namespaces a fragment's prefixes name.
pub(crate) const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// `fragment` read as `T`, its root element given the namespaces of [`NS`].
pub(crate) fn xml<T: Element>(fragment: &str) -> T {
    let name_end = fragment
        .get(1..)
        .and_then(|rest| rest.find([' ', '>', '/']))
        .map(|i| i + 1)
        .expect("a start tag");
    let declared = format!("{} {NS}{}", &fragment[..name_end], &fragment[name_end..]);
    read_part(declared.as_bytes()).expect("a fragment the schema reads")
}

/// A deck written as XML parts: one master with one layout and one slide,
/// a theme with an Office colour scheme, a 960 by 540 px slide.
#[derive(Default)]
pub(crate) struct Fixture {
    /// The shapes of each part's shape tree.
    pub master: String,
    pub layout: String,
    pub slide: String,
    /// A `p:bg` for the master, the layout and the slide.
    pub master_bg: String,
    pub layout_bg: String,
    pub slide_bg: String,
    /// Attributes on `p:sldLayout` and `p:sld` (`showMasterSp="0"`).
    pub layout_attrs: String,
    pub slide_attrs: String,
    /// `a:fmtScheme`'s content, for style references.
    pub fmt_scheme: Option<String>,
    /// The deck's files by path, with the slide's relationships to them.
    pub assets: Vec<(String, Vec<u8>)>,
    pub slide_rels: Vec<Relationship>,
}

/// A shape tree inside `p:cSld`, after a background.
fn tree_with(bg: &str, shapes: &str) -> String {
    format!(
        r#"<p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>"#
    )
}

/// A rectangle at `x`, `y` of `w` by `h` px with `rest` after its geometry
/// (a fill, a line), and `nv` inside its `p:nvPr`.
pub(crate) fn rect_shape(
    id: u32,
    (x, y, w, h): (i64, i64, i64, i64),
    nv: &str,
    rest: &str,
) -> String {
    let e = 9525;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="s{id}"/><p:cNvSpPr/><p:nvPr>{nv}</p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{rest}</p:spPr></p:sp>"#,
        x * e,
        y * e,
        w * e,
        h * e
    )
}

impl Fixture {
    pub(crate) fn deck(&self) -> Deck {
        let part = |xml: String| xml.into_bytes();
        let master: p::SlideMaster = read_part(&part(format!(
            r#"<p:sldMaster {NS}>{}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:sldMaster>"#,
            tree_with(&self.master_bg, &self.master)
        )))
        .expect("a master");
        let layout: p::SlideLayout = read_part(&part(format!(
            "<p:sldLayout {NS} {}>{}</p:sldLayout>",
            self.layout_attrs,
            tree_with(&self.layout_bg, &self.layout)
        )))
        .expect("a layout");
        let slide: p::Slide = read_part(&part(format!(
            "<p:sld {NS} {}>{}</p:sld>",
            self.slide_attrs,
            tree_with(&self.slide_bg, &self.slide)
        )))
        .expect("a slide");
        let presentation: p::Presentation = read_part(&part(format!(
            r#"<p:presentation {NS}><p:sldSz cx="9144000" cy="5143500"/></p:presentation>"#
        )))
        .expect("a presentation");
        let fmt = self.fmt_scheme.as_deref().map_or(String::new(), |f| {
            format!(r#"<a:fmtScheme name="f">{f}</a:fmtScheme>"#)
        });
        let theme: a::OfficeStyleSheet = read_part(&part(format!(
            r#"<a:theme {NS} name="t"><a:themeElements><a:clrScheme name="c">{CLR_SCHEME}</a:clrScheme><a:fontScheme name="f"><a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme>{fmt}</a:themeElements></a:theme>"#
        )))
        .expect("a theme");
        Deck {
            presentation,
            masters: vec![Master {
                key: "master".into(),
                master,
                theme,
                layouts: vec![Layout {
                    key: "layout".into(),
                    layout,
                    ..Layout::default()
                }],
                ..Master::default()
            }],
            slides: vec![Slide::shared(Slide {
                key: "slide".into(),
                layout: "layout".into(),
                slide,
                rels: self.slide_rels.clone(),
                ..Slide::default()
            })],
            assets: self.assets.iter().cloned().collect(),
            ..Deck::default()
        }
    }
}

/// The deck whose slide holds `slide`, with the picture [`four_colour_png`] draws under `rIdP`.
pub(crate) fn with_picture(slide: String) -> Fixture {
    Fixture {
        slide,
        assets: vec![("media/four.png".into(), four_colour_png())],
        slide_rels: vec![Relationship {
            id: "rIdP".into(),
            kind: RelKind::Image,
            target: RelTarget::Asset("media/four.png".into()),
        }],
        ..Fixture::default()
    }
}

/// A deck whose slide shows a chart of one column for each of `series` series, which state no colour, in
/// a graphic frame of 840 by 600 px at 40, 40 px; `user_shapes` are drawn on it, and `assets` are the
/// deck's files.
pub(crate) fn with_columns(
    series: usize,
    user_shapes: Option<ChartDrawing>,
    assets: Vec<(String, Vec<u8>)>,
) -> Deck {
    let f = Fixture {
        slide: concat!(
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Chart 4"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
            r#"<p:xfrm><a:off x="381000" y="381000"/><a:ext cx="8001000" cy="5715000"/></p:xfrm>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">"#,
            r#"<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId5"/>"#,
            r#"</a:graphicData></a:graphic></p:graphicFrame>"#,
        )
        .to_owned(),
        slide_rels: vec![Relationship {
            id: "rId5".to_owned(),
            kind: RelKind::Chart,
            target: RelTarget::Chart(0),
        }],
        assets,
        ..Fixture::default()
    };
    let columns: String = (0..series)
        .map(|i| {
            format!(
                concat!(
                    r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>"#,
                    r#"<c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numLit></c:val></c:ser>"#,
                ),
                i = i
            )
        })
        .collect();
    let space = format!(
        concat!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:layout/>"#,
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{columns}"#,
            r#"<c:axId val="1"/><c:axId val="2"/></c:barChart></c:plotArea></c:chart></c:chartSpace>"#,
        ),
        columns = columns
    );
    let mut deck = f.deck();
    deck.charts.push(
        Chart {
            chart: read_part(space.as_bytes()).expect("a chart part"),
            user_shapes,
            ..Chart::default()
        }
        .into(),
    );
    deck
}

/// Red, green, blue and white in 2 by 2 pixels, which PowerPoint draws as
/// `#808080`.
pub(crate) fn four_colour_png() -> Vec<u8> {
    encoded_png(
        2,
        2,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255],
    )
}

/// Every picture item under `items`, depth first.
pub(crate) fn pictures(items: &[Item]) -> Vec<&Picture> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Picture(p) => out.push(p),
            Item::Group(g) => out.extend(pictures(&g.items)),
            Item::Warp(w) => out.extend(pictures(&w.source().items)),
            Item::Path(_) | Item::Glyphs(_) => {}
        }
    }
    out
}
