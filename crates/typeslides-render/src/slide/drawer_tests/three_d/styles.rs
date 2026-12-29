//! The 3-D scene and format a shape takes from the effect style its style names.

use typecore_draw::DisplayList;

use crate::grayscale::ColourMode;
use crate::slide::drawer_tests::text::Fonts;
use crate::slide::{RenderOptions, render_slide};
use crate::test_support::{Fixture, rect_shape};

const AT: (i64, i64, i64, i64) = (100, 100, 200, 120);
const LOOK: &str =
    r#"<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill><a:ln><a:noFill/></a:ln>"#;
const RED: &str = r#"<a:srgbClr val="C00000"/>"#;

/// A scene and a 3-D format whose sides are of `color`.
fn solid(color: &str) -> String {
    format!(
        r#"<a:scene3d><a:camera prst="isometricTopUp"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="381000"><a:bevelT w="63500" h="25400"/><a:extrusionClr>{color}</a:extrusionClr></a:sp3d>"#
    )
}

/// The one shape `slide`, in a theme whose effect styles hold `effects` in their order.
fn drawn(slide: String, effects: [&str; 3], colour: ColourMode) -> DisplayList {
    let fill = r#"<a:solidFill><a:srgbClr val="808080"/></a:solidFill>"#;
    let effects = effects
        .map(|style| format!("<a:effectStyle>{style}</a:effectStyle>"))
        .concat();
    let (fills, lines) = (fill.repeat(3), format!("<a:ln>{fill}</a:ln>").repeat(3));
    let deck = Fixture {
        slide,
        fmt_scheme: Some(format!(
            "<a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{fills}</a:bgFillStyleLst>"
        )),
        ..Fixture::default()
    }
    .deck();
    let fonts = Fonts::new();
    let options = RenderOptions {
        colour,
        ..fonts.options()
    };
    render_slide(&deck, 0, &options).expect("a slide").list
}

/// A shape of the look `look` that names the effect style `index` in red and holds `body`.
fn named(index: u32, look: &str, body: &str) -> String {
    let style = format!(
        r#"</p:spPr><p:style><a:lnRef idx="0"/><a:fillRef idx="0"/><a:effectRef idx="{index}">{RED}</a:effectRef><a:fontRef idx="minor"/></p:style>{body}</p:sp>"#
    );
    rect_shape(2, AT, "", look).replace("</p:spPr></p:sp>", &style)
}

/// A shape is drawn in the scene and the 3-D format of the effect style it names, in the color of
/// its reference, as in ones it states itself: in color, and in the tones of a print in grays.
#[test]
fn a_shape_is_drawn_in_the_scene_and_format_of_its_effect_style() {
    let plain = "<a:effectLst/>";
    let raised = format!("{plain}{}", solid(r#"<a:schemeClr val="phClr"/>"#));
    let effects = [plain, plain, &raised];
    let stated = rect_shape(2, AT, "", &format!("{LOOK}{}", solid(RED)));
    let flat = rect_shape(2, AT, "", LOOK);
    for colour in [ColourMode::Colour, ColourMode::Grayscale] {
        let own = drawn(stated.clone(), effects, colour);
        let plain = drawn(flat.clone(), effects, colour);
        assert_ne!(own, plain, "{colour:?}");
        assert_eq!(
            drawn(named(3, LOOK, ""), effects, colour),
            own,
            "{colour:?}"
        );
        assert_eq!(
            drawn(named(2, LOOK, ""), effects, colour),
            plain,
            "{colour:?}"
        );
    }
}

/// A shape with neither a fill nor a line has nothing a scene raises: its words and the shadow
/// they cast are those of the shape outside a scene.
#[test]
fn a_scene_leaves_a_shape_without_a_fill_and_a_line_its_words_alone() {
    let shadow = r#"<a:effectLst><a:outerShdw dist="63500" dir="2700000"><a:srgbClr val="FF00FF"/></a:outerShdw></a:effectLst>"#;
    let raised = format!(
        r#"{shadow}<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d><a:bevelT w="63500" h="25400"/></a:sp3d>"#
    );
    let effects = ["<a:effectLst/>", shadow, &raised];
    let words = r#"<p:txBody><a:bodyPr/><a:p><a:r><a:rPr lang="en-US"><a:latin typeface="Arial"/></a:rPr><a:t>Words</a:t></a:r></a:p></p:txBody>"#;
    let at = |index, look| drawn(named(index, look, words), effects, ColourMode::Colour);
    let bare = "<a:noFill/><a:ln><a:noFill/></a:ln>";
    assert_ne!(at(1, bare), at(2, bare), "the words cast the shadow");
    assert_eq!(at(3, bare), at(2, bare));
    assert_ne!(at(3, LOOK), at(2, LOOK), "a fill is raised");
}
