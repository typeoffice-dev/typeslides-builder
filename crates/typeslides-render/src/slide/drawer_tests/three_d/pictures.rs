//! Pictures with a 3-D scene and a 3-D format: PowerPoint 16.114 draws one as it draws a shape
//! filled with the picture (`testing/powerpoint-probes/three-d-kinds`, `pictures`).

use super::{
    AT, BLIP, FRONT, Pixels, STRETCH, TURNED, frame, group, line, picture, raised, scene, shape,
    solid_fill,
};
use crate::grayscale::ColourMode;

/// The picture as a shape's fill.
fn filled() -> String {
    format!(r#"<a:blipFill rotWithShape="1">{BLIP}{STRETCH}</a:blipFill>"#)
}

const NO_LINE: &str = "<a:ln><a:noFill/></a:ln>";

#[test]
fn a_picture_is_raised_as_a_shape_filled_with_it() {
    let thick = line(6, "FF00FF", "");
    let cases = [
        ("rect", NO_LINE, format!("{}{}", scene(FRONT), raised(0))),
        ("ellipse", &thick, format!("{}{}", scene(FRONT), raised(0))),
        ("rect", &thick, format!("{}{}", scene(TURNED), raised(40))),
        (
            "ellipse",
            NO_LINE,
            format!("{}{}", scene(TURNED), raised(40)),
        ),
        ("rect", NO_LINE, scene("perspectiveRelaxed")),
    ];
    for (geometry, line, format) in cases {
        let frame = frame(AT, "", geometry);
        let flat = Pixels::of(&picture(&format!("{frame}{line}")));
        let own = Pixels::of(&picture(&format!("{frame}{line}{format}")));
        let shape = Pixels::of(&shape(&format!("{frame}{}{line}{format}", filled())));
        assert_eq!(own.apart(&shape, 2), 0, "{geometry} {format}");
        assert!(own.apart(&flat, 8) > 1000, "{geometry} {format}");
    }
}

#[test]
fn what_a_picture_leaves_clear_is_open_in_its_bevel_and_its_sides() {
    let frame = frame(AT, "", "rect");
    let front = Pixels::of(&picture(&format!("{frame}{}{}", scene(FRONT), raised(0))));
    // The picture's left tenth is clear, and so is its middle.
    for x in [302, 308, 316] {
        assert!(front.is_paper(x, 230), "{x}");
    }
    assert!(front.is_paper(400, 270));
    assert!(!front.is_paper(324, 230) && !front.is_paper(498, 230));
    // The left side of the solid shows what the picture does all along that edge: nothing.
    let deep = |fill: &str| {
        Pixels::of(&picture(&format!(
            "{frame}{fill}{}{}",
            scene(TURNED),
            raised(60)
        )))
    };
    let (clear, filled) = (deep(""), deep(&solid_fill("808080")));
    assert!(filled.extent()[0] + 12 < clear.extent()[0]);
}

/// The sides the camera does not see lie under what the picture covers up to its very edges.
#[test]
fn the_far_sides_of_a_picture_do_not_show_along_its_edges() {
    let sides = r#"<a:extrusionClr><a:srgbClr val="FF00FF"/></a:extrusionClr></a:sp3d>"#;
    let format = raised(40).replace("</a:sp3d>", sides);
    let drawn = Pixels::of(&picture(&format!(
        "{}{}{format}",
        frame(AT, "", "rect"),
        scene(TURNED)
    )));
    let is_side = |x: usize, y: usize| {
        let [r, g, b] = drawn.at(x, y);
        r.min(b) > g.saturating_add(4)
    };
    let [left, _, right, bottom] = drawn.extent();
    assert!(is_side(left + 6, 270));
    let shown = (400..=right).flat_map(|x| (270..=bottom).map(move |y| (x, y)));
    let seen: Vec<_> = shown.filter(|&(x, y)| is_side(x, y)).collect();
    assert!(seen.is_empty(), "{} from {:?}", seen.len(), seen.first());
}

#[test]
fn the_fill_behind_a_picture_shows_where_the_picture_is_clear() {
    let (frame, fill) = (frame(AT, "", "rect"), solid_fill("FFC000"));
    let flat = Pixels::of(&picture(&format!("{frame}{fill}")));
    assert_eq!(flat.at(302, 230), [255, 192, 0]);
    assert_eq!(flat.at(400, 270), [255, 192, 0]);
    assert_eq!(flat.at(340, 230), [192, 0, 0]);
    let format = format!("{}{}", scene(FRONT), raised(0));
    let raised = Pixels::of(&picture(&format!("{frame}{fill}{format}")));
    // It is lit with the picture: lighter than its colour in the middle of the face.
    let [r, g, b] = raised.at(400, 270);
    assert!(r == 255 && g > 192 && b > 0, "{:?}", [r, g, b]);
    assert!(!raised.is_paper(302, 230));
}

#[test]
fn a_picture_that_is_raised_has_its_line_about_its_edge_and_one_in_a_scene_alone_outside() {
    let content = |width: u32, format: &str| {
        Pixels::of(&picture(&format!(
            "{}{}{format}",
            frame(AT, "", "rect"),
            line(width, "FF00FF", "")
        )))
        .extent()
    };
    let (outside, about) = ([288, 188, 511, 351], [294, 194, 505, 345]);
    assert_eq!(content(12, ""), outside);
    assert_eq!(content(12, &scene(FRONT)), outside);
    let format = format!("{}{}", scene(FRONT), raised(0));
    assert_eq!(content(12, &format), about);
    // A thin one meets the picture too, with nothing of the page between them.
    assert_eq!(content(1, ""), [299, 199, 500, 340]);
    assert_eq!(content(1, &scene(FRONT)), [299, 199, 500, 340]);
}

#[test]
fn a_picture_stands_in_its_groups_scene_as_a_shape_does() {
    let frame = frame((300, 220, 90, 100), "", "rect");
    let own = format!("{}{}", scene(FRONT), raised(20));
    let grouped = |child: &str| Pixels::of(&group(&scene("isometricTopUp"), child));
    let picture = grouped(&picture(&format!("{frame}{own}")));
    let shape_filled = shape(&format!("{frame}{}{NO_LINE}{own}", filled()));
    let shape = grouped(&shape_filled);
    assert_eq!(picture.apart(&shape, 2), 0);
    let flat = Pixels::of(&group("", &shape_filled));
    assert!(picture.apart(&flat, 8) > 1000);
}

/// A picture and a connector take the scene and the format of the effect style they name, as a
/// shape does.
#[test]
fn a_picture_is_drawn_in_the_scene_and_format_of_its_effect_style() {
    let fill = solid_fill("808080").repeat(3);
    let lines = format!("<a:ln>{}</a:ln>", solid_fill("808080")).repeat(3);
    let format = format!("{}{}", scene(TURNED), raised(30));
    let styles = format!(
        "<a:fillStyleLst>{fill}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{0}{0}<a:effectStyle><a:effectLst/>{format}</a:effectStyle></a:effectStyleLst><a:bgFillStyleLst>{fill}</a:bgFillStyleLst>",
        "<a:effectStyle><a:effectLst/></a:effectStyle>"
    );
    let style = r#"<p:style><a:lnRef idx="0"/><a:fillRef idx="0"/><a:effectRef idx="3"/><a:fontRef idx="minor"/></p:style>"#;
    let seen = |element: String| Pixels::seen(&element, Some(styles.clone()), ColourMode::Colour);
    let properties = frame(AT, "", "rect");
    let stated = seen(picture(&format!("{properties}{format}")));
    let named = picture(&properties).replace("</p:spPr>", &format!("</p:spPr>{style}"));
    assert_eq!(seen(named).apart(&stated, 0), 0);
    assert!(seen(picture(&properties)).apart(&stated, 8) > 1000);
}

/// A print in grays tones the picture before the scene lights it, as it does a shape's fill.
#[test]
fn a_print_in_grays_tones_a_picture_in_its_scene() {
    let format = format!("{}{}", scene(TURNED), raised(40));
    let frame = frame(AT, "", "rect");
    let gray = |element: String| Pixels::seen(&element, None, ColourMode::Grayscale);
    let own = gray(picture(&format!("{frame}{format}")));
    let filled = gray(shape(&format!("{frame}{}{NO_LINE}{format}", filled())));
    let coloured = own
        .bytes
        .chunks(4)
        .filter(|p| p[0].abs_diff(p[1]) > 1 || p[1].abs_diff(p[2]) > 1)
        .count();
    assert_eq!(coloured, 0);
    assert_eq!(own.extent(), filled.extent());
    assert!(own.apart(&gray(String::new()), 8) > 1000);
}

/// The preview of an embedded object is a picture, in the frame of its object.
#[test]
fn an_embedded_objects_preview_is_raised_as_a_picture() {
    let format = format!("{}{}", scene(TURNED), raised(40));
    let [x, y, w, h] = [AT.0, AT.1, AT.2, AT.3].map(|v| v * 9525);
    let preview = picture(&format!("{}{format}", frame((0, 0, 20, 10), "", "rect")));
    let object = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Object"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj name="Object" progId="Paint.Picture"><p:embed/>{preview}</p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"#
    );
    let own = picture(&format!("{}{format}", frame(AT, "", "rect")));
    for colour in [ColourMode::Colour, ColourMode::Grayscale] {
        let seen = |element: &str| Pixels::seen(element, None, colour);
        assert_eq!(seen(&object).apart(&seen(&own), 0), 0, "{colour:?}");
    }
}
