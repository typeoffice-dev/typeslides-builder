//! The pictures a slide draws, each from the part that states it: every part of a deck relates a
//! picture of its own, all under one id. The theme a page draws in, by the part that overrides it.
//! Measured in PowerPoint 16.114 (`testing/powerpoint-probes/theme-overrides`).

use std::sync::Arc;

use typecore_draw::{Filter, Item, Primitive, Transfer};
use typecore_model::held::Held;
use typecore_model::parts::{Chart, ChartDrawing, Diagram, ThemeOverride};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::{c, cdr, dsp};
use typeslides_model::deck::Deck;

use crate::slide::drawer_tests::text::Fonts;
use crate::table::tests::{everything, frame_at, inline_style, tbl, tc, tc_pr};
use crate::test_support::{Fixture, encoded_png, pixels_of, rect_shape, with_columns, xml};
use crate::{RenderOptions, Rendered, render_slide};
use typecore_render::test_support::drawn::{colour, fills, hex, runs_of};

/// The fill every part states, of the picture it relates as `rIdP`.
const FILL: &str =
    r#"<a:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#;

/// The parts that relate a picture, each picture of one pixel in a shade of its own.
const PARTS: [&str; 11] = [
    "master",
    "theme",
    "layout",
    "layout's override",
    "slide",
    "slide's override",
    "table styles",
    "diagram",
    "chart",
    "chart's override",
    "chart's shapes",
];

/// The relationship of `part` to its picture, which it puts among the files of `deck`.
fn picture(deck: &mut Deck, part: &str) -> Vec<Relationship> {
    let shade = PARTS.iter().position(|name| *name == part);
    let shade = u8::try_from(shade.expect("a part")).expect("a shade");
    let (rgb, eight) = (png::ColorType::Rgb, png::BitDepth::Eight);
    let path = format!("media/{part}.png");
    deck.assets
        .insert(path.clone(), encoded_png(1, 1, rgb, eight, &[shade, 0, 0]));
    vec![Relationship {
        id: "rIdP".into(),
        kind: RelKind::Image,
        target: RelTarget::Asset(path),
    }]
}

/// The parts whose pictures the first slide of `deck` draws, in the order it draws them first.
fn drawn_from(deck: &Deck) -> Vec<&'static str> {
    pictured(&draw(deck, &RenderOptions::default()))
}

/// The parts whose pictures `drawn` holds, in the order it drew them first.
fn pictured(drawn: &Rendered) -> Vec<&'static str> {
    let images = drawn.list.images().iter();
    images
        .map(|image| PARTS[usize::from(pixels_of(image)[0][0])])
        .collect()
}

fn draw(deck: &Deck, options: &RenderOptions<'_>) -> Rendered {
    render_slide(deck, 0, options).expect("a slide")
}

/// The fills the first slide of `deck` draws over its background, as `RRGGBB`.
fn filled(deck: &Deck) -> Vec<String> {
    let drawn = draw(deck, &RenderOptions::default());
    let [_, over @ ..] = &fills(&drawn.list.items)[..] else {
        panic!("a background");
    };
    over.iter().map(hex).collect()
}

/// The deck of `fixture`, each of its parts relating its picture.
fn related(fixture: &Fixture) -> Deck {
    let mut deck = fixture.deck();
    let [master, theme, layout, slide, styles] =
        ["master", "theme", "layout", "slide", "table styles"].map(|part| picture(&mut deck, part));
    deck.masters[0].rels = master;
    deck.masters[0].theme_rels = theme;
    deck.masters[0].layouts[0].rels = layout;
    Arc::make_mut(&mut deck.slides[0]).rels.extend(slide);
    deck.table_styles_rels = styles;
    deck
}

/// The theme override of `part` that states `schemes`, with the picture of `part`.
fn overriding(deck: &mut Deck, part: &str, schemes: &str) -> Option<ThemeOverride> {
    Some(ThemeOverride {
        styles: xml(&format!("<a:themeOverride>{schemes}</a:themeOverride>")),
        rels: picture(deck, part),
    })
}

/// A format scheme whose third fill is `third`.
fn formats(third: &str) -> String {
    let plain = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let line = format!("<a:ln>{plain}</a:ln>");
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!(
        "<a:fillStyleLst>{plain}{plain}{third}</a:fillStyleLst><a:lnStyleLst>{}</a:lnStyleLst><a:effectStyleLst>{}</a:effectStyleLst><a:bgFillStyleLst>{plain}{plain}{third}</a:bgFillStyleLst>",
        line.repeat(3),
        effect.repeat(3)
    )
}

/// A colour scheme that gives the first accent `accent`.
fn colors(accent: &str) -> String {
    let named = |name: &str, hex: &str| format!(r#"<a:{name}><a:srgbClr val="{hex}"/></a:{name}>"#);
    let others = [
        "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink",
    ];
    format!(
        r#"<a:clrScheme name="o">{}{}{}</a:clrScheme>"#,
        ["dk1", "lt1", "dk2", "lt2"]
            .map(|name| named(name, "808080"))
            .concat(),
        named("accent1", accent),
        others.map(|name| named(name, "808080")).concat()
    )
}

/// `shape` with a style that takes the theme's third fill in the first accent.
fn third_fill(shape: &str) -> String {
    let style = r#"<p:style><a:lnRef idx="0"/><a:fillRef idx="3"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"/><a:fontRef idx="minor"/></p:style></p:sp>"#;
    shape.replace("</p:sp>", style)
}

#[test]
fn an_inherited_fill_is_the_picture_of_the_part_that_states_it() {
    let place = (40, 40, 100, 50);
    let holds = |fill: &str| rect_shape(2, place, r#"<p:ph type="body" idx="1"/>"#, fill);
    let of = |master: &str, layout: &str, slide: &str| {
        drawn_from(&related(&Fixture {
            master: holds(master),
            layout: holds(layout),
            slide: holds(slide),
            ..Fixture::default()
        }))
    };
    assert_eq!(of(FILL, "", ""), ["master"]);
    assert_eq!(of(FILL, FILL, ""), ["layout"]);
    assert_eq!(of(FILL, FILL, FILL), ["slide"]);
}

/// The picture in the letters of a placeholder, stated in the list styles of the placeholders it
/// inherits from or in its own run.
#[test]
fn an_inherited_fill_of_words_is_the_picture_of_the_part_that_states_it() {
    let holds = |style: &str, run: &str| {
        let body = format!(
            r#"<p:txBody><a:bodyPr/><a:lstStyle><a:lvl1pPr><a:defRPr>{style}</a:defRPr></a:lvl1pPr></a:lstStyle><a:p><a:r><a:rPr lang="en-US" sz="4000">{run}<a:latin typeface="Calibri"/></a:rPr><a:t>words</a:t></a:r></a:p></p:txBody></p:sp>"#
        );
        rect_shape(2, (40, 40, 400, 100), r#"<p:ph type="body" idx="1"/>"#, "")
            .replace("</p:sp>", &body)
    };
    let fonts = Fonts::new();
    let of = |master: &str, layout: &str, run: &str| {
        let deck = related(&Fixture {
            master: holds(master, ""),
            layout: holds(layout, ""),
            slide: holds("", run),
            ..Fixture::default()
        });
        pictured(&draw(&deck, &fonts.options()))
    };
    assert_eq!(of(FILL, "", ""), ["master"]);
    assert_eq!(of(FILL, FILL, ""), ["layout"]);
    assert_eq!(of(FILL, FILL, FILL), ["slide"]);
}

#[test]
fn an_inherited_effect_is_the_picture_of_the_part_that_states_it() {
    let overlay = format!(
        r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst><a:fillOverlay blend="mult">{FILL}</a:fillOverlay></a:effectLst>"#
    );
    let holds = |rest: &str| {
        let place = (40, 40, 100, 50);
        rect_shape(2, place, r#"<p:ph type="body" idx="1"/>"#, rest)
    };
    let of = |layout: &str, slide: &str| {
        drawn_from(&related(&Fixture {
            layout: holds(layout),
            slide: holds(slide),
            ..Fixture::default()
        }))
    };
    assert_eq!(of(&overlay, ""), ["layout"]);
    assert_eq!(of(&overlay, &overlay), ["slide"]);
}

#[test]
fn a_format_of_the_theme_is_the_picture_of_the_part_that_states_the_formats() {
    let fixture = Fixture {
        slide: third_fill(&rect_shape(2, (40, 40, 100, 50), "", "")),
        fmt_scheme: Some(formats(FILL)),
        ..Fixture::default()
    };
    let mut deck = related(&fixture);
    assert_eq!(drawn_from(&deck), ["theme"]);

    let stated = format!(r#"<a:fmtScheme name="o">{}</a:fmtScheme>"#, formats(FILL));
    let of_layout = overriding(&mut deck, "layout's override", &stated);
    deck.masters[0].layouts[0].theme_override = of_layout;
    assert_eq!(drawn_from(&deck), ["layout's override"]);

    // An override of the colours alone leaves the formats, with their pictures, where they are.
    let of_slide = overriding(&mut deck, "slide's override", &colors("112233"));
    Arc::make_mut(&mut deck.slides[0]).theme_override = of_slide;
    assert_eq!(drawn_from(&deck), ["layout's override"]);

    let of_slide = overriding(&mut deck, "slide's override", &stated);
    Arc::make_mut(&mut deck.slides[0]).theme_override = of_slide;
    assert_eq!(drawn_from(&deck), ["slide's override"]);
}

#[test]
fn a_background_that_takes_a_format_of_the_theme_is_its_picture() {
    let fixture = Fixture {
        master_bg: r#"<p:bg><p:bgRef idx="1003"><a:schemeClr val="bg1"/></p:bgRef></p:bg>"#.into(),
        fmt_scheme: Some(formats(FILL)),
        ..Fixture::default()
    };
    assert_eq!(drawn_from(&related(&fixture)), ["theme"]);
}

/// The colour a style reference gives reaches the effects of the format's picture.
#[test]
fn a_formats_duotone_takes_the_colour_of_the_reference() {
    let duotone = r#"<a:blip r:embed="rIdP"><a:duotone><a:prstClr val="black"/><a:schemeClr val="phClr"/></a:duotone></a:blip>"#;
    let fill = FILL.replace(r#"<a:blip r:embed="rIdP"/>"#, duotone);
    let mut deck = Fixture {
        slide: third_fill(&rect_shape(2, (40, 40, 100, 50), "", "")),
        fmt_scheme: Some(formats(&fill)),
        ..Fixture::default()
    }
    .deck();
    deck.masters[0].theme_rels = picture(&mut deck, "theme");
    let drawn = draw(&deck, &RenderOptions::default());
    let ramps: Vec<_> = everything(&drawn)
        .into_iter()
        .filter_map(|(_, item)| match item {
            Item::Group(group) => group.filter.as_deref(),
            _ => None,
        })
        .flat_map(Filter::primitives)
        .filter_map(|primitive| match primitive {
            Primitive::ComponentTransfer { r, g, b, .. } => Some([r, g, b].map(Clone::clone)),
            _ => None,
        })
        .collect();
    // From black to the first accent, 4472C4.
    let ramp = [0.267, 0.447, 0.769].map(|to| Transfer::Table(vec![0.0, to]));
    assert_eq!(ramps, [ramp]);
}

/// The shapes of a layout and of a master are drawn in the colours and the formats of the slide
/// that shows them.
#[test]
fn shapes_of_the_layout_and_the_master_are_drawn_in_the_slides_theme() {
    let accent = r#"<a:solidFill><a:schemeClr val="accent1"/></a:solidFill>"#;
    let shape = |x: i64, fill: &str| rect_shape(2, (x, 40, 50, 50), "", fill);
    let of = |schemes: &str, shape: &dyn Fn(i64) -> String| {
        let mut deck = related(&Fixture {
            master: shape(40),
            layout: shape(140),
            fmt_scheme: Some(formats(FILL)),
            ..Fixture::default()
        });
        let of_slide = overriding(&mut deck, "slide's override", schemes);
        Arc::make_mut(&mut deck.slides[0]).theme_override = of_slide;
        deck
    };
    let recolored = of(&colors("112233"), &|x| shape(x, accent));
    assert_eq!(filled(&recolored), ["112233"; 2]);

    let formatted = format!(r#"<a:fmtScheme name="o">{}</a:fmtScheme>"#, formats(FILL));
    let formatted = of(&formatted, &|x| third_fill(&shape(x, "")));
    assert_eq!(drawn_from(&formatted), ["slide's override"]);
}

/// A table of two cells, 100 by 40 px each, whose `a:tblPr` holds `pr` and whose cells are `cell`.
fn table(pr: &str, cell: &str) -> String {
    let cells = vec![tc("", cell), tc("", cell)];
    frame_at((40, 40), &tbl(pr, &[100, 100], &[(40, cells)]))
}

/// A part of a table style whose cells take `fill`.
fn whole_table(fill: &str) -> String {
    format!("<a:wholeTbl><a:tcStyle>{fill}</a:tcStyle></a:wholeTbl>")
}

#[test]
fn a_cells_fill_is_the_picture_of_the_part_that_holds_its_style() {
    const ID: &str = "{11111111-2222-3333-4444-555555555555}";
    let of = |pr: &str, cell: &str, listed: &str| {
        let mut deck = related(&Fixture {
            slide: table(pr, cell),
            fmt_scheme: Some(formats(FILL)),
            ..Fixture::default()
        });
        deck.table_styles = Some(xml(&format!(
            r#"<a:tblStyleLst def="{ID}"><a:tblStyle styleId="{ID}" styleName="Listed">{listed}</a:tblStyle></a:tblStyleLst>"#
        )));
        drawn_from(&deck)
    };
    let listed = format!("><a:tableStyleId>{ID}</a:tableStyleId>");
    let filled = whole_table(&format!("<a:fill>{FILL}</a:fill>"));
    let background = format!("<a:tblBg><a:fill>{FILL}</a:fill></a:tblBg>");
    let reference = r#"<a:fillRef idx="3"><a:schemeClr val="accent1"/></a:fillRef>"#;
    assert_eq!(of(&listed, "", &filled), ["table styles"]);
    assert_eq!(of(&listed, "", &background), ["table styles"]);
    assert_eq!(of(&listed, "", &whole_table(reference)), ["theme"]);
    // A style a table holds itself, and a fill of a cell's own, are the slide's.
    let own = format!(">{}", inline_style(&filled));
    assert_eq!(of(&own, "", ""), ["slide"]);
    assert_eq!(of(&listed, &tc_pr(FILL), ""), ["slide"]);
}

/// PowerPoint drew the pictures the drawing part of a SmartArt relates
/// (`testing/corpus/decks/zenodo/3942767-Interaksi-Verbal.pptx`, slides 2, 3, 5 and 8).
#[test]
fn a_diagrams_shapes_are_filled_with_the_pictures_of_its_drawing() {
    let frame = concat!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Diagram 4"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
        r#"<p:xfrm><a:off x="914400" y="914400"/><a:ext cx="4000500" cy="1524000"/></p:xfrm>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram">"#,
        r#"<dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" r:dm="rIdD" r:lo="" r:qs="" r:cs=""/>"#,
        r#"</a:graphicData></a:graphic></p:graphicFrame>"#,
    );
    let drawing = format!(
        r#"<dsp:drawing xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram"><dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/><dsp:sp modelId="{{1}}"><dsp:nvSpPr><dsp:cNvPr id="5" name="Node"/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="1524000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{FILL}</dsp:spPr></dsp:sp></dsp:spTree></dsp:drawing>"#
    );
    let mut deck = related(&Fixture {
        slide: frame.to_owned(),
        slide_rels: vec![Relationship {
            id: "rIdD".into(),
            kind: RelKind::DiagramData,
            target: RelTarget::Diagram(0),
        }],
        ..Fixture::default()
    });
    let diagram = Diagram {
        drawing: Some(xml::<dsp::Drawing>(&drawing)),
        drawing_rels: picture(&mut deck, "diagram"),
        ..Diagram::default()
    };
    deck.diagrams.push(diagram.into());
    assert_eq!(drawn_from(&deck), ["diagram"]);
}

/// A slide with a chart of one column that states no fill, as `change` leaves the chart.
fn with_chart(shapes: Option<ChartDrawing>, change: impl FnOnce(&mut Deck, &mut Chart)) -> Deck {
    let mut deck = with_columns(1, shapes, Vec::new());
    let mut chart = (*deck.charts[0]).clone();
    change(&mut deck, &mut chart);
    deck.charts[0] = Held::new(chart);
    deck
}

/// PowerPoint drew a chart in its own theme override: what the chart states no colour for in the
/// accents of the override, and its style's formats with the override's pictures.
#[test]
fn a_chart_is_drawn_in_its_theme_override() {
    assert_eq!(filled(&with_chart(None, |_, _| ())), ["4472C4"]);
    let recolored = with_chart(None, |deck, chart| {
        chart.theme_override = overriding(deck, "chart's override", &colors("112233"));
    });
    assert_eq!(filled(&recolored), ["112233"]);

    // Style 26 fills a series with the theme's third fill.
    let styled = |overrides: bool| {
        with_chart(None, |deck, chart| {
            let style = r#"<c:style xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" val="26"/>"#;
            chart.chart.choice = Some(c::ChartSpaceChoiceChoice::Style2(Box::new(xml(style))));
            deck.masters[0].theme_rels = picture(deck, "theme");
            let elements = deck.masters[0].theme.theme_elements.as_deref_mut();
            let formats = format!(r#"<a:fmtScheme name="f">{}</a:fmtScheme>"#, formats(FILL));
            elements.expect("a theme").fmt_scheme = Some(Box::new(xml(&formats)));
            if overrides {
                chart.theme_override = overriding(deck, "chart's override", &formats);
            }
        })
    };
    assert_eq!(drawn_from(&styled(false)), ["theme"]);
    assert_eq!(drawn_from(&styled(true)), ["chart's override"]);
}

/// The fill of a chart is found where the chart is, and that of a shape on it where the chart's
/// shapes are. Such a shape is filled from the slide's theme, and PowerPoint wrote its words in the
/// chart's override.
#[test]
fn a_shape_on_a_chart_writes_its_words_in_the_charts_override() {
    let accent = r#"<a:solidFill><a:schemeClr val="accent1"/></a:solidFill>"#;
    let shapes = |fill: &str| -> cdr::Drawing {
        xml(&format!(
            r#"<c:userShapes xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing"><cdr:relSizeAnchor><cdr:from><cdr:x>0</cdr:x><cdr:y>0</cdr:y></cdr:from><cdr:to><cdr:x>0.5</cdr:x><cdr:y>0.5</cdr:y></cdr:to><cdr:sp macro="" textlink=""><cdr:nvSpPr><cdr:cNvPr id="2" name="s"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}</cdr:spPr><cdr:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1800">{accent}<a:latin typeface="Calibri"/></a:rPr><a:t>words</a:t></a:r></a:p></cdr:txBody></cdr:sp></cdr:relSizeAnchor></c:userShapes>"#
        ))
    };
    let of = |fill: &str| {
        let drawing = ChartDrawing {
            drawing: shapes(fill),
            rels: Vec::new(),
        };
        with_chart(Some(drawing), |deck, chart| {
            chart.theme_override = overriding(deck, "chart's override", &colors("112233"));
            chart.rels = picture(deck, "chart");
            let frame =
                r#"<c:spPr xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart">"#;
            chart.chart.sp_pr = Some(Box::new(xml(&format!("{frame}{FILL}</c:spPr>"))));
            let rels = picture(deck, "chart's shapes");
            chart.user_shapes.as_mut().expect("the shapes").rels = rels;
        })
    };
    assert_eq!(drawn_from(&of(FILL)), ["chart", "chart's shapes"]);

    let fonts = Fonts::new();
    let drawn = draw(&of(accent), &fonts.options());
    let painted: Vec<String> = fills(&drawn.list.items).iter().map(hex).collect();
    assert!(painted.contains(&"4472C4".to_owned()), "{painted:?}");
    let words = runs_of(&drawn.list.items, "words");
    let colours: Vec<_> = words.iter().map(|run| run.fill).collect();
    assert_eq!(colours, [Some(colour("112233"))]);
}
