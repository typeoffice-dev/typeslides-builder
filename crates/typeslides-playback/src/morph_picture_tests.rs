//! How a morph draws a pair with pictures, by the rules measured on PowerPoint 16.114's movie of the
//! `playback-morph-pictures` deck (`testing/vrt/cases/playback-morph-pictures`).

use std::sync::Arc;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Alpha, Clip, DisplayList, EdgeMode, Fill, FillRule, Group, ImageData, Item, NodeKey, Paint,
    Path, PathItem, Picture, Rect, Stroke,
};

use crate::morph::pair::{Element, Kind, Mirrored, pairs};
use crate::morph::{morph, progress};
use crate::tests::raster;
use crate::transition::MorphOption;
use crate::{Frame, Rest};

pub(crate) const RED: [u8; 3] = [255, 0, 0];
pub(crate) const BLUE: [u8; 3] = [0, 0, 255];
pub(crate) const WHITE: [u8; 3] = [255, 255, 255];
pub(crate) const BLACK: [u8; 3] = [0, 0, 0];

/// The time a morph is half way at, as a share of its length.
pub(crate) const HALF: f64 = 1.0 / 3.0;

pub(crate) fn solid([r, g, b]: [u8; 3]) -> Paint {
    Paint::Solid(ResolvedColor::new(Rgb { r, g, b }, 1.0))
}

pub(crate) fn filled(rect: Rect, rgb: [u8; 3]) -> Item {
    Item::Path(PathItem::filled(
        Path::rect(rect).expect("a rectangle"),
        Fill {
            paint: solid(rgb),
            rule: FillRule::NonZero,
        },
    ))
}

/// An image 100 px wide and 10 high, `left` over its left half and `right` over its right half.
pub(crate) fn halves(left: [u8; 3], right: [u8; 3]) -> ImageData {
    let mut bytes = Vec::new();
    for i in 0..1000 {
        let [r, g, b] = if i % 100 < 50 { left } else { right };
        bytes.extend([r, g, b, 255]);
    }
    ImageData::rgba8(100, 10, Alpha::Straight, Arc::from(bytes)).expect("pixels")
}

/// The box `rest` rests in, as the element of `kind` named `name`.
fn element(name: &str, kind: Kind, rect: Rect) -> Element {
    Element {
        key: "slide/0".to_owned(),
        name: name.to_owned(),
        kind,
        geometry: None,
        paths: 1,
        text: String::new(),
        image: None,
        rest: Rest {
            cx: rect.x + rect.width / 2.0,
            cy: rect.y + rect.height / 2.0,
            w: rect.width,
            h: rect.height,
            rot: 0.0,
        },
        mirrored: Mirrored::default(),
    }
}

/// A slide of 400 by 100 px on `ground` whose one element draws `items` made with the slide's list.
pub(crate) fn slide(ground: [u8; 3], items: impl FnOnce(&mut DisplayList) -> Vec<Item>) -> Frame {
    let mut list = DisplayList::new(400.0, 100.0).expect("a page");
    let mut group = Group::new(items(&mut list));
    group.key = Some(NodeKey::new("slide/0").expect("a key"));
    list.items = vec![
        filled(Rect::new(0.0, 0.0, 400.0, 100.0), ground),
        Item::Group(group),
    ];
    Frame {
        list,
        faces: Vec::new(),
        text_ranges: Vec::new(),
        graphic_parts: Vec::new(),
    }
}

pub(crate) fn picture(
    list: &mut DisplayList,
    image: ImageData,
    dest: Rect,
    source: Option<Rect>,
) -> Item {
    let id = list.add_image(image).expect("an image");
    Item::Picture(Picture::new(id, dest, source).expect("a picture"))
}

/// The pixels along the row `y` of the morph of `a` into `b` at `u`, the elements resting in the
/// two boxes.
pub(crate) fn row(a: (&Frame, Rect), b: (&Frame, Rect), u: f64, y: usize) -> Vec<[u8; 3]> {
    let (from, into) = (
        element("!!p", Kind::Picture, a.1),
        element("!!p", Kind::Picture, b.1),
    );
    row_between((a.0, from), (b.0, into), u, y)
}

/// The pixels along the row `y` of the morph of one element into the other at `u`.
fn row_between(a: (&Frame, Element), b: (&Frame, Element), u: f64, y: usize) -> Vec<[u8; 3]> {
    let played = morph(a.0, b.0, (&[a.1], &[b.1]), MorphOption::ByObject, u).expect("morphs");
    played.frame.list.validate().expect("a valid list");
    let (pixels, width, _) = raster(&played);
    let width = width as usize;
    pixels[y * width * 4..(y + 1) * width * 4]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

pub(crate) fn near(found: [u8; 3], expected: [u8; 3]) -> bool {
    found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2)
}

#[test]
fn one_image_moves_with_its_crop_and_shows_no_dip() {
    // The image whole at (0, 0) to (100, 40), then its right half alone over (200, 0) to (300, 40).
    let (whole, half) = (
        Rect::new(0.0, 0.0, 100.0, 40.0),
        Rect::new(200.0, 0.0, 100.0, 40.0),
    );
    let a = slide(BLACK, |l| vec![picture(l, halves(RED, BLUE), whole, None)]);
    let b = slide(BLACK, |l| {
        let crop = Rect::new(50.0, 0.0, 50.0, 10.0);
        vec![picture(l, halves(RED, BLUE), half, Some(crop))]
    });
    assert!((progress(HALF) - 0.5).abs() < 1e-9);
    let row = row((&a, whole), (&b, half), HALF, 20);
    // Half way the box stands at 100 to 200, and the image, 100 px wide and then 200 with 100 of it
    // left of the box, is 150 px wide from 50 px left of it: its middle stands at 125.
    assert!(near(row[95], BLACK), "{:?}", row[95]);
    assert!(near(row[105], RED), "{:?}", row[105]);
    assert!(near(row[120], RED), "{:?}", row[120]);
    assert!(near(row[130], BLUE), "{:?}", row[130]);
    assert!(near(row[195], BLUE), "{:?}", row[195]);
    assert!(near(row[205], BLACK), "{:?}", row[205]);
}

#[test]
fn a_cut_picture_is_seen_through_the_outline_between() {
    let area = Rect::new(100.0, 0.0, 100.0, 100.0);
    let cut = |outline: Rect| {
        slide(BLACK, |l| {
            let mut g = Group::new(vec![picture(l, halves(RED, RED), area, None)]);
            g.clip = Some(Clip {
                path: Path::rect(outline).expect("a rectangle"),
                rule: FillRule::NonZero,
                edges: EdgeMode::Smooth,
            });
            vec![Item::Group(g)]
        })
    };
    let (a, b) = (cut(area), cut(Rect::new(140.0, 0.0, 20.0, 100.0)));
    // Half way the outline runs from 120 to 180.
    let row = row((&a, area), (&b, area), HALF, 50);
    assert!(near(row[115], BLACK), "{:?}", row[115]);
    assert!(near(row[125], RED), "{:?}", row[125]);
    assert!(near(row[175], RED), "{:?}", row[175]);
    assert!(near(row[185], BLACK), "{:?}", row[185]);
}

#[test]
fn two_images_and_what_stands_with_a_picture_are_mixed() {
    let area = Rect::new(100.0, 20.0, 100.0, 60.0);
    let lined = |image: ImageData, width: f64| {
        slide(WHITE, move |l| {
            let line = Stroke::new(solid(BLACK), width).expect("a line");
            vec![
                picture(l, image, area, None),
                Item::Path(PathItem::stroked(
                    Path::rect(area).expect("a rectangle"),
                    line,
                )),
            ]
        })
    };
    // Two images: each at its share, opaque together over the white behind them.
    let (a, b) = (
        lined(halves(RED, RED), 4.0),
        lined(halves(BLUE, BLUE), 16.0),
    );
    let mixed = row((&a, area), (&b, area), HALF, 50);
    assert!(near(mixed[150], [128, 0, 128]), "{:?}", mixed[150]);
    // One image: drawn once, and its line at both widths, 2 and 8 px beside the edge at 100.
    let b = lined(halves(RED, RED), 16.0);
    let one = row((&a, area), (&b, area), HALF, 50);
    assert!(near(one[150], RED), "{:?}", one[150]);
    assert!(near(one[99], BLACK), "{:?}", one[99]);
    assert!(near(one[95], [128, 128, 128]), "{:?}", one[95]);
    assert!(near(one[105], [128, 0, 0]), "{:?}", one[105]);
}

#[test]
fn the_line_of_a_picture_is_squeezed_with_it_while_it_turns_to_its_mirrored_side() {
    let area = Rect::new(100.0, 20.0, 100.0, 60.0);
    let lined = |mirrored: bool| {
        slide(WHITE, move |l| {
            let line = Stroke::new(solid(BLACK), 8.0).expect("a line");
            let mut turned = Group::new(vec![
                picture(l, halves(RED, BLUE), area, None),
                Item::Path(PathItem::stroked(
                    Path::rect(area).expect("a rectangle"),
                    line,
                )),
            ]);
            if mirrored {
                turned.transform = Affine::new([-1.0, 0.0, 0.0, 1.0, 300.0, 0.0]);
            }
            vec![Item::Group(turned)]
        })
    };
    let (a, b) = (lined(false), lined(true));
    let (from, mut into) = (
        element("!!p", Kind::Picture, area),
        element("!!p", Kind::Picture, area),
    );
    into.mirrored.across = true;
    // The progress is 0.25 at a fifth of the time, and the drawing half as wide: 125 to 175, its
    // line 2 px to each side of that.
    let drawn = row_between((&a, from), (&b, into), 0.2, 50);
    for (x, expected) in [
        (100, WHITE),
        (121, WHITE),
        (124, BLACK),
        (125, BLACK),
        (129, RED),
        (145, RED),
        (155, BLUE),
        (174, BLACK),
        (178, WHITE),
    ] {
        assert!(near(drawn[x], expected), "{x}: {:?}", drawn[x]);
    }
}

#[test]
fn a_picture_and_a_shape_of_one_name_fade_as_unpaired() {
    let area = Rect::new(0.0, 0.0, 10.0, 10.0);
    let (from, into) = (
        [element("!!p", Kind::Picture, area)],
        [element("!!p", Kind::Shape, area)],
    );
    let found = pairs(&from, &into, (&[None], &[None]));
    assert_eq!(found.pairs, vec![]);
    assert_eq!((found.from_only, found.into_only), (vec![0], vec![0]));
}

#[test]
fn elements_a_morph_name_holds_apart_pair_with_no_other() {
    // Two names change kinds, so that each slide has a picture and a shape (PowerPoint 16.114's
    // movie of `playback-morph-pictures`: all four fade where they are).
    let area = Rect::new(0.0, 0.0, 10.0, 10.0);
    let from = [
        element("!!one", Kind::Picture, area),
        element("!!two", Kind::Shape, area),
    ];
    let into = [
        element("!!one", Kind::Shape, area),
        element("!!two", Kind::Picture, area),
    ];
    let found = pairs(&from, &into, (&[None, None], &[None, None]));
    assert_eq!(found.pairs, vec![]);
    assert_eq!((found.from_only, found.into_only), (vec![0, 1], vec![0, 1]));
}

#[test]
fn an_element_of_a_morph_name_waits_for_that_name_alone() {
    // PowerPoint 16.114's movie of `playback-morph-kinds`: two boxes of one colour and two pictures
    // of one image, each under a `!!` name of its own, fade where they are; under plain names on
    // elements of other kinds, a picture and an ellipse go to their like.
    let area = Rect::new(0.0, 0.0, 10.0, 10.0);
    let of = |names: [&str; 2], kinds: [Kind; 2]| {
        let [first, second] = kinds;
        [
            element(names[0], first, area),
            element(names[1], second, area),
        ]
    };
    let none = [None, None];
    let paired = |from: &[Element], into: &[Element]| pairs(from, into, (&none, &none)).pairs;
    let kinds = || [Kind::Shape, Kind::Picture];
    assert_eq!(
        paired(&of(["!!a", "!!b"], kinds()), &of(["!!c", "!!d"], kinds())),
        vec![]
    );
    let swapped = [Kind::Picture, Kind::Shape];
    assert_eq!(
        paired(&of(["a", "b"], kinds()), &of(["a", "b"], swapped)),
        vec![(1, 0), (0, 1)]
    );
}

#[test]
fn a_morph_name_joins_a_connector_and_a_shape_but_no_group_or_table_with_one() {
    let area = Rect::new(0.0, 0.0, 10.0, 10.0);
    let paired = |a: Kind, b: Kind| {
        pairs(
            &[element("!!one", a, area)],
            &[element("!!one", b, area)],
            (&[None], &[None]),
        )
        .pairs
        .len()
    };
    assert_eq!(paired(Kind::Connector, Kind::Shape), 1);
    assert_eq!(paired(Kind::Group, Kind::Group), 1);
    assert_eq!(paired(Kind::Frame, Kind::Frame), 1);
    assert_eq!(paired(Kind::Group, Kind::Shape), 0);
    assert_eq!(paired(Kind::Frame, Kind::Shape), 0);
}
