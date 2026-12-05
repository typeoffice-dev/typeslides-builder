//! A 3D model's embedded animation played in a show: the `p:anim` of `embeddedN` PowerPoint
//! writes poses the model where the animation stands (`testing/powerpoint-probes/model3d`).

use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

use typecore_draw::{DisplayList, Item};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typeslides_model::deck::Deck;
use typeslides_render::{RenderOptions, render_slide};

use crate::tests::{deck, slide_xml, timing};
use crate::{At, Frame, Played, SlideRedraw, SlideTimeline, play_redrawn};

/// A binary glTF of one triangle turning a quarter about z over 4 s.
fn turning_triangle() -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    for v in [[-0.4f32, -0.3, 0.0], [0.4, -0.3, 0.0], [0.0, 0.4, 0.0]] {
        for c in v {
            bin.extend(c.to_le_bytes());
        }
    }
    for t in [0.0f32, 4.0] {
        bin.extend(t.to_le_bytes());
    }
    let s = FRAC_1_SQRT_2;
    for q in [[0.0f32, 0.0, 0.0, 1.0], [0.0, 0.0, s, s]] {
        for c in q {
            bin.extend(c.to_le_bytes());
        }
    }
    let json = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
"meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0}]}],
"materials":[{"doubleSided":true,"pbrMetallicRoughness":{"baseColorFactor":[0.5,0.5,0.5,1],"metallicFactor":0}}],
"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[-0.4,-0.3,0],"max":[0.4,0.4,0]},
{"bufferView":1,"componentType":5126,"count":2,"type":"SCALAR","min":[0],"max":[4]},
{"bufferView":2,"componentType":5126,"count":2,"type":"VEC4"}],
"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":8},{"buffer":0,"byteOffset":44,"byteLength":32}],
"animations":[{"samplers":[{"input":1,"output":2,"interpolation":"LINEAR"}],"channels":[{"sampler":0,"target":{"node":0,"path":"rotation"}}]}],
"buffers":[{"byteLength":76}]}"#;
    let mut js = json.as_bytes().to_vec();
    while !js.len().is_multiple_of(4) {
        js.push(b' ');
    }
    let mut out = Vec::new();
    out.extend(0x4654_6C67u32.to_le_bytes());
    out.extend(2u32.to_le_bytes());
    out.extend(((12 + 8 + js.len() + 8 + bin.len()) as u32).to_le_bytes());
    out.extend((js.len() as u32).to_le_bytes());
    out.extend(0x4E4F_534Au32.to_le_bytes());
    out.extend(js);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(0x004E_4942u32.to_le_bytes());
    out.extend(bin);
    out
}

/// The model frame as PowerPoint writes one, shape 2, its model related as `rIdM`.
const FRAME: &str = concat!(
    r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="3D Model 1"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
    r#"<p:xfrm><a:off x="2743200" y="1600200"/><a:ext cx="1828800" cy="1828800"/></p:xfrm>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2017/model3d">"#,
    r#"<am3d:model3d xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" r:embed="rIdM">"#,
    r#"<am3d:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1828800" cy="1828800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></am3d:spPr>"#,
    r#"<am3d:camera><am3d:pos x="0" y="0" z="57591637"/><am3d:up dx="0" dy="36000000" dz="0"/><am3d:lookAt x="0" y="0" z="0"/>"#,
    r#"<am3d:orthographic><am3d:sz n="1000000" d="1000000"/></am3d:orthographic></am3d:camera>"#,
    r#"<am3d:trans><am3d:meterPerModelUnit n="1000000" d="1000000"/><am3d:preTrans dx="0" dy="0" dz="0"/>"#,
    r#"<am3d:scale><am3d:sx n="1000000" d="1000000"/><am3d:sy n="1000000" d="1000000"/><am3d:sz n="1000000" d="1000000"/></am3d:scale>"#,
    r#"<am3d:rot/><am3d:postTrans dx="0" dy="0" dz="0"/></am3d:trans>"#,
    r#"<am3d:extLst><a:ext uri="{9A65AA19-BECB-4387-8358-8AD5134E1D82}"><a3danim:embedAnim xmlns:a3danim="http://schemas.microsoft.com/office/drawing/2018/animation/model3d" animId="0">"#,
    r#"<a3danim:animPr length="4000" count="indefinite"/></a3danim:embedAnim></a:ext></am3d:extLst>"#,
    r#"<am3d:objViewport viewportSz="1828800"/><am3d:ambientLight><am3d:clr><a:scrgbClr r="100000" g="100000" b="100000"/></am3d:clr>"#,
    r#"<am3d:illuminance n="1000000" d="1000000"/></am3d:ambientLight></am3d:model3d></a:graphicData></a:graphic></p:graphicFrame>"#,
);

/// The effect PowerPoint writes to play the embedded animation, on a click here.
const PLAY: &str = concat!(
    r#"<p:par><p:cTn id="10" presetID="100" presetClass="emph" presetSubtype="1" repeatCount="indefinite" fill="hold" nodeType="clickEffect">"#,
    r#"<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:anim calcmode="lin" valueType="num"><p:cBhvr>"#,
    r#"<p:cTn id="11" dur="4000" fill="hold"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>embedded1</p:attrName></p:attrNameLst></p:cBhvr>"#,
    r#"<p:tavLst><p:tav tm="0"><p:val><p:fltVal val="0"/></p:val></p:tav><p:tav tm="100000"><p:val><p:fltVal val="1"/></p:val></p:tav></p:tavLst>"#,
    r#"</p:anim></p:childTnLst></p:cTn></p:par>"#,
);

fn model_deck() -> Deck {
    let mut d = deck(&[slide_xml(
        FRAME,
        "FFFFFF",
        "",
        &timing(&[vec![PLAY.to_owned()]]),
    )]);
    d.assets
        .insert("media/model3d1.glb".into(), turning_triangle());
    let slide = Arc::make_mut(&mut d.slides[0]);
    slide.rels.push(Relationship {
        id: "rIdM".into(),
        kind: RelKind::Model3D,
        target: RelTarget::Asset("media/model3d1.glb".into()),
    });
    d
}

fn played(d: &Deck, at: &At) -> Played {
    let tl = SlideTimeline::read(d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let options = tl.drawing(&RenderOptions::default());
    let rest = Frame::at_rest(render_slide(d, 0, &options).expect("renders"));
    let redraw = SlideRedraw {
        deck: d,
        index: 0,
        options,
    };
    play_redrawn(&rest, &tl, at, &redraw).expect("plays")
}

/// The pixels of the model's picture in `list`.
fn picture_pixels(list: &DisplayList) -> Vec<u8> {
    let mut found = None;
    for item in &list.items {
        item.visit(&mut |i| {
            if let Item::Picture(p) = i {
                found = list.image(p.image()).map(|img| img.bytes.to_vec());
            }
            Ok(())
        })
        .expect("visits");
    }
    found.expect("a picture")
}

#[test]
fn the_embedded_animation_poses_the_model_as_it_plays() {
    let d = model_deck();
    let rest = picture_pixels(&played(&d, &At::step(0, 0)).frame.list);
    let start = picture_pixels(&played(&d, &At::step(1, 0)).frame.list);
    let half = picture_pixels(&played(&d, &At::step(1, 2000)).frame.list);
    let end = picture_pixels(&played(&d, &At::step(1, 4000)).frame.list);
    assert_eq!(rest, start, "the animation starts from its first pose");
    assert_ne!(start, half, "half way the triangle has turned");
    assert_ne!(half, end);
}
