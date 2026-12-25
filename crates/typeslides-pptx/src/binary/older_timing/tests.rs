use std::sync::Arc;

use super::super::test_records::{Listed, atom, container};
use super::super::text::{Para, Run};
use super::*;

const CLICK: u32 = Animation::SHAPE;
const ITSELF: u32 = Animation::SHAPE | Animation::BY_ITSELF;

/// The animation an atom with these fields states.
fn animation(flags: u32, delay: i32, order: i16, bytes: [u8; 5]) -> Option<Animation> {
    let mut data = vec![0x33, 0x66, 0x99, 0xFE];
    data.extend(flags.to_le_bytes());
    data.extend(0u32.to_le_bytes());
    data.extend(delay.to_le_bytes());
    data.extend(order.to_le_bytes());
    data.extend([1, 0]);
    data.extend(bytes);
    data.extend([0; 3]);
    let info = container(
        kind::ANIMATION_INFO,
        &[atom(kind::ANIMATION_INFO_ATOM, &data)],
    );
    Animation::read(&Record::read(&info).unwrap().0)
}

fn shape(spid: u32, animation: Option<Animation>) -> Shape {
    Shape {
        spid,
        shape_type: 1,
        animation,
        ..Shape::default()
    }
}

/// A text whose paragraphs stand on the levels given.
fn text(paragraphs: &[(&str, u16)]) -> Text {
    let mut text = Text::default();
    for (i, (chars, level)) in paragraphs.iter().enumerate() {
        if i > 0 {
            text.chars.push(0x0D);
        }
        text.chars.extend(chars.encode_utf16());
        text.paras.push(Run {
            count: chars.encode_utf16().count() + 1,
            level: *level,
            props: Para::default(),
        });
    }
    text
}

fn with_text(mut shape: Shape, paragraphs: &[(&str, u16)]) -> Shape {
    shape.text = Some(Arc::new(text(paragraphs)));
    shape
}

/// The timing of a page with these shapes, how many animations were left out, and whether the
/// writing went past `cap`.
fn timing(shapes: &[Shape], cap: usize) -> (String, usize, bool) {
    let listed = Listed::default();
    let cx = listed.context(cap);
    let xml = older_timing(shapes, &cx, &mut Rels::default());
    let left = cx.left.borrow().get(&Left::Animation).copied();
    (xml, left.unwrap_or(0), cx.exceeded.get())
}

/// What follows each `mark` in `xml`, up to the next quotation mark.
fn each<'a>(xml: &'a str, mark: &str) -> Vec<&'a str> {
    xml.split(mark)
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect()
}

#[test]
fn a_shape_flies_in_from_the_left_at_a_click() {
    let shapes = [shape(4, animation(CLICK, 0, 1, [1, 12, 0, 0, 0]))];
    let (xml, left, _) = timing(&shapes, 1 << 20);
    assert_eq!(left, 0);
    assert_eq!(each(&xml, "presetID=\""), ["2"]);
    assert_eq!(each(&xml, "presetSubtype=\""), ["8"]);
    assert_eq!(each(&xml, "nodeType=\"")[4], "clickEffect");
    assert_eq!(
        each(&xml, "<p:strVal val=\""),
        ["visible", "0-#ppt_w/2", "#ppt_x", "#ppt_y", "#ppt_y"]
    );
    assert!(xml.contains("<p:bldP spid=\"4\" grpId=\"0\" animBg=\"1\" autoUpdateAnimBg=\"0\"/>"));
}

#[test]
fn shapes_appear_in_their_order_and_by_themselves_once_the_one_before_has_ended() {
    let shapes = [
        shape(4, animation(ITSELF, 2_000, 3, [1, 0, 0, 0, 0])),
        shape(5, animation(ITSELF, 1_000, 2, [1, 10, 0, 0, 0])),
        shape(6, animation(CLICK, 0, 1, [1, 12, 12, 0, 0])),
    ];
    let (xml, ..) = timing(&shapes, 1 << 20);
    assert_eq!(each(&xml, "presetID=\""), ["7", "22", "1"]);
    // The second waits 1 s and lasts 0.5 s, so the third stands 6.5 s after the click.
    let groups: Vec<&str> = xml
        .split("Group\"><p:stCondLst><p:cond delay=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert_eq!(groups, ["0", "5000", "6500"]);
}

#[test]
fn a_paragraph_below_the_level_of_the_build_appears_with_the_one_above_it() {
    let lines = [("one", 0), ("under", 1), ("", 0), ("two", 0)];
    let build = |flags| {
        let own = shape(4, animation(flags, 0, 1, [2, 0, 0, 0, 0]));
        timing(&[with_text(own, &lines)], 1 << 20).0
    };
    let xml = build(0);
    assert_eq!(each(&xml, "<p:pRg st=\""), ["0", "1", "3"]);
    let starts: Vec<&str> = (each(&xml, "nodeType=\"").into_iter())
        .filter(|kind| kind.ends_with("Effect"))
        .collect();
    assert_eq!(starts, ["clickEffect", "withEffect", "clickEffect"]);
    assert!(xml.contains("build=\"p\" autoUpdateAnimBg=\"0\"/>"));
    let reversed = build(Animation::REVERSED);
    assert_eq!(each(&reversed, "<p:pRg st=\""), ["3", "0", "1"]);
    assert!(reversed.contains(" rev=\"1\""));
}

#[test]
fn a_text_appears_word_by_word_and_letter_by_letter() {
    let by = |by| {
        let own = shape(4, animation(CLICK, 0, 1, [1, 10, 0, 0, by]));
        timing(&[with_text(own, &[("two words", 0)])], 1 << 20).0
    };
    assert!(by(1).contains("<p:iterate type=\"wd\"><p:tmPct val=\"100000\"/></p:iterate>"));
    assert!(by(1).contains("dur=\"300\""));
    assert!(by(2).contains("<p:iterate type=\"lt\">"));
    assert!(by(2).contains("dur=\"75\""));
}

#[test]
fn a_shape_that_only_appears_does_so_as_the_time_of_an_effect_ends() {
    let by = |by| {
        let own = shape(4, animation(CLICK, 0, 1, [1, 0, 0, 0, by]));
        timing(&[with_text(own, &[("two words", 0)])], 1 << 20).0
    };
    assert!(by(0).contains("dur=\"1\" fill=\"hold\"><p:stCondLst><p:cond delay=\"499\"/>"));
    assert!(by(2).contains("<p:iterate type=\"lt\"><p:tmAbs val=\"75\"/></p:iterate>"));
    assert!(by(2).contains("dur=\"1\" fill=\"hold\"><p:stCondLst><p:cond delay=\"74\"/>"));
}

#[test]
fn what_follows_an_effect_is_written_under_it() {
    let after = |after| {
        let own = shape(4, animation(CLICK, 0, 1, [1, 0, 0, after, 0]));
        timing(&[own], 1 << 20).0
    };
    assert!(!after(0).contains("subTnLst"));
    assert!(after(1).contains("<p:to><a:srgbClr val=\"336699\"/></p:to></p:animClr>"));
    assert!(after(2).contains("masterRel=\"nextClick\" afterEffect=\"1\"/>"));
    assert!(after(3).contains("masterRel=\"sameClick\" afterEffect=\"1\""));
}

#[test]
fn a_shape_that_states_no_order_or_no_build_is_not_animated() {
    let shapes = [
        shape(4, animation(CLICK, 0, -1, [1, 12, 0, 0, 0])),
        shape(5, animation(CLICK, 0, 1, [0, 12, 0, 0, 0])),
        shape(6, animation(CLICK, 0, 1, [0xFE, 12, 0, 0, 0])),
        shape(7, None),
    ];
    assert_eq!(timing(&shapes, 1 << 20), (String::new(), 0, false));
}

#[test]
fn an_effect_the_format_does_not_know_is_counted_and_left_out() {
    let shapes = [
        shape(4, animation(CLICK, 0, 1, [1, 200, 9, 0, 0])),
        shape(5, animation(CLICK, 0, 2, [1, 12, 29, 0, 0])),
    ];
    assert_eq!(timing(&shapes, 1 << 20), (String::new(), 2, false));
}

#[test]
fn an_atom_that_ends_too_soon_states_no_animation() {
    let info = container(
        kind::ANIMATION_INFO,
        &[atom(kind::ANIMATION_INFO_ATOM, &[0; 24])],
    );
    assert_eq!(Animation::read(&Record::read(&info).unwrap().0), None);
}

#[test]
fn a_timeline_longer_than_a_part_may_be_is_not_written() {
    let lines = vec![("a", 0); 20_000];
    let own = shape(4, animation(ITSELF, i32::MAX, 1, [2, 12, 28, 1, 2]));
    let (xml, _, exceeded) = timing(&[with_text(own, &lines)], 1 << 20);
    assert_eq!((xml.as_str(), exceeded), ("", true));
}
