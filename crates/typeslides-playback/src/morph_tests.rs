//! The morph transition drawn by the rules measured on PowerPoint 16.114's movie of the
//! `playback-morph` deck (`testing/vrt/cases/playback-morph`).

use typecore_alloc_count::{Counting, bytes_asked, measuring};
use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DisplayList, Fill, FillRule, Group, Item, Paint, Path, PathItem, Rect};
use typecore_ooxml::MAX_NESTED;

use crate::morph::morph;
use crate::morph::pair::{Element, Kind, Mirrored, pairs};
use crate::tests::{deck, raster, rest, slide_xml};
use crate::transition::MorphOption;
use crate::{Frame, Rest, SlidePicture, SlideTimeline, transition_into};

// The bytes one test below reads are those of the whole process.
#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// A box `name` at `(x, y, w, h)` in points, turned `rot` degrees, of geometry `prst`, filled
/// `rgb`.
pub(crate) fn shape(
    spid: u32,
    name: &str,
    (x, y, w, h): (i64, i64, i64, i64),
    rot: i64,
    prst: &str,
    rgb: &str,
) -> String {
    let e = 12_700;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm rot="{}"><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#,
        rot * 60_000,
        x * e,
        y * e,
        w * e,
        h * e
    )
}

/// Two slides, the second entered by a morph of a second: `before` and `after` their shapes.
pub(crate) fn morphed(before: &str, after: &str, ms: u32) -> (Vec<u8>, u32, Vec<crate::Unplayed>) {
    let d = deck(&[
        slide_xml(before, "000000", "", ""),
        slide_xml(
            after,
            "000000",
            r#"<p:transition spd="slow" p14:dur="1000"><p159:morph xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" option="byObject"/></p:transition>"#,
            "",
        ),
    ]);
    let (ra, rb) = (rest(&d, 0), rest(&d, 1));
    let (ta, tb) = (
        SlideTimeline::read(&d, 0).expect("reads"),
        SlideTimeline::read(&d, 1).expect("reads"),
    );
    let played = transition_into(
        &d,
        1,
        SlidePicture {
            rest: &ra,
            timeline: &ta,
        },
        SlidePicture {
            rest: &rb,
            timeline: &tb,
        },
        ms,
    )
    .expect("composes");
    played.frame.list.validate().expect("a valid list");
    let (pixels, w, _) = raster(&played);
    (pixels, w, played.approximated)
}

/// The colour at `(x, y)` in points (the raster is 96 dpi: 4/3 px a point).
pub(crate) fn at(pixels: &[u8], width: u32, x: f64, y: f64) -> [u8; 3] {
    let (px, py) = ((x * 4.0 / 3.0) as u32, (y * 4.0 / 3.0) as u32);
    let i = ((py * width + px) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// The leftmost column, in points, of the white pixels on the row `y`.
fn white_from(pixels: &[u8], width: u32, y: f64) -> Option<f64> {
    (0..width)
        .find(|&x| at(pixels, width, f64::from(x) * 0.75, y) == [255, 255, 255])
        .map(|x| f64::from(x) * 0.75)
}

#[test]
fn a_named_pair_moves_on_the_morph_curve() {
    let before = shape(2, "!!box", (40, 40, 80, 80), 0, "rect", "FFFFFF");
    let after = shape(5, "!!box", (840, 40, 80, 80), 0, "rect", "FFFFFF");
    let left = |ms| white_from(&morphed(&before, &after, ms).0, 1280, 80.0).expect("the box");
    assert!((left(0) - 40.0).abs() < 1.0);
    assert!((left(1000) - 840.0).abs() < 1.0);
    // Half way through its time the ease has moved the box three quarters of the way
    // (PowerPoint's movie read 0.744).
    let half = (left(500) - 40.0) / 800.0;
    assert!((half - 0.75).abs() < 0.01, "{half}");
    // A quarter of the time in it has moved 0.345 of the way: 0.5 - 0.5 cos(2 pi u / (u + 1)).
    let quarter = (left(250) - 40.0) / 800.0;
    assert!((quarter - 0.345).abs() < 0.005, "{quarter}");
}

#[test]
fn a_pair_turns_the_short_way_and_moves_its_colour_in_srgb() {
    let before = shape(2, "!!bar", (300, 200, 300, 40), 0, "rect", "FF0000");
    let after = shape(3, "!!bar", (300, 200, 300, 40), 300, "rect", "0000FF");
    let (pixels, w, _) = morphed(&before, &after, 340);
    // At 340 ms the curve is half way: the bar has turned -30 degrees about its centre (450,
    // 220), so the point 100 pt to its right sits 58 pt higher, and its colour is the sRGB mean.
    let [r, g, b] = at(&pixels, w, 450.0 + 86.6, 220.0 - 50.0);
    assert!(
        r.abs_diff(128) < 12 && g < 4 && b.abs_diff(127) < 12,
        "{r} {g} {b}"
    );
    assert_eq!(at(&pixels, w, 450.0 + 86.6, 220.0 + 50.0), [0, 0, 0]);
}

#[test]
fn an_unpaired_shape_fades_out_early_and_one_fades_in_late() {
    let before = shape(2, "a", (100, 100, 100, 100), 0, "triangle", "FFFFFF");
    let after = shape(3, "b", (600, 100, 100, 100), 0, "heart", "FFFFFF");
    let level = |ms, x| at(&morphed(&before, &after, ms).0, 1280, x, 170.0)[0];
    // Gone at a third of the progress (0.244 of the time); not begun before two thirds of it
    // (0.437 of the time).
    // At 150 ms the progress is 0.159, so the outgoing triangle shows 1 - 3 x 0.159 of white.
    let early = level(150, 150.0);
    assert!(early.abs_diff(133) <= 6, "{early}");
    assert_eq!(level(300, 150.0), 0);
    assert_eq!(level(420, 650.0), 0);
    assert!(level(950, 650.0) > 240);
}

fn element(name: &str, geometry: &str, cx: f64) -> Element {
    Element {
        key: format!("k/{name}"),
        name: name.to_owned(),
        kind: Kind::Shape,
        geometry: Some(geometry.to_owned()),
        paths: 1,
        text: String::new(),
        image: None,
        rest: Rest {
            cx,
            cy: 0.0,
            w: 10.0,
            h: 10.0,
            rot: 0.0,
        },
        mirrored: Mirrored::default(),
    }
}

#[test]
fn unnamed_shapes_pair_by_colour_then_by_place_and_only_with_their_geometry() {
    const WHITE: Option<[u8; 3]> = Some([255, 255, 255]);
    const BLACK: Option<[u8; 3]> = Some([0, 0, 0]);
    // A white and a black box crossing places pair by colour.
    let from = [element("a", "rect", 100.0), element("b", "rect", 700.0)];
    let into = [element("f", "rect", 150.0), element("g", "rect", 650.0)];
    let p = pairs(&from, &into, (&[WHITE, BLACK], &[BLACK, WHITE]));
    assert_eq!(p.pairs, vec![(1, 0), (0, 1)]);
    // Two white boxes pair by place, whatever their order.
    let p = pairs(
        &from,
        &[element("h", "rect", 650.0), element("i", "rect", 150.0)],
        (&[WHITE, WHITE], &[WHITE, WHITE]),
    );
    assert_eq!(p.pairs, vec![(1, 0), (0, 1)]);
    // A triangle and a heart do not pair; `!!` names pair whatever the geometry.
    let p = pairs(
        &[element("e", "triangle", 0.0)],
        &[element("j", "heart", 0.0)],
        (&[WHITE], &[WHITE]),
    );
    assert!(p.pairs.is_empty() && p.from_only == vec![0] && p.into_only == vec![0]);
    let p = pairs(
        &[element("!!s", "rect", 0.0)],
        &[element("!!s", "ellipse", 0.0)],
        (&[WHITE], &[WHITE]),
    );
    assert_eq!(p.pairs, vec![(0, 0)]);
}

#[test]
fn two_pictures_that_swap_places_pair_by_their_image() {
    // A red and a blue picture swap places (PowerPoint 16.114's movie: they cross over).
    let picture = |name: &str, image: &str, cx: f64| Element {
        kind: Kind::Picture,
        geometry: None,
        paths: 1,
        image: Some(image.to_owned()),
        ..element(name, "rect", cx)
    };
    let from = [
        picture("Picture 2", "ppt/media/red.png", 100.0),
        picture("Picture 3", "ppt/media/blue.png", 700.0),
    ];
    let into = [
        picture("Picture 4", "ppt/media/blue.png", 100.0),
        picture("Picture 5", "ppt/media/red.png", 700.0),
    ];
    let p = pairs(&from, &into, (&[None, None], &[None, None]));
    assert_eq!(p.pairs, vec![(1, 0), (0, 1)], "by image, not by place");
}

#[test]
fn past_the_cap_unnamed_elements_stay_unpaired_and_names_still_pair() {
    use crate::morph::pair::MOST_BY_PLACE;
    let n = MOST_BY_PLACE + 1;
    let mut from: Vec<Element> = (0..n)
        .map(|k| element(&format!("a{k}"), "rect", k as f64))
        .collect();
    let mut into: Vec<Element> = (0..n)
        .map(|k| element(&format!("b{k}"), "rect", k as f64))
        .collect();
    from.push(element("!!kept", "rect", 0.0));
    into.push(element("!!kept", "ellipse", 0.0));
    let none = vec![None; n + 1];
    let p = pairs(&from, &into, (&none, &none));
    assert!(p.capped);
    assert_eq!(p.pairs, vec![(n, n)]);
    assert_eq!(p.from_only.len(), n);
    // At the cap the colour and place rule still pairs them all.
    let p = pairs(&from[1..], &into[1..], (&none[1..], &none[1..]));
    assert!(!p.capped);
    assert_eq!(p.pairs.len(), n);
}

#[test]
fn cut_outlines_stop_at_the_frames_budget_of_pieces() {
    use crate::morph::outline::{Unmet, between};
    use typecore_draw::{Path, PathBuilder, Point, Rect};
    let square = Path::rect(Rect::new(0.0, 0.0, 1.0, 1.0)).expect("a path");
    let mut half = PathBuilder::new();
    half.move_to(1.0, 0.5)
        .cubic_to(
            Point::new(1.0, 1.0),
            Point::new(0.0, 1.0),
            Point::new(0.0, 0.5),
        )
        .close();
    let half = half.finish().expect("a path");
    // Four sides, and a curve and the line that closes it.
    let mut budget = 5;
    assert_eq!(
        between(&square, &half, 0.5, &mut budget).err(),
        Some(Unmet::TooMany)
    );
    assert_eq!(budget, 5);
    let mut budget = 6;
    assert!(between(&square, &half, 0.5, &mut budget).is_ok());
    assert_eq!(budget, 0);
    // Outlines of the same elements take none of it.
    assert!(between(&square, &square, 0.5, &mut budget).is_ok());
}

#[test]
fn a_morph_of_more_outlines_than_the_budget_crosses_the_rest_over() {
    // Each star's 64 lines and the four curves of its circle: 130 pairs pass the bound of 8192.
    let shapes = |prst: &str| -> String {
        (0..130)
            .map(|k| {
                shape(
                    2 + k,
                    &format!("!!s{k}"),
                    (10 * i64::from(k % 10) * 9, 30 * i64::from(k / 10), 50, 25),
                    0,
                    prst,
                    "FFFFFF",
                )
            })
            .collect()
    };
    let (_, _, approximated) = morphed(&shapes("star32"), &shapes("ellipse"), 500);
    assert!(
        approximated
            .iter()
            .any(|u| u.what.starts_with("a morph between two outlines"))
    );
}

#[test]
fn a_morph_copies_an_item_once_however_many_groups_it_stands_in() {
    let asked = |depth: usize| {
        let square = Path::rect(Rect::new(0.0, 0.0, 9.0, 9.0)).expect("a path");
        let fill = Fill {
            paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            rule: FillRule::NonZero,
        };
        let many = vec![Item::Path(PathItem::filled(square, fill)); 2_000];
        let nested = (1..depth).fold(Group::new(many), |inner, _| {
            Group::new(vec![Item::Group(inner)])
        });
        let mut list = DisplayList::new(100.0, 100.0).expect("a list");
        list.items = vec![Item::Group(nested)];
        let slide = Frame {
            list,
            faces: Vec::new(),
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        };
        let _held = measuring();
        let before = bytes_asked();
        morph(&slide, &slide, (&[], &[]), MorphOption::ByObject, 0.5).expect("a morph");
        bytes_asked() - before
    };
    let (few, many) = (asked(2), asked(MAX_NESTED));
    assert!(many < 2 * few, "{few} {many}");
}

#[test]
fn shapes_drawn_in_several_paths_are_mixed_as_powerpoint_mixes_them() {
    // A can's lower corners are round and a cube's square: the corner comes in with the cube.
    let one = |prst: &str| shape(2, "s", (100, 100, 200, 200), 0, prst, "FFFFFF");
    let (pixels, w, approximated) = morphed(&one("can"), &one("cube"), 500);
    assert_eq!(approximated, vec![]);
    let [r, _, _] = at(&pixels, w, 102.0, 297.0);
    assert!((150..230).contains(&r), "{r}");
    assert_eq!(at(&pixels, w, 150.0, 250.0), [255, 255, 255]);
}

#[test]
fn a_hole_only_one_shape_has_opens_in_it_as_that_shape_comes_in() {
    let one = |prst: &str| shape(2, "s", (100, 100, 200, 200), 0, prst, "FFFFFF");
    let (early, w, approximated) = morphed(&one("rect"), &one("donut"), 300);
    assert!(
        approximated
            .iter()
            .any(|u| u.what.contains("of which one has a hole"))
    );
    let late = morphed(&one("rect"), &one("donut"), 700).0;
    let middle = |pixels: &[u8]| at(pixels, w, 200.0, 200.0)[0];
    assert!((90..200).contains(&middle(&early)), "{}", middle(&early));
    assert!((1..60).contains(&middle(&late)), "{}", middle(&late));
    // The hole is 100 pt across in the donut: outside of it both draw white.
    assert_eq!(at(&early, w, 140.0, 200.0), [255, 255, 255]);
}

#[test]
fn a_morph_by_word_moves_each_matched_word_from_its_place_to_the_others() {
    use typeslides_render::{RenderOptions, render_slide, word_key};

    use crate::Frame;
    use crate::paragraph_tests::{text_box, with_fonts};
    use crate::tests::holds;
    use crate::transition::FROM;

    let morph = |option: &str| {
        format!(
            r#"<p:transition spd="slow" p14:dur="1000"><p159:morph xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" option="{option}"/></p:transition>"#
        )
    };
    let d = deck(&[
        slide_xml(&text_box(2, &["Alpha Bravo"]), "000000", "", ""),
        slide_xml(
            &text_box(2, &["Bravo Alpha"]),
            "000000",
            &morph("byWord"),
            "",
        ),
    ]);
    let (ta, tb) = (
        SlideTimeline::read(&d, 0).expect("reads"),
        SlideTimeline::read(&d, 1).expect("reads"),
    );
    assert!(tb.morphs_units() && !ta.morphs_units());
    let played = with_fonts(|text| {
        let options = RenderOptions {
            text: Some(text),
            ..RenderOptions::default()
        };
        // The outgoing slide is drawn with its words apart only for this change.
        assert!(!ta.drawing(&options).text_units);
        let from = ta.drawing_into(&options, &tb);
        assert!(from.text_units && from.text_ranges);
        let ra = Frame::at_rest(render_slide(&d, 0, &from).expect("renders"));
        let rb = Frame::at_rest(render_slide(&d, 1, &tb.drawing(&options)).expect("renders"));
        transition_into(
            &d,
            1,
            SlidePicture {
                rest: &ra,
                timeline: &ta,
            },
            SlidePicture {
                rest: &rb,
                timeline: &tb,
            },
            300,
        )
        .expect("composes")
    });
    assert!(
        !played
            .approximated
            .iter()
            .any(|u| u.what.contains("words or letters")),
        "{:?}",
        played.approximated
    );
    // Each word is drawn on its own, moving: once, for both slides draw it alike.
    let shape = &tb.targets()["2"].key;
    for w in 0..2 {
        let key = word_key(shape, 0, w, 0);
        assert!(holds(&played.frame.list, &key));
        assert!(!holds(&played.frame.list, &format!("{FROM}{key}")));
    }
}

#[test]
fn a_picture_element_carries_the_deck_path_of_its_image() {
    use typecore_model::relationship::{RelKind, RelTarget, Relationship};
    use typeslides_model::deck::Slide;
    let pic = r#"<p:pic><p:nvPicPr><p:cNvPr id="4" name="Picture 4"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdR"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#;
    let mut d = deck(&[slide_xml(pic, "FFFFFF", "", "")]);
    let mut slide = Slide::clone(&d.slides[0]);
    slide.rels.push(Relationship {
        id: "rIdR".into(),
        kind: RelKind::Image,
        target: RelTarget::Asset("ppt/media/red.png".into()),
    });
    d.slides[0] = slide.shared();
    let targets = crate::targets::targets(&d, 0);
    let elements = crate::morph::pair::elements(&d, 0, &targets);
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0].kind, Kind::Picture);
    assert_eq!(elements[0].image.as_deref(), Some("ppt/media/red.png"));
}

#[test]
fn crossing_pairs_stack_as_on_the_outgoing_slide_until_half_way() {
    // PowerPoint 16.114's movie: of two pictures that swap places, the one drawn above on the
    // outgoing slide covers the other where they cross until progress 0.5, and the one above on
    // the incoming slide after (testing/powerpoint-probes/morph-content, pictures.py).
    let before = shape(2, "!!a", (100, 200, 200, 200), 0, "rect", "FF0000")
        + &shape(3, "!!b", (600, 200, 200, 200), 0, "rect", "0000FF");
    let after = shape(4, "!!b", (100, 200, 200, 200), 0, "rect", "0000FF")
        + &shape(5, "!!a", (600, 200, 200, 200), 0, "rect", "FF0000");
    // At 300 ms the morph has gone 0.44 of the way, at 380 ms 0.58: both boxes cover x 450.
    let (early, w, _) = morphed(&before, &after, 300);
    assert_eq!(
        at(&early, w, 450.0, 300.0),
        [0, 0, 255],
        "the outgoing slide's upper box"
    );
    let (late, w, _) = morphed(&before, &after, 380);
    assert_eq!(
        at(&late, w, 450.0, 300.0),
        [255, 0, 0],
        "the incoming slide's upper box"
    );
}
