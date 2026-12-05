//! What paints each run: fills, outlines, highlights, underlines and effects, resolved
//! through the theme and the colour map, one per run of the text body.

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::resolve::ColorError;
use typecore_model::schema::a;
use typecore_text::applied::{RunPaint, TextFill};
use typeslides_model::deck::{Deck, Layout, Master, Slide};
use typeslides_model::read_part;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_text::applied::{shape_text_body, shape_text_paint};

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

const FONTS: &str = r#"<a:fontScheme name="f"><a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme>"#;

const COLORS: &str = concat!(
    r#"<a:clrScheme name="c">"#,
    r#"<a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>"#,
    r#"<a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>"#,
    r#"<a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>"#,
    r#"<a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2>"#,
    r#"<a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4>"#,
    r#"<a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6>"#,
    r#"<a:hlink><a:srgbClr val="0563C1"/></a:hlink><a:folHlink><a:srgbClr val="954F72"/></a:folHlink>"#,
    r#"</a:clrScheme>"#,
);

const CLR_MAP: &str = r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#;

const SWAPPED: &str = r#"<p:clrMapOvr><a:overrideClrMapping bg1="dk1" tx1="lt1" bg2="dk2" tx2="lt2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:clrMapOvr>"#;

/// The master's other-text style draws text in `tx1`, as the Office theme's does.
const TX_STYLES: &str = r#"<p:otherStyle><a:lvl1pPr><a:defRPr sz="1800"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill></a:defRPr></a:lvl1pPr></p:otherStyle>"#;

fn tree(shapes: &str) -> String {
    format!(
        r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>"#
    )
}

/// A shape holding `paras`, with `style` after its `p:spPr`.
fn shape(style: &str, paras: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>{style}<p:txBody><a:bodyPr/><a:lstStyle/>{paras}</p:txBody></p:sp>"#
    )
}

fn deck(slide_shape: &str, slide_after: &str) -> Deck {
    let part = |root: &str, inner: String| format!("<{root} {NS}>{inner}</{root}>");
    let master: p::SlideMaster = read_part(
        part(
            "p:sldMaster",
            format!("{}{CLR_MAP}<p:txStyles>{TX_STYLES}</p:txStyles>", tree("")),
        )
        .as_bytes(),
    )
    .unwrap();
    let layout: p::SlideLayout = read_part(part("p:sldLayout", tree("")).as_bytes()).unwrap();
    let slide: p::Slide =
        read_part(part("p:sld", format!("{}{slide_after}", tree(slide_shape))).as_bytes()).unwrap();
    let theme: a::OfficeStyleSheet = read_part(
        format!(
            r#"<a:theme {NS} name="t"><a:themeElements>{COLORS}{FONTS}</a:themeElements></a:theme>"#
        )
        .as_bytes(),
    )
    .unwrap();
    Deck {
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

fn the_shape(deck: &Deck) -> &p::Shape {
    let tree = deck.slides[0].slide.c_sld.as_deref().unwrap();
    match &tree.sp_tree.as_deref().unwrap().choice[0] {
        p::GroupShapeChoiceChoice::Sp(s) => s,
        other => panic!("a shape, got {other:?}"),
    }
}

/// The paint of the first paragraph's runs.
fn first_paragraph(deck: &Deck) -> Result<Vec<RunPaint<'_>>, ColorError> {
    let scope = Scope::slide(deck, 0).unwrap();
    let paint = shape_text_paint(&scope, the_shape(deck))?.expect("a text body");
    Ok(paint.into_iter().next().expect("a paragraph").runs)
}

fn solid(hex: &str) -> TextFill<'static> {
    TextFill::Solid(ResolvedColor::opaque(Rgb::from_hex(hex).unwrap()))
}

fn run(r_pr: &str, text: &str) -> String {
    format!("<a:r><a:rPr {r_pr}</a:rPr><a:t>{text}</a:t></a:r>")
}

#[test]
fn an_inherited_scheme_fill_takes_the_slides_colour_map() {
    let paras = format!("<a:p>{}</a:p>", run(r#"lang="en-US">"#, "x"));
    let plain = deck(&shape("", &paras), "");
    assert_eq!(
        first_paragraph(&plain).unwrap()[0].fill,
        Some(solid("000000"))
    );
    let swapped = deck(&shape("", &paras), SWAPPED);
    assert_eq!(
        first_paragraph(&swapped).unwrap()[0].fill,
        Some(solid("FFFFFF"))
    );
}

#[test]
fn a_font_references_colour_fills_a_run_that_states_none() {
    let style = r#"<p:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="accent2"/></a:fontRef></p:style>"#;
    let paras = format!(
        "<a:p>{}{}</a:p>",
        run(r#"lang="en-US">"#, "x"),
        run(
            r#"lang="en-US"><a:solidFill><a:srgbClr val="112233"/></a:solidFill>"#,
            "y"
        )
    );
    let d = deck(&shape(style, &paras), "");
    let runs = first_paragraph(&d).unwrap();
    assert_eq!(runs[0].fill, Some(solid("ED7D31")));
    assert_eq!(runs[1].fill, Some(solid("112233")));
}

#[test]
fn every_paint_of_a_run_is_resolved() {
    let r_pr = concat!(
        r#"lang="en-US">"#,
        r#"<a:ln w="25400"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln>"#,
        r#"<a:gradFill><a:gsLst><a:gs pos="0"><a:schemeClr val="accent2"/></a:gs><a:gs pos="100000"><a:srgbClr val="00FF00"><a:alpha val="50000"/></a:srgbClr></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>"#,
        r#"<a:effectLst><a:glow rad="63500"><a:schemeClr val="accent6"><a:alpha val="40000"/></a:schemeClr></a:glow><a:outerShdw blurRad="38100" dist="38100" dir="2700000"><a:prstClr val="black"/></a:outerShdw></a:effectLst>"#,
        r#"<a:highlight><a:srgbClr val="FFFF00"/></a:highlight>"#,
        r#"<a:uLn w="9525"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:uLn>"#,
        r#"<a:uFill><a:solidFill><a:schemeClr val="accent4"/></a:solidFill></a:uFill>"#,
    );
    let paras = format!("<a:p>{}</a:p>", run(r_pr, "x"));
    let d = deck(&shape("", &paras), "");
    let runs = first_paragraph(&d).unwrap();
    let paint = &runs[0];

    let Some(TextFill::Gradient { stops, .. }) = &paint.fill else {
        panic!("a gradient fill, got {:?}", paint.fill)
    };
    assert_eq!(stops.len(), 2);
    assert_eq!(stops[0].color.rgb, Rgb::from_hex("ED7D31").unwrap());
    assert_eq!(stops[1].position, 1.0);
    assert!((stops[1].color.alpha - 0.5).abs() < 1e-9);

    let outline = paint.outline.as_ref().expect("an outline");
    assert_eq!(outline.width, 25_400);
    assert_eq!(outline.fill, Some(solid("4472C4")));

    assert_eq!(
        paint.highlight,
        Some(ResolvedColor::opaque(Rgb::from_hex("FFFF00").unwrap()))
    );
    let underline = paint.underline_line.as_ref().expect("an underline line");
    assert_eq!(underline.width, 9_525);
    assert_eq!(underline.fill, Some(solid("FF0000")));
    assert_eq!(paint.underline_fill, Some(solid("FFC000")));

    let effects = paint.effects.expect("effects");
    let glow = effects.glow.expect("a glow");
    assert_eq!(glow.color.rgb, Rgb::from_hex("70AD47").unwrap());
    assert!((glow.color.alpha - 0.4).abs() < 1e-9);
    assert_eq!(glow.effect.rad.map(|r| r.0), Some(63_500));
    let shadow = effects.outer_shadow.expect("a shadow");
    assert_eq!(shadow.color.rgb, Rgb::from_hex("000000").unwrap());
    assert!(effects.inner_shadow.is_none());
}

#[test]
fn an_underline_that_follows_the_text_has_no_paint_of_its_own() {
    let r_pr = r#"lang="en-US" u="sng"><a:uLnTx/><a:uFillTx/>"#;
    let paras = format!("<a:p>{}</a:p>", run(r_pr, "x"));
    let d = deck(&shape("", &paras), "");
    let runs = first_paragraph(&d).unwrap();
    assert!(runs[0].underline_line.is_none());
    assert!(runs[0].underline_fill.is_none());
    assert_eq!(runs[0].fill, Some(solid("000000")));
}

/// An effect container's glow and shadows at its top level paint as a list's do.
#[test]
fn an_effect_containers_glow_and_shadows_are_read() {
    let r_pr = r#"lang="en-US"><a:effectDag><a:innerShdw blurRad="1"><a:srgbClr val="0000FF"/></a:innerShdw><a:glow rad="2"><a:srgbClr val="00FF00"/></a:glow></a:effectDag>"#;
    let paras = format!("<a:p>{}</a:p>", run(r_pr, "x"));
    let d = deck(&shape("", &paras), "");
    let effects = first_paragraph(&d).unwrap()[0].effects.expect("effects");
    assert_eq!(
        effects.glow.unwrap().color.rgb,
        Rgb::from_hex("00FF00").unwrap()
    );
    assert_eq!(
        effects.inner_shadow.unwrap().color.rgb,
        Rgb::from_hex("0000FF").unwrap()
    );
    assert!(effects.outer_shadow.is_none());
}

/// One paint per run the text body holds, line breaks and fields included, and one for
/// each paragraph's end mark.
#[test]
fn the_paint_follows_the_bodys_runs_one_for_one() {
    let paras = concat!(
        r#"<a:p><a:r><a:rPr lang="en-US"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:rPr><a:t>a</a:t></a:r>"#,
        r#"<a:br><a:rPr lang="en-US"><a:solidFill><a:srgbClr val="020202"/></a:solidFill></a:rPr></a:br>"#,
        r#"<a:fld id="{00000000-0000-0000-0000-000000000001}" type="slidenum"><a:rPr lang="en-US"><a:solidFill><a:srgbClr val="030303"/></a:solidFill></a:rPr><a:t>1</a:t></a:fld>"#,
        r#"<a:endParaRPr lang="en-US"><a:solidFill><a:srgbClr val="040404"/></a:solidFill></a:endParaRPr></a:p>"#,
        r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>b</a:t></a:r></a:p>"#,
    );
    let d = deck(&shape("", paras), "");
    let scope = Scope::slide(&d, 0).unwrap();
    let body = shape_text_body(&scope, the_shape(&d)).unwrap().unwrap();
    let paint = shape_text_paint(&scope, the_shape(&d)).unwrap().unwrap();
    assert_eq!(paint.len(), body.paragraphs.len());
    for (p, para) in paint.iter().zip(&body.paragraphs) {
        assert_eq!(p.runs.len(), para.runs.len());
    }
    let fills: Vec<_> = paint[0].runs.iter().map(|r| r.fill.clone()).collect();
    assert_eq!(
        fills,
        vec![
            Some(solid("010101")),
            Some(solid("020202")),
            Some(solid("030303"))
        ]
    );
    assert_eq!(paint[0].end.fill, Some(solid("040404")));
    assert_eq!(paint[1].runs[0].fill, Some(solid("000000")));
}

/// Runs of Hangul, simplified and traditional Han and kana, each in its own language,
/// with the same run properties, are painted alike (CJK equality).
#[test]
fn cjk_runs_with_the_same_properties_paint_alike() {
    let r_pr = |lang: &str| {
        format!(
            r#"lang="{lang}" altLang="en-US"><a:solidFill><a:schemeClr val="accent5"><a:lumMod val="75000"/></a:schemeClr></a:solidFill><a:highlight><a:schemeClr val="accent4"/></a:highlight><a:ea typeface="+mn-ea"/>"#
        )
    };
    let paras = format!(
        "<a:p>{}{}{}{}</a:p>",
        run(&r_pr("ko-KR"), "한"),
        run(&r_pr("zh-CN"), "汉"),
        run(&r_pr("zh-TW"), "漢"),
        run(&r_pr("ja-JP"), "か"),
    );
    let d = deck(&shape("", &paras), "");
    let runs = first_paragraph(&d).unwrap();
    assert_eq!(runs.len(), 4);
    assert!(matches!(runs[0].fill, Some(TextFill::Solid(_))));
    assert!(runs[0].highlight.is_some());
    for r in &runs[1..] {
        assert_eq!(r, &runs[0]);
    }
}

#[test]
fn a_placeholder_colour_in_a_run_is_an_error() {
    let r_pr = r#"lang="en-US"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let paras = format!("<a:p>{}</a:p>", run(r_pr, "x"));
    let d = deck(&shape("", &paras), "");
    assert_eq!(first_paragraph(&d), Err(ColorError::NoPlaceholderColor));
}

/// `a:buClr` is the bullet's own colour, resolved through the colour map;
/// `a:buClrTx` and nothing stated leave the bullet following its text.
#[test]
fn a_bullets_own_colour_is_resolved_and_one_following_the_text_has_none() {
    let paras = concat!(
        r#"<a:p><a:pPr><a:buClr><a:schemeClr val="accent2"/></a:buClr><a:buChar char="&#8226;"/></a:pPr>"#,
        r#"<a:r><a:rPr lang="en-US"/><a:t>x</a:t></a:r></a:p>"#,
        r#"<a:p><a:pPr><a:buClrTx/><a:buChar char="&#8226;"/></a:pPr>"#,
        r#"<a:r><a:rPr lang="en-US"/><a:t>y</a:t></a:r></a:p>"#,
        r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>z</a:t></a:r></a:p>"#,
    );
    let d = deck(&shape("", paras), "");
    let scope = Scope::slide(&d, 0).unwrap();
    let paint = shape_text_paint(&scope, the_shape(&d))
        .unwrap()
        .expect("a text body");
    let bullets: Vec<_> = paint.iter().map(|p| p.bullet).collect();
    assert_eq!(
        bullets,
        vec![
            Some(ResolvedColor::opaque(Rgb::from_hex("ED7D31").unwrap())),
            None,
            None
        ]
    );
}

/// A run linked to `r:id="rId9"` in `fill`, its link stating `ahyp:hlinkClr` where given.
fn linked_run(fill: &str, hlink_clr: Option<&str>) -> String {
    let ext = hlink_clr.map_or(String::new(), |v| {
        format!(
            r#"<a:extLst><a:ext uri="{{A12FA001-AC4F-418D-AE19-62706E023703}}"><ahyp:hlinkClr xmlns:ahyp="http://schemas.microsoft.com/office/drawing/2018/hyperlinkcolor" val="{v}"/></a:ext></a:extLst>"#
        )
    });
    run(
        &format!(r#"lang="en-US">{fill}<a:hlinkClick r:id="rId9">{ext}</a:hlinkClick>"#),
        "link",
    )
}

#[test]
fn a_linked_run_is_drawn_in_the_hyperlink_colour_unless_its_link_keeps_the_text_colour() {
    let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
    let paras = format!(
        "<a:p>{}{}{}{}{}</a:p>",
        linked_run("", None),
        linked_run(red, None),
        linked_run(red, Some("hlink")),
        linked_run(red, Some("tx")),
        linked_run("", Some("tx")),
    );
    let d = deck(&shape("", &paras), "");
    let fills: Vec<_> = first_paragraph(&d)
        .unwrap()
        .into_iter()
        .map(|r| r.fill)
        .collect();
    assert_eq!(
        fills,
        vec![
            Some(solid("0563C1")),
            Some(solid("0563C1")),
            Some(solid("0563C1")),
            Some(solid("FF0000")),
            Some(solid("000000")),
        ]
    );
}
