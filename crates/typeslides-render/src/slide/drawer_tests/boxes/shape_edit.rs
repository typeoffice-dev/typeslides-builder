//! Shape editing answers on the slide: point editing and merge contours of a drawn element,
//! the handles of a text warp, and a picture's crop, answered and drawn before it is built.

use std::collections::BTreeMap;

use typecore_draw::{Affine, Group, Item, Point, Rect};
use typecore_model::geometry::{MergeOp, NodeKind, merge};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use crate::slide::drawer_tests::text::Fonts;
use crate::slide::{RenderOptions, Rendered, render_composing, render_slide};
use crate::test_support::{Fixture, four_colour_png, rect_shape};
use typecore_render::boxes::edit::{ElementFrame, FilledPicture};
use typecore_render::boxes::{shape_edit::CropFit, shape_edit::CropRect};
use typecore_render::element_style::{Composing, CropShown};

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
fn a_warps_outline_is_the_path_its_values_bend_the_words_onto() {
    let fonts = Fonts::new();
    let r = drawn(
        Fixture {
            slide: warped(
                "",
                r#"<a:prstTxWarp prst="textArchUp"><a:avLst/></a:prstTxWarp>"#,
            ),
            ..Fixture::default()
        },
        Some(&fonts),
    );
    let e = &r.elements[0];
    let ends = |adj: f64| {
        let outline = e.warp_outline_with(&[("adj".to_string(), adj)].into());
        let [part] = outline.as_slice() else {
            panic!("one path: {outline:?}")
        };
        assert!(!part.closed);
        (part.points[0], *part.points.last().unwrap())
    };
    // The default arch runs from the middle of the box's left edge over its top to the right's.
    let (start, end) = ends(10_800_000.0);
    assert!(close(start, (0.0, 100.0)), "{start:?}");
    assert!(close(end, (400.0, 100.0)), "{end:?}");
    // At 270 degrees it goes all the way round from the middle of the top edge.
    let (start, end) = ends(16_200_000.0);
    assert!(close(start, (200.0, 0.0)), "{start:?}");
    assert!(close(end, (200.0, 0.0)), "{end:?}");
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
    assert!(r.elements[0].warp_outline_with(&BTreeMap::new()).is_empty());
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
    picture_turned("", src_rect)
}

/// [`picture`] with `xfrm`, the attributes of its `a:xfrm` that turn and mirror it.
fn picture_turned(xfrm: &str, src_rect: &str) -> Rendered {
    drawn(pictured(xfrm, src_rect), None)
}

/// The slide of [`picture_turned`].
fn pictured(xfrm: &str, src_rect: &str) -> Fixture {
    pictured_in(xfrm, src_rect, "")
}

/// [`pictured`] with `fill_rect`, the attributes of the `a:fillRect` its picture is stretched to.
fn pictured_in(xfrm: &str, src_rect: &str, fill_rect: &str) -> Fixture {
    let pic = format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="p"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdP"/><a:srcRect {src_rect}/><a:stretch><a:fillRect {fill_rect}/></a:stretch></p:blipFill><p:spPr><a:xfrm {xfrm}><a:off x="{x}" y="{x}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
        x = 100 * 9525,
        w = 200 * 9525,
        h = 100 * 9525
    );
    with_image(pic)
}

/// The slide that holds `slide`, whose `rIdP` names a 2 by 2 px image.
fn with_image(slide: String) -> Fixture {
    Fixture {
        slide,
        assets: vec![("media/four.png".into(), four_colour_png())],
        slide_rels: vec![Relationship {
            id: "rIdP".into(),
            kind: RelKind::Image,
            target: RelTarget::Asset("media/four.png".into()),
        }],
        ..Fixture::default()
    }
}

/// The slide of a 200 by 100 px ellipse at (100, 100) filled with the image of [`with_image`],
/// `laid` the elements after its blip.
fn filled(xfrm: &str, laid: &str) -> Fixture {
    let fill = format!(r#"<a:blipFill><a:blip r:embed="rIdP"/>{laid}</a:blipFill>"#);
    with_image(
        rect_shape(2, (100, 100, 200, 100), "", &fill)
            .replace(r#"prst="rect""#, r#"prst="ellipse""#)
            .replace("<a:xfrm>", &format!("<a:xfrm {xfrm}>")),
    )
}

/// The only element of `fixture` drawn as `shown` rather than as its deck states it, and its
/// group.
fn cropping(fixture: Fixture, shown: CropShown) -> (Rendered, Group) {
    let deck = fixture.deck();
    let composing = Composing {
        key: "slide/0",
        cell: None,
        edits: &[],
        refit: false,
        crop: Some(shown),
    };
    let options = RenderOptions {
        edit_geometry: true,
        ..RenderOptions::default()
    };
    let r = render_composing(&deck, 0, &composing, &options)
        .expect("a drawing")
        .expect("the picture");
    let group = match r.list.items.as_slice() {
        [Item::Group(group)] => group.clone(),
        other => panic!("{other:?}"),
    };
    (r, group)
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

/// The place in the whole picture `r` draws at the page point `p`.
fn place(r: &Rendered, p: (f64, f64)) -> Option<(f64, f64)> {
    r.elements[0].picture_place(Point::new(p.0, p.1))
}

fn at(place: Option<(f64, f64)>, want: (f64, f64)) -> bool {
    place.is_some_and(|(u, v)| near(u, want.0) && near(v, want.1))
}

#[test]
fn a_page_point_answers_its_place_in_the_whole_picture() {
    // Half of the picture's width is shown: its middle.
    let cropped = picture(r#"l="25000" r="25000""#);
    assert!(at(place(&cropped, (100.0, 100.0)), (0.25, 0.0)));
    assert!(at(place(&cropped, (200.0, 150.0)), (0.5, 0.5)));
    assert_eq!(place(&cropped, (99.0, 150.0)), None);
    // A crop reaching past the picture leaves the left third of the box empty.
    let past = picture(r#"l="-50000""#);
    assert_eq!(place(&past, (130.0, 150.0)), None);
    assert!(at(place(&past, (100.0 + 400.0 / 3.0, 150.0)), (0.5, 0.5)));
}

#[test]
fn a_turned_and_mirrored_picture_answers_the_place_drawn_there() {
    // The quarter across and down from the top left, mirrored to the top right of the box and
    // turned a quarter clockwise about its centre (200, 150).
    let turned = picture_turned(r#"rot="5400000" flipH="1""#, "");
    assert!(at(place(&turned, (225.0, 200.0)), (0.25, 0.25)));
    assert_eq!(place(&turned, (110.0, 150.0)), None);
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

/// The frame `r`'s picture has once its crop is taken off: its place, its size and its turn.
fn uncropped(r: &Rendered) -> [f64; 5] {
    let f = r.elements[0].uncropped_frame().expect("a frame");
    [f.x, f.y, f.width, f.height, f.rotation]
}

fn all_near(a: [f64; 5], b: [f64; 5]) -> bool {
    a.iter().zip(b).all(|(a, b)| near(*a, b))
}

#[test]
fn a_picture_without_its_crop_stands_where_the_whole_of_it_was_drawn() {
    // Half of a 400 px picture is shown, a quarter cut on either side.
    let cropped = picture(r#"l="25000" r="25000""#);
    assert_eq!(
        cropped.elements[0].picture_box(),
        Some(Rect::new(-100.0, 0.0, 400.0, 100.0))
    );
    assert!(all_near(
        uncropped(&cropped),
        [0.0, 100.0, 400.0, 100.0, 0.0]
    ));
    // A crop reaching past the picture gives a frame inside the present one.
    let past = picture(r#"l="-50000""#);
    let width = 400.0 / 3.0;
    assert!(all_near(
        uncropped(&past),
        [300.0 - width, 100.0, width, 100.0, 0.0]
    ));
    // Mirrored, what is cut at the picture's right stands at the left of the page.
    let mirrored = picture_turned(r#"flipH="1""#, r#"l="20000" r="30000""#);
    assert!(all_near(
        uncropped(&mirrored),
        [-20.0, 100.0, 400.0, 100.0, 0.0]
    ));
    // Turned a quarter clockwise, the picture's left half lies above the frame: the centre of
    // the whole is 100 px higher.
    let turned = picture_turned(r#"rot="5400000""#, r#"l="50000""#);
    assert!(all_near(uncropped(&turned), [0.0, 0.0, 400.0, 100.0, 90.0]));
}

#[test]
fn a_picture_that_fills_a_part_of_its_frame_keeps_that_part_without_its_crop() {
    // The left fifth of the frame stays free.
    let whole = drawn(pictured_in("", "", r#"l="20000""#), None);
    assert!(all_near(
        uncropped(&whole),
        [100.0, 100.0, 200.0, 100.0, 0.0]
    ));
    let cropped = drawn(pictured_in("", r#"l="50000""#, r#"l="20000""#), None);
    assert!(all_near(
        uncropped(&cropped),
        [-100.0, 100.0, 400.0, 100.0, 0.0]
    ));
}

#[test]
fn a_picture_is_drawn_in_a_crop_its_deck_does_not_hold() {
    // The left crop handle of a picture cut by a quarter on either side dragged 50 px right.
    let frame = ElementFrame {
        x: 150.0,
        y: 100.0,
        width: 150.0,
        height: 100.0,
        ..ElementFrame::default()
    };
    let src = CropRect {
        left: 0.375,
        right: 0.25,
        ..CropRect::default()
    };
    let shown = |hidden| {
        let shown = CropShown { frame, src, hidden };
        cropping(pictured("", r#"l="25000" r="25000""#), shown)
    };
    let (_, visible) = shown(false);
    let (r, group) = shown(true);
    assert_eq!(group.transform, Affine::translate(150.0, 100.0));
    // The parts cut off, the whole picture drawn where it stands, lie under the visible part.
    let [Item::Group(cut), rest @ ..] = group.items.as_slice() else {
        panic!("{group:?}");
    };
    assert_eq!(rest, visible.items);
    assert!(cut.filter.is_some() && cut.clip.is_some());
    match cut.items.as_slice() {
        [Item::Picture(whole)] => {
            assert_eq!(whole.dest(), Rect::new(-150.0, 0.0, 400.0, 100.0));
        }
        other => panic!("{other:?}"),
    }
    // The page's record keeps what the deck states, which the crop shown is reckoned from.
    let stated = picture(r#"l="25000" r="25000""#);
    assert_eq!(r.elements, stated.elements);
}

/// A crop is written as PowerPoint 16.114 writes the inset of a picture of 400 by 300 px in a
/// shape of 288 by 144 pt.
#[test]
fn a_crop_is_the_inset_that_lays_the_picture_the_same() {
    let sixth = 1.0 / 6.0;
    for (src, inset) in [
        ([0.0, sixth, 0.0, sixth], Some([0, -25_000, 0, -25_000])),
        ([-0.25, 0.0, -0.25, 0.0], Some([16_667, 0, 16_667, 0])),
        ([0.25, 0.0, 0.25, 0.0], Some([-50_000, 0, -50_000, 0])),
        ([0.5, 0.0, 0.5, 0.0], None),
    ] {
        let [left, top, right, bottom] = src;
        let src = CropRect {
            left,
            top,
            right,
            bottom,
        };
        assert_eq!(src.as_inset().map(|r| r.written()), inset, "{src:?}");
    }
}

#[test]
fn a_shape_filled_with_a_picture_answers_the_part_it_shows() {
    let stretched = |src: &str, rect: &str| {
        let laid = format!("<a:srcRect {src}/><a:stretch><a:fillRect {rect}/></a:stretch>");
        drawn(filled("", &laid), None)
    };
    // The inset counts as a crop.
    let r = stretched("", r#"l="-50000" r="-50000""#);
    let e = &r.elements[0];
    assert_eq!(e.picture_fill, Some(FilledPicture::Inset));
    assert!(e.shows_picture() && e.crops_in_place());
    let crop = e.crop.unwrap();
    assert_eq!(crop.src.written(), [25_000, 0, 25_000, 0]);
    assert_eq!(crop.fill, CropRect::default());
    let corners = e.picture_corners().unwrap();
    assert!(close(corners[0], (0.0, 100.0)) && close(corners[2], (400.0, 200.0)));
    // A picture the fill crops in its file or tiles is taken as laid over the whole shape.
    for r in [
        stretched(r#"l="25000" r="25000""#, r#"t="10000""#),
        drawn(filled("", "<a:tile/>"), None),
    ] {
        let e = &r.elements[0];
        assert_eq!(e.picture_fill, Some(FilledPicture::Fixed));
        assert!(e.shows_picture() && !e.crops_in_place());
        assert_eq!(e.crop.unwrap().src, CropRect::default());
        // A crop given to it lays it by its inset.
        let given = e.with_crop(e.frame, CropRect::default()).unwrap();
        assert!(given.crops_in_place());
    }
    // A picture is filled with none.
    let plain = drawn(pictured("", ""), None);
    let e = &plain.elements[0];
    assert!(e.picture_fill.is_none() && e.shows_picture() && e.crops_in_place());
}

#[test]
fn a_filled_shape_is_drawn_in_a_crop_its_deck_does_not_hold() {
    let frame = ElementFrame {
        x: 150.0,
        y: 100.0,
        width: 100.0,
        height: 100.0,
        ..ElementFrame::default()
    };
    let src = CropRect {
        left: 0.25,
        right: 0.25,
        ..CropRect::default()
    };
    let fixture = || filled("", "<a:stretch><a:fillRect/></a:stretch>");
    let shown = |hidden| cropping(fixture(), CropShown { frame, src, hidden });
    let (_, visible) = shown(false);
    let (r, group) = shown(true);
    assert_eq!(group.transform, Affine::translate(150.0, 100.0));
    let [Item::Group(cut), rest @ ..] = group.items.as_slice() else {
        panic!("{group:?}");
    };
    assert_eq!(rest, visible.items);
    match cut.items.as_slice() {
        [Item::Picture(whole)] => {
            assert_eq!(whole.dest(), Rect::new(-50.0, 0.0, 200.0, 100.0));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(r.elements, drawn(fixture(), None).elements);
    // A picture tiled over the shape is drawn stretched in a crop given to it.
    let tiled = CropShown {
        frame,
        src,
        hidden: false,
    };
    let (r, group) = cropping(filled("", "<a:tile/>"), tiled);
    assert_eq!(group.items, visible.items);
    assert_eq!(r.elements[0].picture_fill, Some(FilledPicture::Fixed));
}

#[test]
fn a_picture_its_crop_leaves_nothing_of_can_still_be_selected() {
    // The frame turned over past the picture's right edge shows none of it.
    let r = picture(r#"l="150000" r="-100000""#);
    let [e] = r.elements.as_slice() else {
        panic!("{:?}", r.elements);
    };
    assert_eq!(e.crop.unwrap().src.written(), [150_000, 0, -100_000, 0]);
    assert!(e.crop_for(&e.frame, e.picture_corners().unwrap()).is_some());
}
