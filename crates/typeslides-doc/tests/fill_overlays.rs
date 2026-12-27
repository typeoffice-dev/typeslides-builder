//! What a fill overlay (`a:fillOverlay`) makes of the fill under it, in pixels.

use typeslides_doc::{ENTRY, export_pptx};
use typeslides_pptx::{disassemble, read};
use typeslides_render::{RenderOptions, render_slide};

use crate::common;

use common::plan_deck::quarterly;
use common::rewrite_slides;

const EMU_PER_PX: u32 = 9525;
/// The side of a box, in px, and how far one box is from the next.
const SIDE: u32 = 20;
const STEP: u32 = 30;

fn solid((hex, opacity): (&str, u32)) -> String {
    format!(
        r#"<a:solidFill><a:srgbClr val="{hex}"><a:alpha val="{}"/></a:srgbClr></a:solidFill>"#,
        opacity * 1000
    )
}

/// A rectangle without a line from `(x, y)` px, `side` px wide and high.
fn rectangle(id: u32, (x, y): (u32, u32), side: u32, properties: &str) -> String {
    let [x, y, side] = [x, y, side].map(|v| v * EMU_PER_PX);
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{side}" cy="{side}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{properties}</p:spPr></p:sp>"#
    )
}

/// The colours in the middle of boxes filled with `fills` over white, each under `overlay`, on the
/// first slide of `package`.
fn under(package: &[u8], overlay: &str, fills: &[(&str, u32)]) -> Vec<[u8; 3]> {
    let white = format!("{}<a:ln><a:noFill/></a:ln>", solid(("FFFFFF", 100)));
    let mut tree = rectangle(900, (0, 0), 700, &white);
    for (n, fill) in (0u32..).zip(fills) {
        let properties = format!(
            "{}<a:ln><a:noFill/></a:ln><a:effectLst>{overlay}</a:effectLst>",
            solid(*fill)
        );
        tree += &rectangle(901 + n, (STEP * n, 0), SIDE, &properties);
    }
    let package = rewrite_slides(package, |xml| {
        xml.replace("</p:spTree>", &format!("{tree}</p:spTree>"))
    });
    let deck = disassemble(&read(&package).expect("a package"))
        .expect("a deck")
        .deck;
    let slide = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
    let picture =
        typecore_raster::render(&slide.list, slide.faces.as_slice(), 1.0).expect("pixels");
    let row = SIDE / 2 * picture.width();
    let pixels = picture.premultiplied();
    (0u32..)
        .zip(fills)
        .map(|(n, _)| {
            let at = ((row + STEP * n + SIDE / 2) * 4) as usize;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
        .collect()
}

/// The channels of `hex`.
fn channels(hex: &str) -> [u8; 3] {
    let value = u32::from_str_radix(hex, 16).expect("a colour");
    let [_, r, g, b] = value.to_be_bytes();
    [r, g, b]
}

/// PowerPoint 16.114's colours of fills under overlays (`testing/powerpoint-probes/overlay-blends`,
/// `readings.json`). `over` changes its rule where a channel of the fill, times its opacity, is a
/// half, and an overlay lies at its own opacity over a fill that is half transparent.
#[test]
fn an_overlay_mixes_with_the_fill_as_powerpoints_does() {
    let fills = [
        ("333333", 100),
        ("777777", 100),
        ("888888", 100),
        ("CCCCCC", 100),
        ("FFE699", 100),
        ("4472C4", 100),
        ("FFE699", 50),
        ("404040", 50),
    ];
    let read = [
        (
            "over",
            ("FF0000", 50),
            "663333 EE7777 881010 CC9898 FFCC32 887288 BFB18A BF5F5F",
        ),
        (
            "over",
            ("C0A020", 25),
            "5F5C50 DED7BA 3C3517 ABA89B FED438 7FCE8C 8DFFDA B2AC95",
        ),
        (
            "over",
            ("808080", 100),
            "333333 777777 888888 CCCCCC FFE699 4472C4 80B28C 606060",
        ),
        (
            "mult",
            ("204080", 50),
            "1D2026 434A59 4C5566 727F99 8F8F73 264793 8F9698 596277",
        ),
        (
            "screen",
            ("C0A020", 25),
            "595239 908C7B 9E9A8C D5D4CE FFEA9C 6688C6 F6E7B1 A8A186",
        ),
        (
            "darken",
            ("FF0000", 50),
            "331919 773B3B 884444 CC6666 FF734C 443962 FF7765 9F4F4F",
        ),
        (
            "lighten",
            ("204080", 50),
            "333959 77777B 888888 CCCCCC FFE699 4472C4 C7C1AB 676E8F",
        ),
    ];
    let package = export_pptx(&quarterly(), ENTRY, None).expect("a package");
    for (blend, overlay, colours) in read {
        let stated = format!(
            r#"<a:fillOverlay blend="{blend}">{}</a:fillOverlay>"#,
            solid(overlay)
        );
        let drawn = under(&package, &stated, &fills);
        for ((fill, got), hex) in fills.iter().zip(drawn).zip(colours.split(' ')) {
            let far = got
                .iter()
                .zip(channels(hex))
                .map(|(a, b)| a.abs_diff(b))
                .max();
            assert!(
                far <= Some(4),
                "{fill:?} under {blend} {overlay:?}: {got:?}, PowerPoint's {hex}"
            );
        }
    }
}
