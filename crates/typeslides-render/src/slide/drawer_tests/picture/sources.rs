//! Pictures drawn from what a blip holds (colour effects, SVG originals,
//! metafiles), OLE previews and control pictures.

use std::io::Cursor;
use std::slice;
use std::sync::Arc;

use image::ExtendedColorType;
use image::codecs::webp::WebPEncoder;
use typecore_draw::{Affine, ImageFormat, Item, Paint, Rect, SvgOrigin};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typeslides_model::schema::p;

use super::*;
use crate::ole::OLE_WITHOUT_PREVIEW;
use crate::slide::{RenderOptions, render_slide};
use crate::test_support::{Fixture, encoded_png, rect_shape};
use tiff::encoder::{TiffEncoder, colortype};
use typecore_draw::Group;

/// The group a picture's blip effects ride: the picture's only item.
fn inner(drawn: &Rendered) -> &Group {
    match picture_group(drawn).items.as_slice() {
        [Item::Group(g)] => g,
        other => panic!("one inner group: {other:?}"),
    }
}

#[test]
fn blip_effects_ride_a_group_round_the_picture_with_its_alpha() {
    let grey = r#"<a:blip r:embed="rIdP"><a:alphaModFix amt="50000"/><a:grayscl/></a:blip>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), grey, STRETCH, RECT));
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    let g = inner(&drawn);
    assert!(g.filter.is_some());
    assert_eq!(g.opacity.get(), 0.5);
    let [Item::Picture(p)] = g.items.as_slice() else {
        panic!("the picture");
    };
    assert_eq!(p.opacity.get(), 1.0);
}

#[test]
fn the_frames_effects_and_the_blips_chain_apart() {
    let grey = r#"<a:blip r:embed="rIdP"><a:grayscl/></a:blip>"#;
    let glow =
        r#"<a:effectLst><a:glow rad="127000"><a:srgbClr val="FFFFFF"/></a:glow></a:effectLst>"#;
    let drawn = plain(pic_xml(
        (0, 0, 96, 96),
        grey,
        STRETCH,
        &format!("{RECT}{glow}"),
    ));
    let [Item::Group(frame_filter), over] = picture_group(&drawn).items.as_slice() else {
        panic!("the picture over the frame's glow");
    };
    assert!(frame_filter.filter.is_some());
    assert_eq!(frame_filter.items, slice::from_ref(over));
    let Item::Group(blip) = over else {
        panic!("the blip's group");
    };
    assert!(blip.filter.is_some());
    assert_ne!(blip.filter, frame_filter.filter);
}

#[test]
fn a_tiled_pictures_effects_recolour_each_tile() {
    let grey = r#"<a:blip r:embed="rIdP"><a:grayscl/></a:blip>"#;
    let tile = r#"<a:tile sx="50000" sy="50000"/>"#;
    let drawn = plain(pic_xml((0, 0, 96, 96), grey, tile, RECT));
    let [Item::Path(rect)] = picture_group(&drawn).items.as_slice() else {
        panic!("one tiled rectangle");
    };
    let Some(Paint::Pattern(pattern)) = rect.fill.as_ref().map(|f| &f.paint) else {
        panic!("a pattern fill");
    };
    assert!(
        pattern
            .items
            .iter()
            .all(|i| matches!(i, Item::Group(g) if g.filter.is_some()))
    );
}

/// A colour change on a decodable picture is keyed on its own pixels: the
/// display list holds the keyed pixels and no filter repeats the key. A
/// picture whose bytes do not decode keeps the filter.
#[test]
fn a_colour_change_is_keyed_on_the_source_pixels_not_filtered() {
    let change = r#"<a:blip r:embed="rIdP"><a:clrChange><a:clrFrom><a:srgbClr val="FF0000"/></a:clrFrom><a:clrTo><a:srgbClr val="00FFFF"/></a:clrTo></a:clrChange></a:blip>"#;
    let source = encoded_png(
        2,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[255, 0, 0, 0, 0, 255],
    );
    let drawn = render(&fixture(
        pic_xml((0, 0, 96, 48), change, STRETCH, RECT),
        source,
    ));
    assert!(matches!(
        picture_group(&drawn).items.as_slice(),
        [Item::Picture(_)]
    ));
    assert_eq!(
        crate::test_support::pixels_of(&drawn.list.images()[0]),
        vec![[0, 255, 255, 255], [0, 0, 255, 255]]
    );
    // A PNG header with no pixels: the key is filtered on the drawn pixels.
    let undecodable = crate::test_support::png(2, 1, 8, 2, None);
    let drawn = render(&fixture(
        pic_xml((0, 0, 96, 48), change, STRETCH, RECT),
        undecodable,
    ));
    assert!(inner(&drawn).filter.is_some());
}

/// A picture whose blip carries the SVG original `svg` related as `rIdS`
/// beside the raster `rIdP`.
fn svg_fixture(svg: &str, raster: Vec<u8>) -> Fixture {
    let blip = r#"<a:blip r:embed="rIdP"><a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rIdS"/></a:ext></a:extLst></a:blip>"#;
    let mut f = fixture(pic_xml((0, 0, 96, 72), blip, STRETCH, RECT), raster);
    f.assets
        .push(("media/s.svg".into(), svg.as_bytes().to_vec()));
    f.slide_rels.push(Relationship {
        id: "rIdS".into(),
        kind: RelKind::Image,
        target: RelTarget::Asset("media/s.svg".into()),
    });
    f
}

#[test]
fn an_svg_original_is_drawn_without_its_focal_radius_and_cut_to_its_box() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"><radialGradient id="g" gradientUnits="userSpaceOnUse" cx="200" cy="150" r="40" fx="224" fy="150" fr="10" spreadMethod="repeat"><stop offset="0" stop-color="#d81b60"/><stop offset="1" stop-color="#1e88e5"/></radialGradient><rect width="400" height="300" fill="url(#g)"/></svg>"##;
    let drawn = render(&svg_fixture(svg, plain_png()));
    let image = &drawn.list.images()[0];
    assert_eq!(image.format, ImageFormat::Svg(SvgOrigin::Blip));
    assert_eq!((image.width, image.height), (400, 300));
    let text = String::from_utf8(image.bytes.to_vec()).expect("UTF-8");
    assert!(!text.contains("fr="), "{text}");
    assert!(text.contains(r#"fx="224""#) && text.contains(r#"r="40""#));
    let [Item::Group(cut)] = picture_group(&drawn).items.as_slice() else {
        panic!("the picture cut to its box");
    };
    let clip = cut.clip.as_ref().expect("a clip");
    assert_eq!(
        typecore_render::fill::tight_bounds(&clip.path),
        Rect::new(0.0, 0.0, 96.0, 72.0)
    );
}

/// The raster beside an SVG original is never drawn in its place: PowerPoint 16.114 shows the box
/// of a picture that cannot be shown where the file does not read, and nothing where it is a
/// document of another kind (`testing/powerpoint-probes/svg-roots`).
#[test]
fn an_svg_original_is_the_picture_whatever_its_file_holds() {
    let picture = |svg: &str| {
        let drawn = render(&svg_fixture(svg, plain_png()));
        assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
        drawn.list.images().first().cloned()
    };
    for unread in ["not a picture", "<html><body><svg/>"] {
        let drawn = picture(unread).expect("a picture");
        assert_eq!(drawn.format, ImageFormat::Unread, "{unread}");
    }
    assert_eq!(picture("<html/>"), None);
    let small = picture("<svg/>").expect("a picture");
    assert_eq!(small.format, ImageFormat::Svg(SvgOrigin::Blip));
    assert_eq!((small.width, small.height), (500, 500));
}

#[test]
fn a_linked_svg_draws_the_embedded_raster() {
    let blip = r#"<a:blip r:embed="rIdP"><a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:link="rIdL"/></a:ext></a:extLst></a:blip>"#;
    let drawn = plain(pic_xml((0, 0, 96, 72), blip, STRETCH, RECT));
    assert_eq!(drawn.list.images()[0].format, ImageFormat::Png);
    assert!(drawn.approximated.is_empty());
}

fn vector_metafile() -> Vec<u8> {
    crate::typecore_dir::read("fixtures/vector-metafile.emf")
}

#[test]
fn a_vector_metafile_draws_as_the_svg_its_records_play() {
    let drawn = render(&fixture(
        pic_xml((0, 0, 192, 96), BLIP, STRETCH, RECT),
        vector_metafile(),
    ));
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    let image = &drawn.list.images()[0];
    assert_eq!(image.format, ImageFormat::Svg(SvgOrigin::Metafile));
    assert!(image.bytes.starts_with(b"<svg") || image.bytes.windows(4).any(|w| w == b"<svg"));
    // The same metafile draws the same items.
    let again = render(&fixture(
        pic_xml((0, 0, 192, 96), BLIP, STRETCH, RECT),
        vector_metafile(),
    ));
    assert_eq!(drawn, again);
}

#[test]
fn a_tiff_and_a_webp_picture_are_placed_from_their_headers() {
    let mut tiff = Cursor::new(Vec::new());
    TiffEncoder::new(&mut tiff)
        .expect("an encoder")
        .write_image::<colortype::RGB8>(2, 1, &[0, 255, 0, 0, 0, 255])
        .expect("a TIFF");
    let mut webp = Vec::new();
    WebPEncoder::new_lossless(&mut webp)
        .encode(
            &[0, 255, 0, 255, 0, 0, 255, 255],
            2,
            1,
            ExtendedColorType::Rgba8,
        )
        .expect("a WebP");
    for (bytes, format) in [
        (tiff.into_inner(), ImageFormat::Tiff),
        (webp, ImageFormat::Webp),
    ] {
        let drawn = render(&fixture(
            pic_xml((0, 0, 96, 96), BLIP, STRETCH, RECT),
            bytes,
        ));
        assert!(
            drawn.not_drawn.is_empty(),
            "{format:?}: {:?}",
            drawn.not_drawn
        );
        let image = &drawn.list.images()[0];
        assert_eq!((image.format, image.width, image.height), (format, 2, 1));
    }
}

#[test]
fn a_file_no_reader_reads_is_carried_as_an_unread_picture() {
    // An EMF header and nothing an interpreter can play or lift: the picture element carries
    // the file as an unread picture over its frame, which a raster draws as a white box, as
    // PowerPoint 16.114 draws a picture part whose header does not read (measured).
    let mut emf = vec![1, 0, 0, 0];
    emf.extend_from_slice(&[0; 36]);
    emf.extend_from_slice(b" EMF");
    emf.extend_from_slice(&[0; 44]);
    let drawn = render(&fixture(pic_xml((0, 0, 96, 96), BLIP, STRETCH, RECT), emf));
    assert_eq!(drawn.list.items.len(), 2, "the background and the picture");
    let images = drawn.list.images();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].format, ImageFormat::Unread);
    // The raster that draws the box reports it; the drawing itself leaves nothing undrawn.
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
}

#[test]
fn a_metafile_fill_carries_the_played_picture() {
    let shape = crate::test_support::rect_shape(
        2,
        (0, 0, 192, 96),
        "",
        r#"<a:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#,
    );
    let drawn = render(&fixture(shape, vector_metafile()));
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    assert_eq!(
        drawn.list.images()[0].format,
        ImageFormat::Svg(SvgOrigin::Metafile)
    );
}

/// A graphic frame at 10, 20 of 96 by 48 px holding an OLE object, with
/// `preview` inside it.
fn ole_frame(preview: &str) -> String {
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Object"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="95250" y="190500"/><a:ext cx="914400" cy="457200"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj name="Object" progId="Paint.Picture"><p:embed/>{preview}</p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"#
    )
}

#[test]
fn an_ole_frame_draws_its_preview_at_the_frames_box() {
    // The preview states its own box elsewhere; the frame's is drawn.
    let preview = pic_xml((300, 300, 16, 12), BLIP, STRETCH, RECT);
    let drawn = plain(ole_frame(&preview));
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    let g = picture_group(&drawn);
    assert_eq!(g.transform, Affine::translate(10.0, 20.0));
    assert_eq!(
        pictures(&g.items)[0].dest(),
        Rect::new(0.0, 0.0, 96.0, 48.0)
    );
}

#[test]
fn an_ole_frame_with_no_preview_draws_nothing() {
    let drawn = plain(ole_frame(""));
    assert_eq!(drawn.list.items.len(), 1, "the background alone");
    assert!(drawn.not_drawn.is_empty());
    assert_eq!(drawn.approximated[0].what, OLE_WITHOUT_PREVIEW);
}

#[test]
fn an_activex_controls_preview_picture_is_drawn_over_the_shape_tree() {
    let f = fixture(String::new(), plain_png());
    let mut deck = f.deck();
    let controls: p::ControlList = crate::test_support::xml(&format!(
        r#"<p:controls><p:control spid="3" name="CheckBox1" r:id="rIdC">{}</p:control></p:controls>"#,
        pic_xml((30, 40, 16, 16), BLIP, STRETCH, RECT)
    ));
    if let Some(c_sld) = Arc::make_mut(&mut deck.slides[0])
        .slide
        .c_sld
        .as_deref_mut()
    {
        c_sld.controls = Some(Box::new(controls));
    }
    let drawn = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
    let g = picture_group(&drawn);
    assert_eq!(g.key.as_ref().map(|k| k.as_str()), Some("slide/c0"));
    assert_eq!(g.transform, Affine::translate(30.0, 40.0));
}

/// A keyed picture's decoded pixels live in the display list drawn and
/// nowhere else: drawing the slide again holds one image again, and no
/// copy is kept between drawings.
#[test]
fn drawing_a_keyed_picture_again_holds_one_image_each_time() {
    let change = r#"<a:blip r:embed="rIdP"><a:clrChange><a:clrFrom><a:srgbClr val="FF0000"/></a:clrFrom><a:clrTo><a:srgbClr val="00FFFF"/></a:clrTo></a:clrChange></a:blip>"#;
    let source = encoded_png(
        2,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[255, 0, 0, 0, 0, 255],
    );
    let deck = fixture(pic_xml((0, 0, 96, 48), change, STRETCH, RECT), source).deck();
    let first = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
    for _ in 0..8 {
        let again = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
        assert_eq!(again.list.images().len(), 1);
        assert_eq!(again.list.images(), first.list.images());
    }
}

/// How many pictures among `items` ride a group carrying a filter, inside
/// groups and inside the patterns paths are painted with.
fn filtered_pictures(items: &[Item], in_filter: bool) -> usize {
    items
        .iter()
        .map(|item| match item {
            Item::Picture(_) => usize::from(in_filter),
            Item::Group(g) => filtered_pictures(&g.items, in_filter || g.filter.is_some()),
            Item::Path(p) => match p.fill.as_ref().map(|f| &f.paint) {
                Some(Paint::Pattern(pattern)) => filtered_pictures(&pattern.items, in_filter),
                _ => 0,
            },
            Item::Glyphs(_) | Item::Warp(_) => 0,
        })
        .sum()
}

/// PowerPoint 16.113.4 draws a blip's grey scale on a shape's picture fill,
/// stretched or tiled, and on a slide background's, stretched or tiled, as on
/// a picture (`testing/powerpoint-probes/blip-fill-effects/readings.json`).
#[test]
fn a_shapes_and_a_backgrounds_picture_fill_take_their_blips_effects() {
    let grey = r#"<a:blip r:embed="rIdP"><a:grayscl/></a:blip>"#;
    let tile = r#"<a:tile tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="tl"/>"#;
    for mode in [STRETCH, tile] {
        let fill = format!(r#"<a:blipFill rotWithShape="1">{grey}{mode}</a:blipFill>"#);
        let drawn = plain(rect_shape(2, (10, 10, 96, 72), "", &fill));
        assert!(
            filtered_pictures(&drawn.list.items, false) > 0,
            "shape {mode}: {:?}",
            drawn.list.items
        );
        let mut f = fixture(String::new(), plain_png());
        f.slide_bg = format!("<p:bg><p:bgPr>{fill}<a:effectLst/></p:bgPr></p:bg>");
        let drawn = render(&f);
        assert!(
            filtered_pictures(&drawn.list.items, false) > 0,
            "background {mode}: {:?}",
            drawn.list.items
        );
    }
}
