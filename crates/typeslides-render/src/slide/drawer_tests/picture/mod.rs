//! Pictures drawn on a slide: placed, cut, tiled, faded and linked.

mod sources;
mod svg_fonts;

use crate::slide::{RenderOptions, Rendered, render_slide};
pub(crate) use crate::test_support::pictures;
use crate::test_support::{Fixture, encoded_png, four_colour_png};
use std::sync::Arc;
use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, Group, Item, Paint, Path, PathEl, Rect};
use typecore_model::linked::{LinkedFiles, LinkedSource};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

/// A 4 by 2 RGB PNG: not averaged, so the file is drawn as it is.
pub(crate) fn plain_png() -> Vec<u8> {
    encoded_png(
        4,
        2,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[200; 4 * 2 * 3],
    )
}

/// A `p:pic` at `x`, `y` of `w` by `h` px whose `p:blipFill` holds
/// `blip_fill` after its blip and whose `p:spPr` holds `sp_pr` after its
/// transform.
pub(crate) fn pic_xml(
    (x, y, w, h): (i64, i64, i64, i64),
    blip: &str,
    blip_fill: &str,
    sp_pr: &str,
) -> String {
    let e = 9525;
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="7" name="Picture 1"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>{blip}{blip_fill}</p:blipFill><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>{sp_pr}</p:spPr></p:pic>"#,
        x * e,
        y * e,
        w * e,
        h * e
    )
}

pub(crate) const BLIP: &str = r#"<a:blip r:embed="rIdP"/>"#;

pub(crate) const STRETCH: &str = "<a:stretch><a:fillRect/></a:stretch>";

pub(crate) const RECT: &str = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;

/// A slide holding `slide` with the picture file `bytes` related as `rIdP`.
pub(crate) fn fixture(slide: String, bytes: Vec<u8>) -> Fixture {
    Fixture {
        slide,
        assets: vec![("media/p.png".into(), bytes)],
        slide_rels: vec![Relationship {
            id: "rIdP".into(),
            kind: RelKind::Image,
            target: RelTarget::Asset("media/p.png".into()),
        }],
        ..Fixture::default()
    }
}

pub(crate) fn render(f: &Fixture) -> Rendered {
    render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide")
}

/// The picture's own group: the slide's second item, after the background.
pub(crate) fn picture_group(drawn: &Rendered) -> &Group {
    match &drawn.list.items[1] {
        Item::Group(g) => g,
        other => panic!("not a group: {other:?}"),
    }
}

fn plain(slide: String) -> Rendered {
    render(&fixture(slide, plain_png()))
}

#[test]
fn a_plain_picture_fills_its_frame_in_its_keyed_group() {
    let drawn = plain(pic_xml((10, 20, 96, 48), BLIP, STRETCH, RECT));
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    let g = picture_group(&drawn);
    assert_eq!(g.key.as_ref().map(|k| k.as_str()), Some("slide/0"));
    assert_eq!(g.transform, Affine::translate(10.0, 20.0));
    let [Item::Picture(p)] = g.items.as_slice() else {
        panic!("one picture: {:?}", g.items);
    };
    assert_eq!(p.dest(), Rect::new(0.0, 0.0, 96.0, 48.0));
    assert_eq!(p.source(), None);
    assert_eq!(p.opacity.get(), 1.0);
    assert_eq!(drawn.list.images().len(), 1);
}

/// A picture whose `p:spPr` states no outline draws nothing, as PowerPoint 16.113.4 for
/// Mac left it out (`testing/powerpoint-probes/vrt-variants`, `no-geometry`).
#[test]
fn a_picture_stating_no_outline_draws_nothing() {
    let drawn = plain(pic_xml((10, 20, 96, 48), BLIP, STRETCH, ""));
    assert!(
        pictures(&drawn.list.items).is_empty(),
        "{:?}",
        drawn.list.items
    );
    let drawn = plain(pic_xml((10, 20, 96, 48), BLIP, STRETCH, RECT));
    assert_eq!(pictures(&drawn.list.items).len(), 1);
}

#[test]
fn a_picture_is_cut_to_its_outline_inside_the_frames_group() {
    let ellipse = r#"<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), BLIP, STRETCH, ellipse));
    let g = picture_group(&drawn);
    let [Item::Group(cut)] = g.items.as_slice() else {
        panic!("one cut group: {:?}", g.items);
    };
    let clip = cut.clip.as_ref().expect("a clip");
    // The ellipse's box is the frame's.
    let b = typecore_render::fill::tight_bounds(&clip.path);
    assert!((b.width - 96.0).abs() < 1e-6 && (b.height - 96.0).abs() < 1e-6);
    assert_eq!(pictures(&cut.items).len(), 1);
    // A rectangle cuts nothing.
    let drawn = plain(pic_xml((0, 0, 96, 96), BLIP, STRETCH, RECT));
    assert!(matches!(
        picture_group(&drawn).items.as_slice(),
        [Item::Picture(_)]
    ));
}

#[test]
fn a_custom_outline_cuts_with_its_filled_paths_only() {
    let triangle = r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="2" h="2"><a:moveTo><a:pt x="1" y="0"/></a:moveTo><a:lnTo><a:pt x="2" y="2"/></a:lnTo><a:lnTo><a:pt x="0" y="2"/></a:lnTo><a:close/></a:path><a:path w="2" h="2" fill="none"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="2" y="0"/></a:lnTo></a:path></a:pathLst></a:custGeom>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), BLIP, STRETCH, triangle));
    let [Item::Group(cut)] = picture_group(&drawn).items.as_slice() else {
        panic!("one cut group");
    };
    let path = &cut.clip.as_ref().expect("a clip").path;
    let moves = path
        .elements()
        .iter()
        .filter(|e| matches!(e, PathEl::MoveTo(_)))
        .count();
    assert_eq!(moves, 1, "{path:?}");
}

#[test]
fn a_stretch_inset_and_a_crop_lay_the_kept_pixels() {
    let inset = r#"<a:stretch><a:fillRect l="10000" b="20000"/></a:stretch>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), BLIP, inset, RECT));
    let p = pictures(&picture_group(&drawn).items)[0];
    let d = p.dest();
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(d.x, 9.6) && near(d.y, 0.0) && near(d.width, 86.4) && near(d.height, 76.8));

    let crop = r#"<a:srcRect l="25000" t="25000" r="25000" b="25000"/><a:stretch><a:fillRect/></a:stretch>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), BLIP, crop, RECT));
    let p = pictures(&picture_group(&drawn).items)[0];
    assert_eq!(p.dest(), Rect::new(0.0, 0.0, 96.0, 96.0));
    assert_eq!(p.source(), Some(Rect::new(1.0, 0.5, 2.0, 1.0)));
}

#[test]
fn a_tiled_picture_is_a_pattern_of_its_own_size() {
    let tile = r#"<a:tile tx="0" ty="0" sx="50000" sy="100000" flip="xy" algn="tl"/>"#;
    let drawn = plain(pic_xml((0, 0, 192, 96), BLIP, tile, RECT));
    let g = picture_group(&drawn);
    let [Item::Path(rect)] = g.items.as_slice() else {
        panic!("one tiled rectangle: {:?}", g.items);
    };
    let Some(Paint::Pattern(pattern)) = rect.fill.as_ref().map(|f| &f.paint) else {
        panic!("a pattern fill");
    };
    // A 4 by 2 px picture stating no resolution is laid at 144 dpi: 2.67 by
    // 1.33 px, at half its width.
    let tiles = pictures(&pattern.items);
    assert!(!tiles.is_empty());
    let d = tiles[0].dest();
    assert!((d.width - 4.0 * 96.0 / 144.0 * 0.5).abs() < 1e-9, "{d:?}");
}

#[test]
fn an_alpha_fades_the_picture_and_a_full_alpha_leaves_it() {
    let faded = r#"<a:blip r:embed="rIdP"><a:alphaModFix amt="5000"/></a:blip>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), faded, STRETCH, RECT));
    let p = pictures(&picture_group(&drawn).items)[0];
    assert!((p.opacity.get() - 0.05).abs() < 1e-9);

    let cropped = r#"<a:srcRect l="10000" t="10000" r="10000" b="10000"/><a:stretch><a:fillRect/></a:stretch>"#;
    let half = r#"<a:blip r:embed="rIdP"><a:alphaModFix amt="50000"/></a:blip>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), half, cropped, RECT));
    let p = pictures(&picture_group(&drawn).items)[0];
    assert!((p.opacity.get() - 0.5).abs() < 1e-9);
    assert!(p.source().is_some());

    let tile = r#"<a:tile sx="50000" sy="50000"/>"#;
    let quarter = r#"<a:blip r:embed="rIdP"><a:alphaModFix amt="25000"/></a:blip>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), quarter, tile, RECT));
    let [Item::Path(rect)] = picture_group(&drawn).items.as_slice() else {
        panic!("one tiled rectangle");
    };
    let Some(Paint::Pattern(pattern)) = rect.fill.as_ref().map(|f| &f.paint) else {
        panic!("a pattern fill");
    };
    assert!(
        pictures(&pattern.items)
            .iter()
            .all(|p| (p.opacity.get() - 0.25).abs() < 1e-9)
    );
}

#[test]
fn a_picture_that_stays_upright_in_a_turned_frame_is_cut_to_the_frame() {
    let upright = r#"<p:blipFill rotWithShape="0">"#;
    let xml = pic_xml((0, 0, 96, 48), BLIP, STRETCH, RECT)
        .replace("<p:blipFill>", upright)
        .replace("<a:xfrm>", r#"<a:xfrm rot="1800000">"#);
    let drawn = plain(xml);
    let g = picture_group(&drawn);
    let [Item::Group(cut)] = g.items.as_slice() else {
        panic!("one cut group: {:?}", g.items);
    };
    assert!(cut.clip.is_some());
    let [Item::Group(turned)] = cut.items.as_slice() else {
        panic!("the upright picture");
    };
    assert_eq!(
        turned.transform,
        typecore_render::transform::upright_picture(30.0, 96.0, 48.0)
    );
}

/// PowerPoint 16.114 for Mac cut a picture whose line is sketched to the fill path it generates
/// from the stored geometry and drew its line along the outline path, whatever paths the
/// picture's own custom geometry held (`testing/powerpoint-probes/sketched-outlines`,
/// `sk-picture` and the same picture over a pentagon: the same page to the point).
#[test]
fn a_sketched_picture_draws_the_path_generated_from_the_stored_geometry() {
    let line = r#"<a:ln w="25400"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill><a:extLst><a:ext uri="{C807C97D-BFC1-408E-A445-0C87EB9F89A2}"><ask:lineSketchStyleProps xmlns:ask="http://schemas.microsoft.com/office/drawing/2018/sketchyshapes" sd="1219033472"><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><ask:type><ask:lineSketchCurved/></ask:type></ask:lineSketchStyleProps></a:ext></a:extLst></a:ln>"#;
    let custom = |path: &str| {
        format!(
            r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/><a:pathLst><a:path w="100" h="100">{path}<a:close/></a:path></a:pathLst></a:custGeom>{line}"#
        )
    };
    let triangle = custom(
        r#"<a:moveTo><a:pt x="50" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo>"#,
    );
    let square = custom(
        r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="0"/></a:lnTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo>"#,
    );
    let items = |sp_pr: &str| {
        let drawn = plain(pic_xml((0, 0, 384, 240), BLIP, STRETCH, sp_pr));
        let g = picture_group(&drawn);
        let [Item::Group(cut), Item::Path(stroke)] = g.items.as_slice() else {
            panic!("the cut picture then its line: {:?}", g.items);
        };
        (cut.clip.clone().expect("a clip").path, stroke.path.clone())
    };
    let (over_triangle, over_square) = (items(&triangle), items(&square));
    assert_eq!(over_triangle, over_square);
    // The generated paths are curves, the fill and the outline each of its own draws.
    let curved = |path: &Path| {
        path.elements()
            .iter()
            .any(|e| matches!(e, PathEl::CubicTo(..)))
    };
    assert!(curved(&over_triangle.0) && curved(&over_triangle.1));
    assert_ne!(over_triangle.0, over_triangle.1);
}

#[test]
fn the_line_is_drawn_over_the_picture_along_its_outline() {
    let line = r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:ln>"#;
    let drawn = plain(pic_xml(
        (0, 0, 96, 48),
        BLIP,
        STRETCH,
        &format!("{RECT}{line}"),
    ));
    let g = picture_group(&drawn);
    let [Item::Picture(_), Item::Path(stroke)] = g.items.as_slice() else {
        panic!("the picture then its line: {:?}", g.items);
    };
    assert!(stroke.fill.is_none());
    assert_eq!(stroke.stroke.as_ref().map(|s| s.width()), Some(4.0));
}

#[test]
fn an_outer_shadow_is_a_copy_behind_the_picture_and_the_picture_is_unfiltered() {
    let shadow = r#"<a:effectLst><a:outerShdw blurRad="127000" dist="50800" dir="5400000" algn="ctr" rotWithShape="0"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst>"#;
    let drawn = plain(pic_xml(
        (0, 0, 96, 96),
        BLIP,
        STRETCH,
        &format!("{RECT}{shadow}"),
    ));
    let g = picture_group(&drawn);
    let [Item::Group(copy), Item::Picture(_)] = g.items.as_slice() else {
        panic!("the shadow's copy, then the picture: {:?}", g.items);
    };
    assert!(copy.filter.is_some());
}

/// `f` rendered with `linked` as the files its links reach.
fn render_linked(f: &Fixture, linked: &LinkedFiles) -> Rendered {
    let options = RenderOptions {
        linked: Some(linked as &dyn LinkedSource),
        ..RenderOptions::default()
    };
    render_slide(&f.deck(), 0, &options).expect("a slide")
}

/// The fixture with `blip` linking `rIdL` to the external `target`.
fn linking(blip: &str, target: &str) -> Fixture {
    let mut f = fixture(pic_xml((0, 0, 96, 96), blip, STRETCH, RECT), plain_png());
    f.slide_rels.push(Relationship {
        id: "rIdL".into(),
        kind: RelKind::Image,
        target: RelTarget::External(target.into()),
    });
    f
}

/// The file bytes of each picture the picture's group draws.
fn image_bytes(drawn: &Rendered) -> Vec<Vec<u8>> {
    pictures(&picture_group(drawn).items)
        .into_iter()
        .filter_map(|picture| drawn.list.image(picture.image()))
        .map(|image| image.bytes.to_vec())
        .collect()
}

/// A link reaching a file draws that file, in place of an embedded copy of the same blip; a
/// link reaching none draws the embedded copy, and with none embedded PowerPoint's frame
/// (`testing/powerpoint-probes/pictures-text`, `links`, slides 2 to 6).
#[test]
fn a_linked_picture_draws_the_file_its_link_reaches() {
    let target = "../links/green.png";
    let green = encoded_png(
        4,
        2,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[30; 4 * 2 * 3],
    );
    let mut reached = LinkedFiles::new();
    reached.insert(target.into(), Arc::from(green.clone()));
    let none = LinkedFiles::new();

    let only = linking(r#"<a:blip r:link="rIdL"/>"#, target);
    let drawn = render_linked(&only, &reached);
    assert_eq!(image_bytes(&drawn), vec![green.clone()]);
    assert!(drawn.approximated.is_empty());
    let drawn = render_linked(&only, &none);
    assert!(
        pictures(&picture_group(&drawn).items).is_empty(),
        "the frame, no picture"
    );
    assert!(drawn.approximated.is_empty() && drawn.not_drawn.is_empty());

    let both = linking(r#"<a:blip r:embed="rIdP" r:link="rIdL"/>"#, target);
    assert_eq!(image_bytes(&render_linked(&both, &reached)), vec![green]);
    assert_eq!(image_bytes(&render_linked(&both, &none)), vec![plain_png()]);
}

/// The frame of an unreachable link: the white box with its black edge and the red cross
/// icon, keyed as the picture (`testing/powerpoint-probes/pictures-text`, `links`, slide 4).
#[test]
fn an_unreachable_link_draws_the_frame_in_the_pictures_group() {
    let f = linking(r#"<a:blip r:link="rIdL"/>"#, "missing.png");
    let drawn = render_linked(&f, &LinkedFiles::new());
    let group = picture_group(&drawn);
    assert_eq!(group.key.as_ref().map(|k| k.as_str()), Some("slide/0"));
    let red = Paint::Solid(ResolvedColor::new(Rgb::new(0xFF, 0, 0), 1.0));
    let reds: Vec<_> = group
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Path(p) if p.fill.as_ref().is_some_and(|f| f.paint == red) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(reds.len(), 18, "the cross's cells");
    // Each cell is one point square, inside the 14 by 16 pt icon 7 pt from the top left.
    let px = 96.0 / 72.0;
    for cell in reds {
        let points: Vec<_> = cell
            .path
            .elements()
            .iter()
            .filter_map(|e| match e {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => Some(*p),
                _ => None,
            })
            .collect();
        let (x0, x1) = points
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let (y0, y1) = points
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
        assert!(
            (x1 - x0 - px).abs() < 1e-9 && (y1 - y0 - px).abs() < 1e-9,
            "{x0} {x1} {y0} {y1}"
        );
        assert!(x0 >= 7.0 * px && x1 <= 21.0 * px && y0 >= 7.0 * px && y1 <= 23.0 * px);
    }
}

/// A blip whose SVG original is linked shows that link in place of its embedded file: the
/// linked SVG when the link reaches it, the frame when it does not
/// (`testing/powerpoint-probes/pictures-text`, `links`, slides 7 and 8).
#[test]
fn a_linked_svg_original_draws_its_link_in_place_of_the_embedded_file() {
    let blip = r#"<a:blip r:embed="rIdP"><a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:link="rIdL"/></a:ext></a:extLst></a:blip>"#;
    let f = linking(blip, "../links/green.svg");
    let drawn = render_linked(&f, &LinkedFiles::new());
    assert!(pictures(&picture_group(&drawn).items).is_empty());
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="#1EA03C"/></svg>"##;
    let mut reached = LinkedFiles::new();
    reached.insert("../links/green.svg".into(), Arc::from(&svg[..]));
    let drawn = render_linked(&f, &reached);
    assert_eq!(
        image_bytes(&drawn),
        vec![svg.to_vec()],
        "the linked SVG, not the PNG"
    );
}

#[test]
fn a_two_by_two_picture_draws_as_its_one_colour() {
    let drawn = render(&fixture(
        pic_xml((0, 0, 96, 96), BLIP, STRETCH, RECT),
        four_colour_png(),
    ));
    assert_eq!(
        crate::test_support::pixels_of(&drawn.list.images()[0]),
        vec![[128, 128, 128, 255]; 4]
    );
}

#[test]
fn a_picture_with_no_blip_or_no_box_draws_nothing() {
    let none = pic_xml((0, 0, 96, 96), "", STRETCH, RECT);
    assert_eq!(plain(none).list.items.len(), 1);
    let no_box = pic_xml((0, 0, 96, 96), BLIP, STRETCH, RECT).replace(
        r#"<a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm>"#,
        "",
    );
    assert_eq!(plain(no_box).list.items.len(), 1);
}

/// The pattern a slide's only shape paints its first path with.
fn first_pattern(drawn: &Rendered) -> typecore_draw::Pattern {
    fn find(items: &[Item]) -> Option<typecore_draw::Pattern> {
        items.iter().find_map(|item| match item {
            Item::Path(p) => match p.fill.as_ref().map(|f| &f.paint) {
                Some(Paint::Pattern(pattern)) => Some(pattern.as_ref().clone()),
                _ => None,
            },
            Item::Group(g) => find(&g.items),
            _ => None,
        })
    }
    find(&picture_group(drawn).items).expect("a pattern")
}

/// PowerPoint 16.113.4 tiles a picture (`p:pic`) as it tiles a shape's
/// picture fill: the two drew the same pixels in every case of
/// `testing/powerpoint-probes/picture-tile`, a 40 by 20 px picture at 3780
/// pixels per metre (96 dpi) tiling a 384 by 288 px frame. Each case's tile
/// size and where a tile starts, in px from the frame's corner, are those
/// readings.
#[test]
fn a_picture_tiles_as_a_shapes_picture_fill_does() {
    let picture = || crate::test_support::png(40, 20, 8, 2, Some(3780));
    for (attrs, size, start) in [
        (
            r#"tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="tl""#,
            (40.0, 20.0),
            (0.0, 0.0),
        ),
        (
            r#"tx="0" ty="0" sx="50000" sy="50000" flip="none" algn="tl""#,
            (20.0, 10.0),
            (0.0, 0.0),
        ),
        (
            r#"tx="114300" ty="57150" sx="100000" sy="100000" flip="none" algn="tl""#,
            (40.0, 20.0),
            (12.0, 6.0),
        ),
        (
            r#"tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="ctr""#,
            (40.0, 20.0),
            (12.0, 14.0),
        ),
        (
            r#"tx="0" ty="0" sx="100000" sy="100000" flip="xy" algn="tl""#,
            (80.0, 40.0),
            (0.0, 0.0),
        ),
        (
            r#"tx="0" ty="0" sx="200000" sy="50000" flip="none" algn="br""#,
            (80.0, 10.0),
            (64.0, 8.0),
        ),
    ] {
        let tile = format!("<a:tile {attrs}/>");
        let pic = render(&fixture(
            pic_xml((0, 0, 384, 288), BLIP, &tile, RECT),
            picture(),
        ));
        let fill = format!(r#"<a:blipFill rotWithShape="1">{BLIP}{tile}</a:blipFill>"#);
        let sp = render(&fixture(
            crate::test_support::rect_shape(2, (0, 0, 384, 288), "", &fill),
            picture(),
        ));
        let (a, b) = (first_pattern(&pic), first_pattern(&sp));
        assert_eq!(a, b, "{attrs}");
        let t = a.tile();
        assert!(
            (t.width - size.0).abs() < 1e-9 && (t.height - size.1).abs() < 1e-9,
            "{attrs}: {t:?}"
        );
        let origin = a.transform.apply(typecore_draw::Point::new(t.x, t.y));
        let phase = (origin.x.rem_euclid(size.0), origin.y.rem_euclid(size.1));
        assert!(
            (phase.0 - start.0).abs() < 1e-6 && (phase.1 - start.1).abs() < 1e-6,
            "{attrs}: a tile starts at {phase:?}"
        );
    }
}
