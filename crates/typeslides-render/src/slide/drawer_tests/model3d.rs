//! A 3-D model frame drawn on a slide.

use crate::test_support::{Fixture, pictures};
use crate::{RenderOptions, render_slide};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_render::test_support::glb::glb_box;

/// A 4 inch model frame at the probes' place (3, 1.75 in) whose model is related as `rIdM`,
/// a 2 inch object viewport, white ambient light.
const MODEL_FRAME: &str = concat!(
    r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="3D Model 3"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
    r#"<p:xfrm><a:off x="2743200" y="1600200"/><a:ext cx="3657600" cy="3657600"/></p:xfrm>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2017/model3d">"#,
    r#"<am3d:model3d xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" r:embed="rIdM">"#,
    r#"<am3d:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="3657600" cy="3657600"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></am3d:spPr>"#,
    r#"<am3d:camera><am3d:pos x="0" y="0" z="57591637"/><am3d:up dx="0" dy="36000000" dz="0"/><am3d:lookAt x="0" y="0" z="0"/>"#,
    r#"<am3d:orthographic><am3d:sz n="1000000" d="1000000"/></am3d:orthographic></am3d:camera>"#,
    r#"<am3d:trans><am3d:meterPerModelUnit n="1000000" d="1000000"/><am3d:preTrans dx="0" dy="0" dz="0"/>"#,
    r#"<am3d:scale><am3d:sx n="1000000" d="1000000"/><am3d:sy n="1000000" d="1000000"/><am3d:sz n="1000000" d="1000000"/></am3d:scale>"#,
    r#"<am3d:rot ax="0" ay="0" az="0"/><am3d:postTrans dx="0" dy="0" dz="0"/></am3d:trans>"#,
    r#"<am3d:objViewport viewportSz="1828800"/><am3d:ambientLight><am3d:clr><a:scrgbClr r="100000" g="100000" b="100000"/></am3d:clr>"#,
    r#"<am3d:illuminance n="1000000" d="1000000"/></am3d:ambientLight></am3d:model3d></a:graphicData></a:graphic></p:graphicFrame>"#,
);

#[test]
fn a_model_frame_draws_its_model_as_a_picture_and_reports_nothing() {
    let f = Fixture {
        slide: MODEL_FRAME.to_owned(),
        assets: vec![(
            "media/model.glb".into(),
            glb_box([0.5, 0.5, 0.01], [0.5, 0.5, 0.5, 1.0], 0.5),
        )],
        slide_rels: vec![Relationship {
            id: "rIdM".to_owned(),
            kind: RelKind::Model3D,
            target: RelTarget::Asset("media/model.glb".into()),
        }],
        ..Fixture::default()
    };
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    assert!(drawn.approximated.is_empty(), "{:?}", drawn.approximated);
    let shown = pictures(&drawn.list.items);
    assert_eq!(shown.len(), 1);
    let image = drawn.list.image(shown[0].image()).expect("its image");
    // A 2 inch viewport: 600 pixels and the 17 around them (PowerPoint's 617).
    assert_eq!((image.width, image.height), (617, 617));
    // Placed in the frame's space: the square centred on the frame, 9 pixels of 300 ppi
    // before it.
    let dest = shown[0].dest();
    assert!(
        (dest.x - (192.0 - 96.0 - 9.0 * 0.32)).abs() < 1e-9,
        "{dest:?}"
    );
}
