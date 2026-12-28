//! The picture the deck stores of a graphic frame: its `mc:Fallback` picture, or a 3D model's
//! raster, drawn for a frame of content the renderer does not know and for a 3D model whose
//! file cannot be read.

use typecore_model::parts::{Chart, ChartDrawing};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typeslides_model::read_part;

use super::Shown;
use crate::slide::slide_frame_shapes;
use crate::slide::tree::{FRAME_PICTURE, GRAPHIC_FRAME};
use crate::test_support::{Fixture, four_colour_png, pictures};
use crate::{Approximated, NotDrawn, RenderOptions, Rendered, render_slide};

/// A 3D model frame at 96, 96 px, 288 by 192 px, its model named `rIdM`, a relationship the
/// slide lacks, holding `raster` after its transform.
fn model_frame(raster: &str) -> String {
    format!(
        concat!(
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="3D Model 3"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
            r#"<p:xfrm><a:off x="914400" y="914400"/><a:ext cx="2743200" cy="1828800"/></p:xfrm>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2017/model3d">"#,
            r#"<am3d:model3d xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" r:embed="rIdM">"#,
            r#"<am3d:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2743200" cy="1828800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></am3d:spPr>"#,
            r#"<am3d:camera><am3d:pos x="0" y="0" z="68000000"/><am3d:up dx="0" dy="36000000" dz="0"/><am3d:lookAt x="0" y="0" z="0"/><am3d:perspective fov="2700000"/></am3d:camera>"#,
            r#"<am3d:trans><am3d:meterPerModelUnit n="1000000" d="1000000"/><am3d:preTrans dx="0" dy="0" dz="0"/>"#,
            r#"<am3d:scale><am3d:sx n="1000000" d="1000000"/><am3d:sy n="1000000" d="1000000"/><am3d:sz n="1000000" d="1000000"/></am3d:scale>"#,
            r#"<am3d:rot ax="0" ay="0" az="0"/><am3d:postTrans dx="0" dy="0" dz="0"/></am3d:trans>"#,
            r#"{}<am3d:objViewport viewportSz="1828800"/></am3d:model3d></a:graphicData></a:graphic></p:graphicFrame>"#,
        ),
        raster
    )
}

const RASTER: &str = r#"<am3d:raster rName="Office3DRenderer" rVer="16.0.8326"><am3d:blip r:embed="rIdR"/></am3d:raster>"#;

/// `frame` in an `mc:Choice` requiring the 3D model namespace, beside a picture at 0, 0 px,
/// 96 by 96 px, related as `rIdP`, in the `mc:Fallback`.
fn with_fallback(frame: &str) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"<mc:Choice xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" Requires="am3d">{}</mc:Choice>"#,
            r#"<mc:Fallback><p:pic><p:nvPicPr><p:cNvPr id="3" name="3D Model 3"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>"#,
            r#"<p:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>"#,
            r#"<p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></mc:Fallback></mc:AlternateContent>"#,
        ),
        frame
    )
}

fn slide_with(shapes: &str) -> Rendered {
    let image = |id: &str, path: &str| Relationship {
        id: id.to_owned(),
        kind: RelKind::Image,
        target: RelTarget::Asset(path.into()),
    };
    let f = Fixture {
        slide: shapes.to_owned(),
        assets: vec![
            ("media/p.png".into(), four_colour_png()),
            ("media/r.png".into(), four_colour_png()),
        ],
        slide_rels: vec![image("rIdP", "media/p.png"), image("rIdR", "media/r.png")],
        ..Fixture::default()
    };
    render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide")
}

fn approximated(what: &'static str) -> Vec<Approximated> {
    vec![Approximated {
        key: "slide/0".into(),
        what,
    }]
}

/// A graphic frame at 96, 96 px, 288 by 192 px, showing an element no reader knows.
const UNKNOWN_FRAME: &str = concat!(
    r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Thing 3"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
    r#"<p:xfrm><a:off x="914400" y="914400"/><a:ext cx="2743200" cy="1828800"/></p:xfrm>"#,
    r#"<a:graphic><a:graphicData uri="http://typeslides.dev/probe/thing">"#,
    r#"<sgp:thing xmlns:sgp="http://typeslides.dev/probe/thing"/></a:graphicData></a:graphic></p:graphicFrame>"#,
);

#[test]
fn a_3d_model_draws_the_picture_its_fallback_holds_before_its_raster() {
    let drawn = slide_with(&with_fallback(&model_frame(RASTER)));
    let shown = pictures(&drawn.list.items);
    assert_eq!(shown.len(), 1);
    // The fallback's box, 96 px at the origin, not the frame's.
    let dest = shown[0].dest();
    assert!((dest.width - 96.0).abs() < 0.01, "{dest:?}");
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    assert_eq!(
        drawn.approximated,
        approximated(
            "a 3D model whose glTF file cannot be read, drawn from the picture the document stores of it"
        )
    );
}

#[test]
fn a_3d_model_without_a_fallback_draws_its_raster_over_its_frame() {
    let drawn = slide_with(&model_frame(RASTER));
    let shown = pictures(&drawn.list.items);
    assert_eq!(shown.len(), 1);
    let dest = shown[0].dest();
    assert!(
        (dest.width - 288.0).abs() < 0.01 && (dest.height - 192.0).abs() < 0.01,
        "{dest:?}"
    );
    assert_eq!(
        drawn.approximated,
        approximated(
            "a 3D model whose glTF file cannot be read, drawn from the picture the document stores of it"
        )
    );
}

#[test]
fn a_3d_model_that_cannot_be_read_and_has_no_stored_picture_is_not_drawn() {
    let drawn = slide_with(&model_frame(""));
    assert!(pictures(&drawn.list.items).is_empty());
    assert_eq!(
        drawn.not_drawn,
        [NotDrawn {
            key: "slide/0".into(),
            what: "a 3D model that cannot be read and whose document stores no picture of it",
        }]
    );
    assert!(drawn.approximated.is_empty());
}

#[test]
fn a_frame_of_unknown_content_draws_its_fallback_picture() {
    let drawn = slide_with(&with_fallback(UNKNOWN_FRAME));
    assert_eq!(pictures(&drawn.list.items).len(), 1);
    assert_eq!(drawn.approximated, approximated(FRAME_PICTURE));
}

#[test]
fn a_frame_of_unknown_content_with_no_stored_picture_is_not_drawn() {
    let drawn = slide_with(UNKNOWN_FRAME);
    assert!(pictures(&drawn.list.items).is_empty());
    assert_eq!(
        drawn.not_drawn,
        [NotDrawn {
            key: "slide/0".into(),
            what: GRAPHIC_FRAME,
        }]
    );
    assert!(drawn.approximated.is_empty());
}

/// A chart's drawing holding one shape with `words` letters.
fn chart_drawing(words: usize) -> ChartDrawing {
    let xml = format!(
        concat!(
            r#"<c:userShapes xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" "#,
            r#"xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing" "#,
            r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><cdr:relSizeAnchor>"#,
            r#"<cdr:from><cdr:x>0</cdr:x><cdr:y>0</cdr:y></cdr:from><cdr:to><cdr:x>1</cdr:x><cdr:y>1</cdr:y></cdr:to>"#,
            r#"<cdr:sp><cdr:nvSpPr><cdr:cNvPr id="2" name="s"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr/>"#,
            r#"<cdr:txBody><a:bodyPr/><a:p><a:r><a:t>{}</a:t></a:r></a:p></cdr:txBody></cdr:sp>"#,
            r#"</cdr:relSizeAnchor></c:userShapes>"#,
        ),
        "a".repeat(words)
    );
    ChartDrawing {
        drawing: read_part(xml.as_bytes()).expect("a drawing"),
        rels: Vec::new(),
    }
}

/// How many of `frames` frames showing one chart draw its drawing of `words` letters, and how
/// many leave it out.
fn frames_of_one_chart(frames: usize, words: usize) -> (usize, usize) {
    let frame = concat!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Chart 4"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
        r#"<p:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></p:xfrm>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">"#,
        r#"<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId5"/>"#,
        r#"</a:graphicData></a:graphic></p:graphicFrame>"#,
    );
    let mut deck = Fixture {
        slide: frame.repeat(frames),
        slide_rels: vec![Relationship {
            id: "rId5".to_owned(),
            kind: RelKind::Chart,
            target: RelTarget::Chart(0),
        }],
        ..Fixture::default()
    }
    .deck();
    deck.charts.push(
        Chart {
            user_shapes: Some(chart_drawing(words)),
            ..Chart::default()
        }
        .into(),
    );
    let drawings = slide_frame_shapes(&deck, 0).expect("the frames");
    let left_out = |shown: &&(Shown<'_>, _)| matches!(shown.0, Shown::PastSlide);
    let past = drawings.entries.values().filter(left_out).count();
    (drawings.entries.len() - past, past)
}

/// The first frame draws the drawing whatever it holds; each further one draws it over, which
/// counts its bytes.
#[test]
fn a_drawing_many_frames_show_is_converted_while_the_slide_has_bytes_left() {
    assert_eq!(frames_of_one_chart(1, 5 << 20), (1, 0));
    assert_eq!(frames_of_one_chart(100, 100), (100, 0));
    // Three more of a little over a mebibyte stand within four.
    assert_eq!(frames_of_one_chart(10, 1 << 20), (4, 6));
}

/// The picture of a fallback stands for the whole branch, so it is read once however many
/// frames the branch holds.
#[test]
fn a_fallback_is_read_for_the_first_frame_of_its_branch() {
    let deck = Fixture {
        slide: format!("{}{UNKNOWN_FRAME}", with_fallback(&UNKNOWN_FRAME.repeat(3))),
        ..Fixture::default()
    }
    .deck();
    let drawings = slide_frame_shapes(&deck, 0).expect("the frames");
    assert_eq!(drawings.fallbacks.len(), 1);
}
