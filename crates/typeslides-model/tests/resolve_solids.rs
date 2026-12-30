//! The 3-D scene and format of a shape through its own properties and the effect styles of the
//! theme, and what of them a copy of a placeholder keeps. Measured in PowerPoint 16.114
//! (`testing/powerpoint-probes/theme-overrides`, `depth` and `apart`).

use crate::common;

use common::*;
use typecore_color::Rgb;
use typecore_model::resolve::{AppliedShape, Effects, Fill, SchemaColor, Source, Themed};
use typecore_model::schema::a;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{Placed, Scope, Taken, stage};
use typeslides_model::schema::p;

const PH: &str = r#"<p:ph type="body" idx="1"/>"#;

/// Three formats. The effect style of the first states a scene, that of the second a 3-D format
/// and that of the third both, told apart by the camera's angle and the height of the extrusion.
/// The color of an extrusion is that of the reference.
fn formats() -> String {
    let color = r#"<a:solidFill><a:srgbClr val="808080"/></a:solidFill>"#;
    let scene = |i: u32| {
        format!(
            r#"<a:scene3d><a:camera prst="orthographicFront" fov="{i}"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#
        )
    };
    let solid = |i: u32| {
        format!(
            r#"<a:sp3d extrusionH="{i}"><a:extrusionClr><a:schemeClr val="phClr"><a:shade val="50000"/><a:alpha val="{i}0000"/></a:schemeClr></a:extrusionClr></a:sp3d>"#
        )
    };
    let effects = |i: u32| format!(r#"<a:effectLst><a:outerShdw blurRad="{i}"/></a:effectLst>"#);
    let fills = color.repeat(3);
    let lines = [
        format!(r#"<a:ln w="1">{color}</a:ln>"#),
        format!(r#"<a:ln w="2">{color}<a:prstDash val="dash"/></a:ln>"#),
        format!(r#"<a:ln w="3" cap="rnd">{color}</a:ln>"#),
    ];
    format!(
        "<a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{}</a:lnStyleLst><a:effectStyleLst><a:effectStyle>{}{}</a:effectStyle><a:effectStyle>{}{}</a:effectStyle><a:effectStyle>{}{}{}</a:effectStyle></a:effectStyleLst>",
        lines.concat(),
        effects(1),
        scene(1),
        effects(2),
        solid(2),
        effects(3),
        scene(3),
        solid(3),
    )
}

/// A style that names format `i` for the line, the fill and the effects, in a color of its own.
fn style(i: u32) -> String {
    let color = format!(r#"<a:srgbClr val="{i}0{i}0{i}0"/>"#);
    format!(
        r#"<p:style><a:lnRef idx="{i}">{color}</a:lnRef><a:fillRef idx="{i}">{color}</a:fillRef><a:effectRef idx="{i}">{color}</a:effectRef><a:fontRef idx="minor"/></p:style>"#
    )
}

const SCENE: &str = r#"<a:scene3d><a:camera prst="orthographicFront" fov="9"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
const SOLID: &str = r#"<a:sp3d extrusionH="9"/>"#;

/// A placeholder with `sp_pr` in its shape properties, then `style`.
fn placeholder(sp_pr: &str, style: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr>{PH}</p:nvPr></p:nvSpPr><p:spPr>{sp_pr}</p:spPr>{style}</p:sp>"#
    )
}

fn deck(master: String, layout: String, slide: String) -> Deck {
    Fixture {
        master,
        layout,
        slide,
        fmt_scheme: Some(formats()),
        ..Fixture::default()
    }
    .deck()
}

/// The angle of the scene's camera and the height of the extrusion, each with where it comes
/// from.
fn solids<'a>(applied: &AppliedShape<'a>) -> [Option<(i64, Source<'a>)>; 2] {
    let angle = |scene: &a::Scene3D| scene.camera.as_deref().and_then(|c| c.fov).map(|f| f.0);
    [
        applied
            .scene
            .as_ref()
            .and_then(|at| Some((angle(at.value)?, at.source))),
        applied
            .solid
            .as_ref()
            .and_then(|at| Some((at.value.value.extrusion_h?.0, at.source))),
    ]
}

#[track_caller]
fn assert_solids(layout: String, slide: String, expected: [Option<(i64, Source<'_>)>; 2]) {
    let deck = deck(placeholder("", ""), layout, slide);
    let scope = Scope::slide(&deck, 0).unwrap();
    let applied = scope.shape_properties(slide_shapes(&deck)[0]);
    assert_eq!(solids(&applied), expected);
}

const THEME: Source<'static> = Source::Theme("m");

/// The nearest that states a scene gives it, and so for the 3-D format: a style whose effect style
/// states one of them leaves the other to what stands above it.
#[test]
fn a_scene_and_a_format_come_each_by_itself() {
    let layout = |i| placeholder("", &style(i));
    assert_solids(layout(3), placeholder("", ""), [Some((3, THEME)); 2]);
    let both = [Some((1, THEME)), Some((2, THEME))];
    assert_solids(layout(2), placeholder("", &style(1)), both);
    assert_solids(layout(1), placeholder("", &style(2)), both);
    assert_solids(
        layout(3),
        placeholder(SCENE, ""),
        [Some((9, Source::Own)), Some((3, THEME))],
    );
    assert_solids(
        layout(3),
        placeholder(SOLID, &style(1)),
        [Some((1, THEME)), Some((9, Source::Own))],
    );
    let stated = placeholder(&format!("{SCENE}{SOLID}"), &style(3));
    let from_layout = Some((9, stage::layout("l")));
    assert_solids(stated.clone(), placeholder("", ""), [from_layout; 2]);
    assert_solids(
        stated,
        placeholder("", &style(1)),
        [Some((1, THEME)), from_layout],
    );
}

/// Effects of its own and a reference of index 0 take the place of the effects above a shape and
/// leave it its scene and its 3-D format.
#[test]
fn effects_of_its_own_leave_a_shape_its_scene_and_format() {
    let layout = placeholder("", &style(3));
    for slide in [
        placeholder("<a:effectLst/>", ""),
        placeholder("", &style(0)),
    ] {
        assert_solids(layout.clone(), slide, [Some((3, THEME)); 2]);
    }
}

/// What a shape that states a scene and a 3-D format of its own takes without them: its style's,
/// then its layout placeholder's.
#[test]
fn a_shape_takes_what_it_inherits_where_it_states_none_itself() {
    let own = format!("{SCENE}{SOLID}");
    let from_layout = Some((9, stage::layout("l")));
    for (layout, slide, expected) in [
        (
            placeholder(&own, ""),
            placeholder(&own, &style(1)),
            [Some((1, THEME)), from_layout],
        ),
        (
            placeholder("", &style(2)),
            placeholder(SCENE, ""),
            [None, Some((2, THEME))],
        ),
        (placeholder("", ""), placeholder(&own, ""), [None, None]),
    ] {
        let deck = deck(placeholder("", ""), layout, slide);
        let scope = Scope::slide(&deck, 0).unwrap();
        let shape = Placed::Shape(slide_shapes(&deck)[0]);
        assert_eq!(solids(&scope.inherited_properties(shape)), expected);
    }
}

/// The color a solid fill or a 3-D format states, `phClr` standing for the reference's.
fn color_of(scope: &Scope<'_>, stated: &a::Color, given: &Themed<'_, &a::Shape3D>) -> (Rgb, f64) {
    let placeholder = given.placeholder_color.map(SchemaColor::from);
    let stated = SchemaColor::of(stated).expect("a color");
    let palette = scope.palette().expect("a palette");
    let color = palette.resolve_with(stated, placeholder).expect("resolved");
    (color.rgb, color.alpha)
}

/// All that is told of a look here, in words.
fn look(scope: &Scope<'_>, shape: &p::Shape) -> Vec<String> {
    let applied = scope.shape_properties(shape);
    let line = &applied.line;
    let solid = applied.solid.as_ref().map(|at| {
        let color = at.value.value.extrusion_clr.as_deref();
        color.map(|stated| color_of(scope, stated, &at.value))
    });
    let shadow = |effects: Effects<'_>| match effects {
        Effects::List(list) => list.outer_shdw.as_deref().and_then(|s| s.blur_rad),
        other => panic!("an effect list: {other:?}"),
    };
    let filled = |fill: Fill<'_>| !matches!(fill, Fill::None);
    vec![
        format!(
            "fill {:?}",
            applied.fill.as_ref().map(|f| filled(f.value.value))
        ),
        format!("width {:?}", line.width.as_ref().map(|w| w.value)),
        format!(
            "line {:?}",
            line.fill.as_ref().map(|f| filled(f.value.value))
        ),
        format!("dash {:?}", line.dash.as_ref().map(|d| d.value)),
        format!("cap {:?}", line.cap.as_ref().map(|c| c.value)),
        format!(
            "shadow {:?}",
            applied.effects.as_ref().map(|e| shadow(e.value.value))
        ),
        format!(
            "solids {:?}",
            solids(&applied).map(|at| at.map(|(value, _)| value))
        ),
        format!("extrusion {solid:?}"),
    ]
}

/// A placeholder copied apart from its slide holds one style. With every mix of what the shape
/// and the placeholders it stands for state, the copy looks as the placeholder does.
#[test]
fn a_placeholder_apart_looks_as_it_does_on_its_slide() {
    let own_line = r#"<a:ln><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln>"#;
    let kinds: Vec<String> = [
        placeholder("", ""),
        placeholder("", &style(0)),
        placeholder("", &style(1)),
        placeholder("", &style(2)),
        placeholder("", &style(3)),
        placeholder(own_line, &style(0)),
        placeholder(&format!("{SCENE}{SOLID}"), ""),
        placeholder(&format!("<a:effectLst/>{SOLID}"), &style(1)),
    ]
    .into();
    for (m, master) in kinds.iter().enumerate() {
        for (l, layout) in kinds.iter().enumerate() {
            for (s, slide) in kinds.iter().enumerate() {
                let deck = deck(master.clone(), layout.clone(), slide.clone());
                let scope = Scope::slide(&deck, 0).unwrap();
                let shape = slide_shapes(&deck)[0];
                let node = p::GroupShapeChoiceChoice::Sp(Box::new(shape.clone()));
                let copy = scope.apart(&node, &mut Taken::default()).unwrap();
                let p::GroupShapeChoiceChoice::Sp(copy) = &copy else {
                    panic!("a shape");
                };
                assert_eq!(
                    look(&scope, copy),
                    look(&scope, shape),
                    "master {m}, layout {l}, slide {s}"
                );
            }
        }
    }
}
