//! SlideGlance 1's tests of where a chart drawing's anchors put their shapes.

use typecore_draw::{EdgeMode, Item};
use typecore_model::parts::{Chart, ChartDrawing};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::cdr;
use typecore_ooxml::value::Emu;
use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::{anchor_box, canvas, emu};
use crate::test_support::Fixture;
use crate::{RenderOptions, Rendered, render_slide};
use typecore_render::test_support::drawn::{near, stroked};

const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// The drawing whose anchors are `anchors`.
fn drawing(anchors: &str) -> cdr::Drawing {
    read_part(format!("<c:userShapes {NS}>{anchors}</c:userShapes>").as_bytes()).expect("a drawing")
}

const FRAME: (i64, i64) = (4_000_000, 2_000_000);

const SHAPE: &str = r#"<cdr:sp><cdr:nvSpPr><cdr:cNvPr id="2" name="s"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr><a:xfrm rot="1800000" flipH="1"><a:off x="12345" y="67890"/><a:ext cx="1" cy="2"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></cdr:spPr></cdr:sp>"#;

fn relative(from: (f64, f64), to: (f64, f64)) -> String {
    format!(
        "<cdr:relSizeAnchor><cdr:from><cdr:x>{}</cdr:x><cdr:y>{}</cdr:y></cdr:from><cdr:to><cdr:x>{}</cdr:x><cdr:y>{}</cdr:y></cdr:to>{SHAPE}</cdr:relSizeAnchor>",
        from.0, from.1, to.0, to.1
    )
}

fn first_box(anchors: &str) -> (Emu, Emu, Emu, Emu) {
    let d = drawing(anchors);
    anchor_box(&d.choice[0], FRAME)
}

#[test]
fn a_relative_anchor_is_read_as_fractions_of_the_frame() {
    assert_eq!(
        first_box(&relative((0.25, 0.5), (0.75, 1.0))),
        (
            Emu(1_000_000),
            Emu(1_000_000),
            Emu(2_000_000),
            Emu(1_000_000)
        )
    );
}

/// What an editor that dragged a handle past the opposite corner leaves behind.
#[test]
fn a_relative_anchor_whose_corners_are_swapped_keeps_its_rectangle() {
    assert_eq!(
        first_box(&relative((0.75, 1.0), (0.25, 0.5))),
        (
            Emu(1_000_000),
            Emu(1_000_000),
            Emu(2_000_000),
            Emu(1_000_000)
        )
    );
}

#[test]
fn an_absolute_anchor_keeps_its_extent_in_emu() {
    let anchor = format!(
        r#"<cdr:absSizeAnchor><cdr:from><cdr:x>0.5</cdr:x><cdr:y>0.25</cdr:y></cdr:from><cdr:ext cx="914400" cy="457200"/>{SHAPE}</cdr:absSizeAnchor>"#
    );
    assert_eq!(
        first_box(&anchor),
        (Emu(2_000_000), Emu(500_000), Emu(914_400), Emu(457_200))
    );
}

#[test]
fn a_coordinate_that_is_not_finite_places_nothing() {
    assert_eq!(emu(f64::NAN), Emu(0));
    assert_eq!(emu(f64::INFINITY), Emu(0));
}

/// The anchor states a box and says nothing about turning or flipping, so the shape keeps
/// its own.
#[test]
fn placing_a_shape_keeps_its_rotation_and_flips() {
    let placed = canvas(&drawing(&relative((0.0, 0.0), (0.5, 0.5))), FRAME);
    let Some(p::GroupShapeChoiceChoice::Sp(shape)) = placed.choice.first() else {
        panic!("a shape places as a shape");
    };
    let xfrm = shape
        .sp_pr
        .as_deref()
        .and_then(|s| s.xfrm.as_deref())
        .expect("a transform");
    let off = xfrm.off.as_deref().expect("an offset");
    let ext = xfrm.ext.as_deref().expect("an extent");
    assert_eq!((off.x, off.y), (Some(Emu(0)), Some(Emu(0))));
    assert_eq!(
        (ext.cx, ext.cy),
        (Some(Emu(2_000_000)), Some(Emu(1_000_000)))
    );
    assert_eq!(xfrm.rot.map(|r| r.0), Some(1_800_000));
    assert_eq!((xfrm.flip_h, xfrm.flip_v), (Some(true), None));
}

/// A slide whose graphic frame, 840 by 600 px at 40, 40 px, shows a chart whose user shapes
/// are `anchors`.
fn slide_with_user_shapes(anchors: &str) -> Rendered {
    slide_with_drawing(anchors, Vec::new(), Vec::new())
}

/// [`slide_with_user_shapes`] with the drawing's relationships `rels` and the deck's files
/// `assets`.
fn slide_with_drawing(
    anchors: &str,
    rels: Vec<Relationship>,
    assets: Vec<(String, Vec<u8>)>,
) -> Rendered {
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
    let mut deck = f.deck();
    deck.charts.push(Chart {
        chart: read_part(
            concat!(
                r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:layout/>"#,
                r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:order val="0"/>"#,
                r#"<c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numLit></c:val></c:ser>"#,
                r#"<c:axId val="1"/><c:axId val="2"/></c:barChart></c:plotArea></c:chart></c:chartSpace>"#,
            )
            .as_bytes(),
        )
        .expect("a chart part"),
        user_shapes: Some(ChartDrawing {
            drawing: drawing(anchors),
            rels,
        }),
        ..Chart::default()
    }.into());
    render_slide(&deck, 0, &RenderOptions::default()).expect("a slide")
}

fn stroke_edges(items: &[Item], out: &mut Vec<EdgeMode>) {
    for item in items {
        match item {
            Item::Path(p) if p.stroke.is_some() => out.push(p.edges),
            Item::Group(g) => stroke_edges(&g.items, out),
            _ => {}
        }
    }
}

/// PowerPoint 16.114 moves a user shape's connector whole onto the pixel grid and rounds its
/// width as it does a slide's connector, and draws a user shape's outline crisp as it does a
/// slide shape's (`testing/powerpoint-probes/axis-edges`, contexts).
#[test]
fn a_user_shape_line_is_drawn_by_the_slide_rules() {
    let connector = r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.1</cdr:x><cdr:y>0.7</cdr:y></cdr:from><cdr:to><cdr:x>0.9</cdr:x><cdr:y>0.75</cdr:y></cdr:to><cdr:cxnSp macro=""><cdr:nvCxnSpPr><cdr:cNvPr id="4" name="Trend"/><cdr:cNvCxnSpPr/></cdr:nvCxnSpPr><cdr:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></a:xfrm><a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom><a:ln w="28575"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill><a:prstDash val="dash"/></a:ln></cdr:spPr></cdr:cxnSp></cdr:relSizeAnchor>"#;
    let ellipse = r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.6</cdr:x><cdr:y>0.1</cdr:y></cdr:from><cdr:to><cdr:x>0.8</cdr:x><cdr:y>0.3</cdr:y></cdr:to><cdr:sp macro="" textlink=""><cdr:nvSpPr><cdr:cNvPr id="3" name="Badge"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></a:xfrm><a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="25400"><a:solidFill><a:srgbClr val="ED7D31"/></a:solidFill></a:ln></cdr:spPr></cdr:sp></cdr:relSizeAnchor>"#;
    let drawn = slide_with_user_shapes(&format!("{connector}{ellipse}"));
    let mut edges = Vec::new();
    stroke_edges(&drawn.list.items, &mut edges);
    // The user shapes go over the chart's own lines, the connector then the ellipse.
    assert_eq!(
        edges[edges.len() - 2..],
        [EdgeMode::Anchored, EdgeMode::Crisp]
    );
}

const INKML: &str = r##"<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.1" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions><inkml:trace brushRef="#br0">0 0, 1000 500</inkml:trace></inkml:ink>"##;

/// PowerPoint 16.114 drew a chart drawing's ink content part stretched onto its anchor's
/// box, its first trace along the box's top edge (TypeCORE's `testing/powerpoint-probes/undrawn-parts`,
/// `same-cdr-ink`).
#[test]
fn a_chart_drawing_content_part_draws_its_ink_in_its_anchor() {
    let anchor = concat!(
        r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.1</cdr:x><cdr:y>0.05</cdr:y></cdr:from><cdr:to><cdr:x>0.5</cdr:x><cdr:y>0.45</cdr:y></cdr:to>"#,
        r#"<cdr14:contentPart xmlns:cdr14="http://schemas.microsoft.com/office/drawing/2010/chartDrawing" "#,
        r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rIdI">"#,
        r#"<cdr14:nvContentPartPr><cdr14:cNvPr id="3" name="Ink 3"/><cdr14:cNvContentPartPr/></cdr14:nvContentPartPr>"#,
        r#"<cdr14:nvPr macro=""/><cdr14:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></cdr14:xfrm></cdr14:contentPart>"#,
        r#"</cdr:relSizeAnchor>"#,
    );
    let drawn = slide_with_drawing(
        anchor,
        vec![Relationship {
            id: "rIdI".into(),
            kind: RelKind::Ink,
            target: RelTarget::Asset("ink/ink1.xml".into()),
        }],
        vec![("ink/ink1.xml".into(), INKML.as_bytes().to_vec())],
    );
    let strokes = stroked(&drawn.list.items, "FF0000");
    assert_eq!(strokes.len(), 1, "the ink's one trace");
    let b = strokes[0].bounds;
    let want = (40.0 + 84.0, 40.0 + 30.0, 336.0, 240.0);
    assert!(
        near(b.x, want.0, 0.01)
            && near(b.y, want.1, 0.01)
            && near(b.width, want.2, 0.01)
            && near(b.height, want.3, 0.01),
        "{b:?}"
    );
}
