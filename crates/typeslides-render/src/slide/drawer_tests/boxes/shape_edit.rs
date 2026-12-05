//! Shape editing answers on the slide: point editing and merge contours of a drawn element,
//! the handles of a text warp, and a picture's crop.

use typecore_draw::Point;
use typecore_model::geometry::{MergeOp, NodeKind, merge};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use crate::slide::drawer_tests::text::Fonts;
use crate::slide::{RenderOptions, Rendered, render_slide};
use crate::test_support::{Fixture, four_colour_png, rect_shape};
use typecore_render::boxes::edit::ElementFrame;
use typecore_render::boxes::{shape_edit::CropFit, shape_edit::CropRect};

const E: f64 = 9525.0;

fn close(a: Point, b: (f64, f64)) -> bool {
    (a.x - b.0).abs() < 1e-6 && (a.y - b.1).abs() < 1e-6
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn drawn(fixture: Fixture, fonts: Option<&Fonts>) -> Rendered {
    let options = fonts.map_or_else(RenderOptions::default, Fonts::options);
    render_slide(
        &fixture.deck(),
        0,
        &RenderOptions {
            edit_geometry: true,
            ..options
        },
    )
    .expect("a slide")
}

/// A 400 by 200 px shape at the origin, turned by `xfrm`, holding one run of text in a body
/// warped by `warp`.
fn warped(xfrm: &str, warp: &str) -> String {
    rect_shape(2, (0, 0, 400, 200), "", "")
        .replace("<a:xfrm>", &format!("<a:xfrm {xfrm}>"))
        .replace(
            "</p:sp>",
            &format!(
                r#"<p:txBody><a:bodyPr>{warp}</a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Warped</a:t></a:r></a:p></p:txBody></p:sp>"#
            ),
        )
}

#[test]
fn a_warp_handle_stands_on_the_path_the_words_bend_onto() {
    let fonts = Fonts::new();
    let fixture = |xfrm: &str| Fixture {
        slide: warped(
            xfrm,
            r#"<a:prstTxWarp prst="textArchUp"><a:avLst/></a:prstTxWarp>"#,
        ),
        ..Fixture::default()
    };
    let r = drawn(fixture(""), Some(&fonts));
    let e = &r.elements[0];
    let handles = e.warp_handles();
    assert_eq!(handles.len(), 1);
    // `textArchUp` at its default angle (180 degrees) has its handle at the left end of the
    // arch, the middle of the body frame's left edge: a warp bends the words over the whole
    // box, its insets only narrowing the lines it wraps. PowerPoint 16.114 draws it there, and
    // `textWave1`'s two at the left edge a quarter of the way down at its default and at the
    // bottom edge's middle (`testing/powerpoint-probes/shape-editing`, warp handles).
    assert!(close(handles[0].at, (0.0, 100.0)), "{:?}", handles[0].at);
    // Dragged to the top of the frame, the angle is a quarter turn on: 270 degrees.
    let adjust = e.warp_adjust_to(0, Point::new(200.0, 0.0)).unwrap();
    assert!((adjust["adj"] - 16_200_000.0).abs() < 2.0, "{adjust:?}");
    // Turned with its shape.
    let turned = drawn(fixture(r#"rot="10800000""#), Some(&fonts));
    let at = turned.elements[0].warp_handles()[0].at;
    assert!(close(at, (400.0, 100.0)), "{at:?}");
    // A flip mirrors the shape and not its words: the warp's handle stays at the words' left.
    let flipped = drawn(fixture(r#"flipH="1""#), Some(&fonts));
    let at = flipped.elements[0].warp_handles()[0].at;
    assert!(close(at, (0.0, 100.0)), "{at:?}");
}

#[test]
fn a_body_with_no_warp_has_no_warp_handles() {
    let fonts = Fonts::new();
    let r = drawn(
        Fixture {
            slide: warped("", ""),
            ..Fixture::default()
        },
        Some(&fonts),
    );
    assert!(r.elements[0].warp.is_none());
    assert!(r.elements[0].warp_handles().is_empty());
}

#[test]
fn an_elements_edit_path_stands_where_it_is_drawn() {
    let r = drawn(
        Fixture {
            slide: rect_shape(2, (100, 50, 200, 100), "", "")
                .replace(r#"prst="rect""#, r#"prst="ellipse""#)
                .replace("<a:xfrm>", r#"<a:xfrm rot="5400000">"#),
            ..Fixture::default()
        },
        None,
    );
    let e = &r.elements[0];
    let path = e.edit_path().unwrap();
    assert_eq!((path.width, path.height), (200.0 * E, 100.0 * E));
    let nodes = path.nodes();
    assert!(nodes.iter().all(|n| n.kind == NodeKind::Smooth));
    // The left vertex of the box, turned a quarter about the centre (200, 100), stands at the
    // top of the drawn ellipse.
    let at = e
        .emu_to_slide()
        .apply(Point::new(nodes[0].point.0, nodes[0].point.1));
    assert!(close(at, (200.0, 0.0)), "{at:?}");
}

#[test]
fn drawn_squares_merge_where_they_stand() {
    let r = drawn(
        Fixture {
            slide: format!(
                "{}{}",
                rect_shape(2, (0, 0, 100, 100), "", ""),
                rect_shape(3, (50, 50, 100, 100), "", "")
            ),
            ..Fixture::default()
        },
        None,
    );
    let shapes: Vec<_> = r.elements.iter().map(|e| e.merge_contours()).collect();
    let out = merge(&shapes, MergeOp::Intersect).unwrap();
    assert_eq!(out.len(), 1);
    assert!(near(out[0].x, 50.0 * E) && near(out[0].y, 50.0 * E));
    assert!(near(out[0].path.width, 50.0 * E) && near(out[0].path.height, 50.0 * E));
}

/// A 200 by 100 px picture at (100, 100) of a 2 by 2 px image, its blip fill stating
/// `src_rect` (the attributes of `a:srcRect`).
fn picture(src_rect: &str) -> Rendered {
    let pic = format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="p"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdP"/><a:srcRect {src_rect}/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{x}" y="{x}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
        x = 100 * 9525,
        w = 200 * 9525,
        h = 100 * 9525
    );
    drawn(
        Fixture {
            slide: pic,
            assets: vec![("media/four.png".into(), four_colour_png())],
            slide_rels: vec![Relationship {
                id: "rIdP".into(),
                kind: RelKind::Image,
                target: RelTarget::Asset("media/four.png".into()),
            }],
            ..Fixture::default()
        },
        None,
    )
}

#[test]
fn a_cropped_picture_answers_where_the_whole_picture_stands() {
    let r = picture(r#"l="25000" r="25000""#);
    let e = &r.elements[0];
    let crop = e.crop.unwrap();
    assert_eq!(crop.src.written(), [25_000, 0, 25_000, 0]);
    assert_eq!(crop.image, Some((2.0, 2.0)));
    let corners = e.picture_corners().unwrap();
    for (c, want) in
        corners
            .iter()
            .zip([(0.0, 100.0), (400.0, 100.0), (400.0, 200.0), (0.0, 200.0)])
    {
        assert!(close(*c, want), "{corners:?}");
    }
}

#[test]
fn a_crop_handle_moves_the_frame_and_keeps_the_picture() {
    let r = picture(r#"l="25000" r="25000""#);
    let e = &r.elements[0];
    let corners = e.picture_corners().unwrap();
    // The left crop handle dragged 50 px left: the frame grows, the picture stays, as a crop set
    // through PowerPoint 16.114's scripting moved the frame's edge and kept the picture.
    let frame = ElementFrame {
        x: 50.0,
        width: 250.0,
        ..e.frame
    };
    let src = e.crop_for(&frame, corners).unwrap();
    assert!(
        near(src.left, 0.125) && near(src.right, 0.25) && near(src.top, 0.0),
        "{src:?}"
    );
    // The picture dragged 40 px right inside the unchanged frame.
    let moved = corners.map(|p| Point::new(p.x + 40.0, p.y));
    let src = e.crop_for(&e.frame, moved).unwrap();
    assert!(near(src.left, 0.15) && near(src.right, 0.35), "{src:?}");
}

#[test]
fn fill_covers_the_frame_and_fit_shows_the_whole_picture() {
    let r = picture("");
    let e = &r.elements[0];
    // A square picture in a 2:1 frame: PowerPoint 16.114's 「채우기」 wrote t="25000" b="25000"
    // and its 「맞춤」 l="-50000" r="-50000", the frame unchanged
    // (`testing/powerpoint-probes/shape-editing`, crop fill and fit).
    assert_eq!(
        e.crop_fitted(CropFit::Fill),
        Some(CropRect {
            left: 0.0,
            top: 0.25,
            right: 0.0,
            bottom: 0.25
        })
    );
    assert_eq!(
        e.crop_fitted(CropFit::Fit),
        Some(CropRect {
            left: -0.5,
            top: 0.0,
            right: -0.5,
            bottom: 0.0
        })
    );
}
