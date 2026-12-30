//! A diagram drawn from its drawing in its frame on a slide.

use typecore_draw::{EdgeMode, Item};
use typecore_model::parts::Diagram;
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::dsp;
use typeslides_model::deck::Deck;
use typeslides_model::read_part;

use crate::slide::drawer_tests::text::Fonts;
use crate::test_support::{Fixture, xml};
use crate::{NotDrawn, RenderOptions, Rendered, render_slide};
use typecore_render::test_support::drawn::{filled, runs};

/// A graphic frame at 96, 96 px, 420 by 160 px, showing the diagram whose data part its
/// slide relates as `rId5`.
pub(super) const FRAME: &str = concat!(
    r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Diagram 4"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
    r#"<p:xfrm><a:off x="914400" y="914400"/><a:ext cx="4000500" cy="1524000"/></p:xfrm>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram">"#,
    r#"<dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:dm="rId5" r:lo="rId6" r:qs="rId7" r:cs="rId8"/>"#,
    r#"</a:graphicData></a:graphic></p:graphicFrame>"#,
);

/// A drawing of one blue rounded rectangle 200 px wide whose text stands on a rectangle
/// beside it (`content-parts.pptx`'s drawing).
pub(super) const DRAWING: &str = concat!(
    r#"<dsp:drawing xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
    r#"<dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/>"#,
    r#"<dsp:sp modelId="{1}"><dsp:nvSpPr><dsp:cNvPr id="5" name="Node"/><dsp:cNvSpPr/></dsp:nvSpPr>"#,
    r#"<dsp:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="1524000"/></a:xfrm>"#,
    r#"<a:prstGeom prst="roundRect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></dsp:spPr>"#,
    r#"<dsp:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1400"/><a:t>Text rectangle</a:t></a:r></a:p></dsp:txBody>"#,
    r#"<dsp:txXfrm><a:off x="2095500" y="381000"/><a:ext cx="1905000" cy="762000"/></dsp:txXfrm></dsp:sp>"#,
    r#"</dsp:spTree></dsp:drawing>"#,
);

pub(super) fn slide_with(drawing: Option<&str>, options: &RenderOptions<'_>) -> Rendered {
    render_slide(&deck_with(drawing), 0, options).expect("a slide")
}

/// A deck of one slide whose frame shows a diagram drawn as `drawing`.
fn deck_with(drawing: Option<&str>) -> Deck {
    let f = Fixture {
        slide: FRAME.to_owned(),
        slide_rels: vec![Relationship {
            id: "rId5".to_owned(),
            kind: RelKind::DiagramData,
            target: RelTarget::Diagram(0),
        }],
        ..Fixture::default()
    };
    let mut deck = f.deck();
    deck.diagrams.push(
        Diagram {
            drawing: drawing
                .map(|xml| read_part::<dsp::Drawing>(xml.as_bytes()).expect("a drawing")),
            ..Diagram::default()
        }
        .into(),
    );
    deck
}

#[test]
fn a_diagram_draws_its_drawing_in_its_frame() {
    let drawn = slide_with(Some(DRAWING), &RenderOptions::default());
    let nodes = filled(&drawn.list.items, "4472C4");
    assert_eq!(
        nodes.len(),
        1,
        "the node, and nothing filled under its text"
    );
    let node = &nodes[0].bounds;
    assert!(
        (node.x - 96.0).abs() < 0.5 && (node.width - 200.0).abs() < 0.5,
        "{node:?}"
    );
    // The shape's text and the text rectangle's are one body, drawn once.
    assert_eq!(
        drawn.not_drawn,
        [NotDrawn {
            key: "slide/0/1".into(),
            what: "shape text (no fonts given to draw it in)",
        }]
    );
}

#[test]
fn a_diagrams_text_stands_on_its_text_rectangle() {
    let fonts = Fonts::new();
    let drawn = slide_with(Some(DRAWING), &fonts.options());
    let words = runs(&drawn.list.items);
    assert!(!words.is_empty(), "the text is drawn");
    // The text rectangle runs from 96 + 220 px to 96 + 420 px across the frame.
    for run in &words {
        assert!(run.x > 96.0 + 220.0 && run.x < 96.0 + 420.0, "{run:?}");
    }
}

/// The words of a node turn by its shape's turn and that of their rectangle together: those of the
/// three turned quadrants PowerPoint 16.114 writes for a cycle matrix stand upright, and those that
/// state no turn of their own turn with their shape.
#[test]
fn a_diagrams_words_turn_by_their_shape_and_their_rectangle_together() {
    let fonts = Fonts::new();
    for (shape, words, turn) in [
        ("5400000", r#" rot="-5400000""#, 0.0),
        ("10800000", r#" rot="10800000""#, 0.0),
        ("16200000", r#" rot="5400000""#, 0.0),
        ("5400000", "", 90.0),
        ("0", r#" rot="2700000""#, 45.0),
    ] {
        let turned = DRAWING
            .replace(
                r#"<dsp:spPr><a:xfrm>"#,
                &format!(r#"<dsp:spPr><a:xfrm rot="{shape}">"#),
            )
            .replace("<dsp:txXfrm>", &format!("<dsp:txXfrm{words}>"));
        let drawn = slide_with(Some(&turned), &fonts.options());
        let runs = runs(&drawn.list.items);
        assert!(!runs.is_empty(), "the text is drawn");
        for run in &runs {
            let off = (run.turn - turn).rem_euclid(360.0);
            assert!(off.min(360.0 - off) < 1e-6, "{shape} {words}: {run:?}");
        }
    }
}

/// The words of a node are drawn alike whatever the presentation's default text style and the
/// master's other style state, a Latin word kept whole where both let it break (PowerPoint
/// 16.114, `testing/powerpoint-probes/text-styles`, `diagram`).
#[test]
fn a_diagrams_words_take_no_text_style_of_the_deck() {
    const WORD: &str = "documentation";
    const LOOK: &str = r#"<a:lvl1pPr marL="300000" algn="r" latinLnBrk="1"><a:defRPr b="1" kern="900"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:defRPr></a:lvl1pPr>"#;
    let words = DRAWING.replace("Text rectangle", &[WORD; 12].join(" "));
    let bare = deck_with(Some(&words));
    let mut styled = bare.clone();
    styled.presentation.default_text_style = Some(Box::new(xml(&format!(
        "<p:defaultTextStyle>{LOOK}</p:defaultTextStyle>"
    ))));
    styled.masters[0].master.tx_styles = Some(Box::new(xml(&format!(
        "<p:txStyles><p:otherStyle>{LOOK}</p:otherStyle></p:txStyles>"
    ))));
    let fonts = Fonts::new();
    let drawn = [bare, styled].map(|deck| {
        let slide = render_slide(&deck, 0, &fonts.options()).expect("a slide");
        runs(&slide.list.items)
    });
    let whole = drawn[0]
        .iter()
        .flat_map(|run| run.text.split_whitespace())
        .inspect(|part| assert_eq!(*part, WORD, "{:?}", drawn[0]))
        .count();
    assert_eq!(whole, 12, "{:?}", drawn[0]);
    assert_eq!(format!("{:?}", drawn[0]), format!("{:?}", drawn[1]));
}

#[test]
fn a_diagram_without_its_drawing_is_reported() {
    let drawn = slide_with(None, &RenderOptions::default());
    assert!(filled(&drawn.list.items, "4472C4").is_empty());
    assert_eq!(
        drawn.not_drawn,
        [NotDrawn {
            key: "slide/0".into(),
            what: "a diagram without its drawing",
        }]
    );
}

/// A drawing of one right arrow outlined 2 pt in its own fill's colour, as the process
/// diagram's connecting arrows are.
const ARROW: &str = concat!(
    r#"<dsp:drawing xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
    r#"<dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/>"#,
    r#"<dsp:sp modelId="{2}"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr>"#,
    r#"<dsp:spPr><a:xfrm><a:off x="2322710" y="1023342"/><a:ext cx="580429" cy="696515"/></a:xfrm>"#,
    r#"<a:prstGeom prst="rightArrow"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="B4C7E7"/></a:solidFill>"#,
    r#"<a:ln w="25400"><a:solidFill><a:srgbClr val="B4C7E7"/></a:solidFill></a:ln></dsp:spPr></dsp:sp>"#,
    r#"</dsp:spTree></dsp:drawing>"#,
);

fn stroke_edges(items: &[Item], out: &mut Vec<EdgeMode>) {
    for item in items {
        match item {
            Item::Path(p) if p.stroke.is_some() => out.push(p.edges),
            Item::Group(g) => stroke_edges(&g.items, out),
            _ => {}
        }
    }
}

/// PowerPoint 16.114 draws a diagram's shapes by the outline rule of a slide's own shapes:
/// the process diagram's right arrows have their straight sides crisp, the shaft whole pixels
/// high (`testing/powerpoint-probes/axis-edges`, contexts).
#[test]
fn a_diagrams_shape_outline_is_crisp() {
    let drawn = slide_with(Some(ARROW), &RenderOptions::default());
    let mut edges = Vec::new();
    stroke_edges(&drawn.list.items, &mut edges);
    assert_eq!(edges, [EdgeMode::Crisp]);
}
