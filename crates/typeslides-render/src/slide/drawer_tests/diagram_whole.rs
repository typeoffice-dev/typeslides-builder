//! What a diagram states of itself as a whole: its scene, its background, its outline and its
//! effects, measured in PowerPoint 16.114 (`testing/powerpoint-probes/smartart-scenes`).

use std::slice;

use typecore_draw::{Item, Rect};
use typecore_model::parts::Diagram;
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::{dgm, dsp};
use typecore_ooxml::Element;
use typecore_render::effects::items_bbox;
use typecore_render::test_support::drawn::{filled, fills, hex, stroked};
use typeslides_model::read_part;

use super::diagram::FRAME;
use super::text::{Fonts, all};
use crate::test_support::Fixture;
use crate::{Rendered, render_slide};

const FRONT: &str = r#"<a:camera prst="orthographicFront"/>"#;
const HALF: &str = r#"<a:camera prst="orthographicFront" zoom="50000"/>"#;
const OFF_AXIS: &str = r#"<a:camera prst="isometricOffAxis1Right"/>"#;
const THREE: &str = r#"<a:lightRig rig="threePt" dir="t"/>"#;
const SAME: &str =
    r#"<a:lightRig rig="threePt" dir="t"><a:rot lat="0" lon="0" rev="0"/></a:lightRig>"#;
const SOFT: &str = r#"<a:lightRig rig="soft" dir="t"/>"#;
const DEEP: &str = r#"<a:sp3d extrusionH="400000"/>"#;
const GROUND: &str = r#"<a:solidFill><a:srgbClr val="FFF2A8"/></a:solidFill>"#;
const LINE: &str = r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill></a:ln>"#;
const SHADOW: &str = r#"<a:effectLst><a:outerShdw dist="150000" dir="2700000" rotWithShape="0"><a:srgbClr val="FF00FF"/></a:outerShdw></a:effectLst>"#;

/// The frame's box on the slide, in pixels.
const FRAMED: Rect = Rect::new(96.0, 96.0, 420.0, 160.0);
/// The two nodes of the drawing, in pixels of the frame: neither their centre nor that of the box
/// they take together is the frame's.
const NODES: [([f64; 4], &str); 2] = [
    ([10.0, 10.0, 100.0, 60.0], "00A000"),
    ([150.0, 30.0, 50.0, 100.0], "4472C4"),
];

fn part<T: Element + Default>(name: &str, inner: &str) -> T {
    let xml = format!(
        r#"<{name} xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{inner}</{name}>"#
    );
    read_part(xml.as_bytes()).expect("a part")
}

/// The nodes, each stating `three_d` and the last turned by `turned` degrees.
fn nodes(three_d: &str, turned: i64) -> String {
    let node = |index: usize| {
        let ([x, y, w, h], colour) = NODES[index];
        let [x, y, w, h] = [x, y, w, h].map(|v| v * 9525.0);
        let rot = if index == 1 { turned * 60_000 } else { 0 };
        format!(
            r#"<dsp:sp modelId="{{{index}}}"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr><a:xfrm rot="{rot}"><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>{three_d}</dsp:spPr></dsp:sp>"#
        )
    };
    node(0) + &node(1)
}

/// A slide whose frame shows a diagram of `shapes`, whose quick style states the scene `scene` and
/// whose data model states the background `bg` and the outline and effects `whole`.
fn drawn(shapes: &str, scene: &str, bg: &str, whole: &str) -> Rendered {
    let fixture = Fixture {
        slide: FRAME.to_owned(),
        slide_rels: vec![Relationship {
            id: "rId5".to_owned(),
            kind: RelKind::DiagramData,
            target: RelTarget::Diagram(0),
        }],
        ..Fixture::default()
    };
    let mut deck = fixture.deck();
    let tree = format!(
        r#"<dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/>{shapes}</dsp:spTree>"#
    );
    let model = format!("<dgm:ptLst/><dgm:bg>{bg}</dgm:bg><dgm:whole>{whole}</dgm:whole>");
    let style = part::<dgm::StyleDefinition>("dgm:styleDef", &stated("dgm", scene));
    deck.diagrams.push(
        Diagram {
            data: part::<dgm::DataModelRoot>("dgm:dataModel", &model),
            style: Some(style),
            drawing: Some(part::<dsp::Drawing>("dsp:drawing", &tree)),
            ..Diagram::default()
        }
        .into(),
    );
    render_slide(&deck, 0, &Fonts::new().options()).expect("a slide")
}

/// The scene `inner` as an element of `prefix`.
fn stated(prefix: &str, inner: &str) -> String {
    format!("<{prefix}:scene3d>{inner}</{prefix}:scene3d>")
}

/// The box all that the frame draws covers.
fn covered(slide: &Rendered) -> Rect {
    let whole = |b: &Rect| b.x <= 0.0 && b.y <= 0.0 && b.width >= 960.0;
    let boxes = slide.list.items.iter();
    let boxes = boxes.filter_map(|item| items_bbox(slice::from_ref(item)));
    let boxes = boxes.filter(|b| !whole(b));
    boxes.reduce(Rect::union).expect("something drawn")
}

fn assert_box(got: Rect, want: Rect) {
    let gaps = [
        got.x - want.x,
        got.y - want.y,
        got.width - want.width,
        got.height - want.height,
    ];
    assert!(gaps.iter().all(|v| v.abs() < 0.6), "{got:?} for {want:?}");
}

fn look(slide: &Rendered) -> String {
    format!("{:?}", slide.list.items)
}

/// At half size all shapes shrink about the centre of the box they take together: at (1300, 1200)
/// thousand EMU of the frame in the measured deck, where the frame's centre is (3000, 2250).
#[test]
fn the_camera_of_a_diagram_is_centred_on_the_box_its_shapes_take_together() {
    let half = |b: Rect| {
        let (w, h) = (b.width / 2.0, b.height / 2.0);
        Rect::new(b.x + w / 2.0, b.y + h / 2.0, w, h)
    };
    let scene = format!("{HALF}{THREE}");
    let level = covered(&drawn(&nodes("", 0), &scene, "", ""));
    assert_box(level, half(Rect::new(106.0, 106.0, 190.0, 120.0)));
    // A node turned by 90 degrees counts by the box that covers it.
    let turned = covered(&drawn(&nodes("", 90), &scene, "", ""));
    assert_box(turned, half(Rect::new(106.0, 106.0, 215.0, 95.0)));
}

#[test]
fn the_default_scene_of_a_diagram_leaves_its_shapes_in_their_own() {
    let own = nodes(
        &format!("{}{DEEP}", stated("a", &format!("{OFF_AXIS}{THREE}"))),
        0,
    );
    let flat = nodes(DEEP, 0);
    let front = format!("{FRONT}{THREE}");
    for shapes in [&own, &flat] {
        let with = drawn(shapes, &front, "", "");
        assert_eq!(look(&with), look(&drawn(shapes, "", "", "")));
    }
    assert_eq!(
        filled(&drawn(&flat, &front, "", "").list.items, "00A000").len(),
        1
    );
    // Another light is a scene, and so is a light turned by stated zeros: both light every solid
    // and leave the shapes' own scenes aside.
    for light in [SOFT, SAME] {
        let scene = format!("{FRONT}{light}");
        let lit = look(&drawn(&own, &scene, "", ""));
        assert_eq!(lit, look(&drawn(&flat, &scene, "", "")));
        assert_ne!(lit, look(&drawn(&own, &front, "", "")));
    }
}

#[test]
fn the_background_and_the_outline_of_a_diagram_stand_outside_its_scene() {
    let scene = format!("{OFF_AXIS}{THREE}");
    let slide = drawn(&nodes(DEEP, 0), &scene, GROUND, LINE);
    let items = &slide.list.items;
    let ground = filled(items, "FFF2A8");
    let line = stroked(items, "C00000");
    assert_eq!((ground.len(), line.len()), (1, 1));
    assert_box(ground[0].bounds, FRAMED);
    assert_box(line[0].bounds, FRAMED);
    // The background is the first thing the frame draws and the outline the last.
    let order: Vec<String> = fills(items).iter().map(hex).collect();
    assert_eq!(order, ["FFFFFF", "FFF2A8"], "the page and the ground");
    let drawn = all(&slide);
    let shapes = drawn
        .iter()
        .filter(|(_, item)| matches!(item, Item::Warp(_)));
    assert_eq!(shapes.count(), 2);
    let of = |found: &dyn Fn(&Item) -> bool| drawn.iter().rposition(|(_, item)| found(item));
    let shape = drawn
        .iter()
        .position(|(_, item)| matches!(item, Item::Warp(_)));
    assert!(of(&|item| matches!(item, Item::Path(p) if p.fill.is_some())) < shape);
    let outline = of(&|item| matches!(item, Item::Path(p) if p.stroke.is_some()));
    assert!(outline > of(&|item| matches!(item, Item::Warp(_))));
}

/// The colours of `slide`'s shadows, one for each that is cast.
fn casts(slide: &Rendered) -> usize {
    all(slide)
        .into_iter()
        .filter(|(_, item)| matches!(item, Item::Group(g) if g.filter.is_some()))
        .count()
}

#[test]
fn the_effects_of_a_diagram_fall_from_all_it_draws_together() {
    let shapes = nodes("", 0);
    let front = format!("{FRONT}{THREE}");
    let of = |bg: &str, whole: &str| casts(&drawn(&shapes, &front, bg, whole));
    assert_eq!(of("", ""), 0);
    assert_eq!(of("", SHADOW), 1);
    assert_eq!(of(GROUND, &format!("{LINE}{SHADOW}")), 1);
    // The background's own fall on it alone, and on nothing without a fill.
    assert_eq!(of(&format!("{GROUND}{SHADOW}"), LINE), 1);
    assert_eq!(of(SHADOW, LINE), 0);
}

/// Words are turned with the shapes they stand on.
#[test]
fn the_words_of_a_diagram_are_seen_through_its_camera() {
    let ([x, y, w, h], _) = NODES[0];
    let [x, y, w, h] = [x, y, w, h].map(|v| v * 9525.0);
    let words = format!(
        r#"<dsp:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1400"/><a:t>node</a:t></a:r></a:p></dsp:txBody><dsp:txXfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></dsp:txXfrm></dsp:sp>"#
    );
    let shapes = nodes("", 0).replacen("</dsp:sp>", &words, 1);
    let turns = |camera: &str| {
        let slide = drawn(&shapes, &format!("{camera}{THREE}"), "", "");
        let runs = all(&slide).into_iter();
        let mut runs = runs.filter(|(_, item)| matches!(item, Item::Glyphs(_)));
        let [a, b, c, d, ..] = runs.next().expect("words").0.matrix();
        (a * d - b * c, b.abs() + c.abs())
    };
    let (size, lean) = turns(FRONT);
    assert!((size - 1.0).abs() < 1e-6 && lean < 1e-6);
    let (size, lean) = turns(OFF_AXIS);
    assert!(size < 0.9 && lean > 0.1, "{size} {lean}");
}
