//! The effects of elements in a 3D scene: PowerPoint 16.114 casts their shadows and their
//! reflections from what they show flat, unlit, and leaves the soft edges and the inner shadow of a
//! solid out (`testing/powerpoint-probes/three-d-kinds`, `pictures`).

use super::{
    AT, FRONT, Pixels, TURNED, connector, frame, line, picture, raised, scene, shape, solid_fill,
};

const SOFT: &str = r#"<a:effectLst><a:softEdge rad="127000"/></a:effectLst>"#;
const INNER: &str = r#"<a:effectLst><a:innerShdw blurRad="63500" dist="50800" dir="2700000"><a:srgbClr val="000000"/></a:innerShdw></a:effectLst>"#;
const REFLECTED: &str = r#"<a:effectLst><a:reflection stA="50000" endPos="60000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/></a:effectLst>"#;

/// A shape, a picture and a line with `effects` and the 3-D format `format`.
fn elements(effects: &str, format: &str) -> [(&'static str, Pixels); 3] {
    let rect = frame(AT, "", "rect");
    let slant = frame(AT, "", "line");
    let (fill, thick) = (solid_fill("4472C4"), line(40, "C00000", ""));
    [
        (
            "shape",
            Pixels::of(&shape(&format!("{rect}{fill}{effects}{format}"))),
        ),
        (
            "picture",
            Pixels::of(&picture(&format!("{rect}{effects}{format}"))),
        ),
        (
            "line",
            Pixels::of(&connector(&format!("{slant}{thick}{effects}{format}"))),
        ),
    ]
}

#[test]
fn a_solid_has_no_soft_edges_and_no_inner_shadow() {
    let solid = format!("{}{}", scene(TURNED), raised(20));
    let plain = elements("", &solid);
    for effects in [SOFT, INNER] {
        for ((name, got), (_, want)) in elements(effects, &solid).iter().zip(&plain) {
            assert_eq!(got.apart(want, 0), 0, "{name} {effects}");
        }
    }
    // One that a scene turns alone keeps its soft edges.
    let flat = elements("", &scene(TURNED));
    for ((name, got), (_, want)) in elements(SOFT, &scene(TURNED)).iter().zip(&flat) {
        assert!(got.apart(want, 8) > 500, "{name}");
    }
}

#[test]
fn a_solid_is_reflected_as_it_is_flat_and_unlit() {
    // Below the solid's lower edge, under a camera that sees its scene straight on.
    let below = |pixels: &Pixels| pixels.bytes[(344 * pixels.width + AT.0 as usize) * 4..].to_vec();
    let solid = format!("{}{}", scene(FRONT), raised(20));
    let (raised, flat) = (elements(REFLECTED, &solid), elements(REFLECTED, ""));
    for ((name, raised), (_, flat)) in raised.iter().zip(&flat).take(2) {
        let (raised, flat) = (below(raised), below(flat));
        let shown = flat.chunks(4).filter(|p| p[..3] != [255; 3]).count();
        let apart = raised
            .chunks(4)
            .zip(flat.chunks(4))
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 2))
            .count();
        assert!(
            shown > 5000 && apart * 50 < shown,
            "{name}: {apart} of {shown}"
        );
    }
}

/// The line of a picture that a scene turns alone lies outside it whatever its alignment, and all
/// of it casts the shadow.
#[test]
fn a_line_outside_a_picture_in_a_scene_casts_its_shadow_whole() {
    let shadow = r#"<a:effectLst><a:outerShdw blurRad="63500" dist="190500" dir="2700000" algn="ctr" rotWithShape="0"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst>"#;
    let drawn = |alignment: &str| {
        let line = line(40, "C00000", "").replace("<a:ln ", &format!("<a:ln {alignment}"));
        let rect = frame(AT, "", "rect");
        Pixels::of(&picture(&format!("{rect}{line}{shadow}{}", scene(FRONT))))
    };
    let (inside, about) = (drawn(r#"algn="in" "#), drawn(""));
    assert_eq!(inside.apart(&about, 0), 0);
    assert!(inside.extent()[3] > 390, "{:?}", inside.extent());
}
