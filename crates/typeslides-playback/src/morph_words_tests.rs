//! How a morph by object moves the words of a text, by the rules measured on PowerPoint 16.114's
//! movies (`testing/powerpoint-probes/morph-content`, `parts.py`).

use typecore_draw::{Affine, Item, Point};
use typeslides_render::{RenderOptions, render_slide};

use crate::paragraph_tests::{text_box, with_fonts};
use crate::tests::{deck, slide_xml};
use crate::transition::FROM;
use crate::{Frame, SlidePicture, SlideTimeline, transition_into};

/// The times of a morph of 1.5 s at which a quarter of the way is gone, and at which half is.
const QUARTER: u32 = 300;
const HALF: u32 = 500;

/// A word as a picture draws it.
#[derive(Clone, Copy, Debug)]
struct Word {
    /// Whether the outgoing slide's drawing holds it.
    outgoing: bool,
    /// Where its first glyph stands on the slide.
    origin: Point,
    /// The size of that glyph on the slide, along its baseline and across it.
    size: (f64, f64),
    /// The turn of its baseline in degrees.
    turn: f64,
    opacity: f64,
}

/// The first glyph `items` draw: its place, its size along and across its baseline, and its turn.
fn first_glyph(items: &[Item], at: Affine) -> Option<(Point, (f64, f64), f64)> {
    items.iter().find_map(|item| match item {
        Item::Group(g) => first_glyph(&g.items, at.then(g.transform)),
        Item::Glyphs(run) => {
            let o = run.origin();
            let from = at.apply(o);
            let (along, across) = (
                at.apply(Point::new(o.x + run.size(), o.y)),
                at.apply(Point::new(o.x, o.y + run.size())),
            );
            Some((
                from,
                (
                    libm::hypot(along.x - from.x, along.y - from.y),
                    libm::hypot(across.x - from.x, across.y - from.y),
                ),
                libm::atan2(along.y - from.y, along.x - from.x).to_degrees(),
            ))
        }
        Item::Path(_) | Item::Picture(_) | Item::Warp(_) => None,
    })
}

fn read(items: &[Item], at: Affine, opacity: f64, out: &mut Vec<Word>) {
    for item in items {
        let Item::Group(g) = item else { continue };
        let (at, opacity) = (at.then(g.transform), opacity * g.opacity.get());
        let key = g.key.as_ref().map_or("", |k| k.as_str());
        let word = key
            .rsplit_once("#p0")
            .and_then(|(_, unit)| unit.strip_prefix(['w', 'l']))
            .is_some_and(|w| w.chars().all(|c| c.is_ascii_digit() || c == '-'));
        if !word {
            read(&g.items, at, opacity, out);
        } else if let Some((origin, size, turn)) = first_glyph(&g.items, at) {
            out.push(Word {
                outgoing: key.starts_with(FROM),
                origin,
                size,
                turn,
                opacity,
            });
        }
    }
}

/// The words of `frame` in drawing order.
fn words(frame: &Frame) -> Vec<Word> {
    let mut out = Vec::new();
    read(&frame.list.items, Affine::IDENTITY, 1.0, &mut out);
    out
}

/// The words of the slide holding `from`, those of the slide holding `into`, and those of the morph
/// by object between them after `ms`.
fn morphed(from: &str, into: &str, ms: u32) -> [Vec<Word>; 3] {
    morphed_by("byObject", from, into, ms)
}

/// [`morphed`] by the units `option` names.
fn morphed_by(option: &str, from: &str, into: &str, ms: u32) -> [Vec<Word>; 3] {
    let d = deck(&[
        slide_xml(from, "000000", "", ""),
        slide_xml(
            into,
            "000000",
            &format!(
                r#"<p:transition spd="slow" p14:dur="1500"><p159:morph xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" option="{option}"/></p:transition>"#
            ),
            "",
        ),
    ]);
    let timelines = [0, 1].map(|i| SlideTimeline::read(&d, i).expect("reads"));
    with_fonts(|text| {
        let options = RenderOptions {
            text: Some(text),
            ..RenderOptions::default()
        };
        let drawn = [
            timelines[0].drawing_into(&options, &timelines[1]),
            timelines[1].drawing(&options),
        ];
        let rests =
            [0, 1].map(|i| Frame::at_rest(render_slide(&d, i, &drawn[i]).expect("renders")));
        let side = |i: usize| SlidePicture {
            rest: &rests[i],
            timeline: &timelines[i],
        };
        let played = transition_into(&d, 1, side(0), side(1), ms).expect("composes");
        assert_eq!(played.approximated, vec![]);
        played.frame.list.validate().expect("a valid list");
        [words(&rests[0]), words(&rests[1]), words(&played.frame)]
    })
}

/// [`text_box`] named for the pair, its box at `(x, y, w, h)` points turned by `rot` degrees, its text
/// of `size` points.
fn text(line: &str, (x, y, w, h): (i64, i64, i64, i64), rot: i64, size: i64) -> String {
    let e = 12_700;
    text_box(2, &[line])
        .replace(r#"name="text 2""#, r#"name="!!text""#)
        .replace("<a:xfrm>", &format!(r#"<a:xfrm rot="{}">"#, rot * 60_000))
        .replace(
            &format!(
                r#"<a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>"#,
                120 * e,
                60 * e,
                720 * e,
                420 * e
            ),
            &format!(
                r#"<a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>"#,
                x * e,
                y * e,
                w * e,
                h * e
            ),
        )
        .replace(r#"sz="5400""#, &format!(r#"sz="{}""#, size * 100))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn apart(a: Word, b: Word) -> f64 {
    libm::hypot(b.origin.x - a.origin.x, b.origin.y - a.origin.y)
}

#[test]
fn the_words_of_an_equal_text_go_to_their_places_and_grow_to_their_size() {
    let [from, into, now] = morphed(
        &text("Alpha Bravo", (40, 40, 400, 100), 0, 20),
        &text("Alpha Bravo", (300, 240, 600, 200), 0, 60),
        HALF,
    );
    // Both slides draw a word alike, so it is drawn once.
    assert_eq!((from.len(), into.len(), now.len()), (2, 2, 2));
    for ((a, b), w) in from.iter().zip(&into).zip(&now) {
        assert!(
            near(w.origin.x, f64::midpoint(a.origin.x, b.origin.x)),
            "{w:?}"
        );
        assert!(
            near(w.origin.y, f64::midpoint(a.origin.y, b.origin.y)),
            "{w:?}"
        );
        assert!(near(w.size.0, f64::midpoint(a.size.0, b.size.0)), "{w:?}");
        assert!(near(w.size.1, f64::midpoint(a.size.1, b.size.1)), "{w:?}");
        assert!(near(w.opacity, 1.0), "{w:?}");
    }
}

#[test]
fn a_word_in_two_colours_is_mixed_of_both_drawings_on_one_place() {
    let line = text("Alpha", (40, 40, 400, 100), 0, 20);
    let [_, _, now] = morphed(
        &line,
        &text("Alpha", (300, 240, 600, 200), 0, 60).replace("FFFFFF", "FF0000"),
        HALF,
    );
    let [a, b] = now[..] else {
        panic!("{now:?}");
    };
    assert!(a.outgoing && !b.outgoing);
    assert!(near(apart(a, b), 0.0) && near(a.size.1, b.size.1));
    assert!(near(a.opacity, 0.5) && near(b.opacity, 0.5));
}

#[test]
fn a_letter_keeps_its_form_whatever_letter_follows_it() {
    let line = |letters: &str| text(letters, (40, 40, 400, 100), 0, 40);
    // `A` before `V` stands closer to it than an `A` at the end reaches.
    let [from, _, now] = morphed_by(
        "byChar",
        &line("AV"),
        &line("VA").replace("FFFFFF", "FF0000"),
        HALF,
    );
    assert_eq!(now.len(), 4);
    for w in &now {
        assert!(near(w.size.0, from[0].size.0), "{w:?}");
        assert!(near(w.size.1, from[0].size.1), "{w:?}");
    }
}

#[test]
fn an_equal_text_turns_as_a_whole() {
    let line = "Alpha Bravo";
    let [from, _, now] = morphed(
        &text(line, (300, 200, 360, 120), 0, 40),
        &text(line, (300, 200, 360, 120), 90, 40),
        HALF,
    );
    assert_eq!(now.len(), 2);
    for w in &now {
        assert!(near(w.turn, 45.0), "{w:?}");
    }
    // The words keep their distance on the way: a straight way for each would draw them together.
    assert!(near(apart(now[0], now[1]), apart(from[0], from[1])));
}

#[test]
fn two_texts_that_differ_are_mixed_whole_in_the_box_between() {
    let [from, into, now] = morphed(
        &text("Alpha", (40, 40, 300, 100), 0, 40),
        &text("Alpha Bravo", (40, 40, 600, 100), 0, 40),
        HALF,
    );
    let widths: Vec<(bool, f64)> = now.iter().map(|w| (w.outgoing, w.size.0)).collect();
    let (a, b) = (from[0].size.0, into[0].size.0);
    assert_eq!(widths.len(), 3);
    for (outgoing, width) in widths {
        // The box between is 450 pt wide.
        let whole = if outgoing { a * 1.5 } else { b * 0.75 };
        assert!(near(width, whole), "{outgoing} {width} {whole}");
    }
}

#[test]
fn a_text_only_one_side_holds_goes_in_its_own_size() {
    let (lettered, empty) = (
        text("Alpha", (40, 40, 300, 100), 0, 40),
        text("", (40, 40, 600, 200), 0, 40),
    );
    let [from, _, now] = morphed(&lettered, &empty, QUARTER);
    assert_eq!(now.len(), 1);
    assert!(near(now[0].origin.x, from[0].origin.x) && near(now[0].size.0, from[0].size.0));
    // It is gone after the first third of the way.
    assert!(near(now[0].opacity, 0.25), "{:?}", now[0]);
    let [_, into, now] = morphed(&empty, &lettered, HALF);
    assert!(near(now[0].size.0, into[0].size.0) && near(now[0].opacity, 0.0));
}

#[test]
fn the_parts_of_a_word_a_line_breaks_go_to_their_lines() {
    let line = "Alphabravocharlie";
    let [from, into, now] = morphed(
        &text(line, (40, 40, 800, 100), 0, 40),
        &text(line, (40, 40, 160, 300), 0, 40),
        HALF,
    );
    assert_eq!(from.len(), 1);
    assert!(into.len() > 1);
    assert_eq!(now.len(), into.len());
    for (w, to) in now.iter().zip(&into) {
        assert!(near(
            w.origin.y,
            f64::midpoint(from[0].origin.y, to.origin.y)
        ));
        assert!(near(w.opacity, 1.0));
    }
}
