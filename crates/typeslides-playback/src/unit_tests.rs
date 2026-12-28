//! Effects played over a shape's text word by word and letter by letter (`p:iterate`) and on a
//! range of its characters (`p:charRg`), drawn from the slide at rest the render draws with its
//! text units.

use std::f64::consts::PI;

use typecore_draw::{Affine, DisplayList, Rect};
use typecore_text::units::TextUnit;
use typeslides_model::deck::Deck;
use typeslides_render::{
    RenderOptions, TextRangeBox, TextUnitPlace, letter_key, render_slide, word_key,
};

use crate::paragraph_tests::{text_box, with_fonts};
use crate::targets::{Groups, MAX_GROUPS, Rest, Target, pieces};
use crate::tests::{deck, effect, holds, show_to, slide_xml, timing};
use crate::timeline::{Copies, MAX_COPIES, TextRange, UnitTarget};
use crate::{At, Frame, SlideTimeline, play};

/// The slide at `index` drawn at rest as its timeline asks, with the app font set.
pub(crate) fn rest(deck: &Deck, index: usize, timeline: &SlideTimeline) -> Frame {
    with_fonts(|text| {
        let options = timeline.drawing(&RenderOptions {
            text: Some(text),
            ..RenderOptions::default()
        });
        Frame::at_rest(render_slide(deck, index, &options).expect("renders"))
    })
}

/// A fade entrance of shape `spid` lasting `dur`, played over its text by `iterate` (a whole
/// `p:iterate`), as PowerPoint writes 「페이드」 set to play by word or by letter.
pub(crate) fn fade_by(id: u32, spid: u32, dur: u32, iterate: &str) -> String {
    let target = format!(r#"<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>"#);
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" grpId="0" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst>{iterate}<p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{target}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{}" dur="{dur}"/>{target}</p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>"#,
        id + 1,
        id + 2
    )
}

fn slide(text: &[&str], effect: &str) -> Deck {
    deck(&[slide_xml(
        &text_box(2, text),
        "308080",
        "",
        &timing(&[vec![effect.to_owned()]]),
    )])
}

#[test]
fn a_fade_by_word_shows_each_word_on_its_own_time() {
    // Two words, each fading in over 1000 ms, the second starting half a word's play later.
    let d = slide(
        &["Alpha bravo"],
        &fade_by(
            10,
            2,
            1000,
            r#"<p:iterate type="wd"><p:tmPct val="50000"/></p:iterate>"#,
        ),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    assert!(tl.draws_text_units() && tl.draws_text_ranges());
    assert_eq!(
        tl.step_end(1),
        Some(1500),
        "the last word ends 500 ms after the first"
    );
    let frame = rest(&d, 0, &tl);
    let shape = tl.targets()["2"].key.clone();
    let (first, second) = (word_key(&shape, 0, 0, 0), word_key(&shape, 0, 1, 0));
    assert!(holds(&frame.list, &first) && holds(&frame.list, &second));

    let start = play(&frame, &tl, &At::step(0, 0)).expect("plays");
    assert!(start.approximated.is_empty(), "{:?}", start.approximated);
    assert!(holds(&start.frame.list, &shape), "the shape itself stays");
    assert!(!holds(&start.frame.list, &first) && !holds(&start.frame.list, &second));

    let early = play(&frame, &tl, &At::step(1, 400)).expect("plays");
    assert!(holds(&early.frame.list, &first) && !holds(&early.frame.list, &second));
    let late = play(&frame, &tl, &At::step(1, 600)).expect("plays");
    assert!(holds(&late.frame.list, &first) && holds(&late.frame.list, &second));
}

#[test]
fn a_fade_by_letter_backwards_starts_from_the_last_letter() {
    let d = slide(
        &["abc"],
        &fade_by(
            10,
            2,
            500,
            r#"<p:iterate type="lt" backwards="1"><p:tmAbs val="100"/></p:iterate>"#,
        ),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    assert_eq!(
        tl.step_end(1),
        Some(700),
        "three letters 100 ms apart, 500 ms each"
    );
    let frame = rest(&d, 0, &tl);
    let shape = tl.targets()["2"].key.clone();
    let letters: Vec<String> = (0..3).map(|i| letter_key(&shape, 0, i)).collect();
    assert!(letters.iter().all(|k| holds(&frame.list, k)));
    let at = play(&frame, &tl, &At::step(1, 150)).expect("plays");
    let shown: Vec<bool> = letters.iter().map(|k| holds(&at.frame.list, k)).collect();
    assert_eq!(
        shown,
        [false, true, true],
        "the last two letters have started"
    );
}

#[test]
fn a_character_range_targets_the_letters_it_covers() {
    let effect = r#"<p:par><p:cTn id="10" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="11" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"><p:txEl><p:charRg st="1" end="3"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par>"#;
    let d = slide(&["abcd"], effect);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let frame = rest(&d, 0, &tl);
    let shape = tl.targets()["2"].key.clone();
    let start = play(&frame, &tl, &At::step(0, 0)).expect("plays");
    let shown: Vec<bool> = (0..4)
        .map(|i| holds(&start.frame.list, &letter_key(&shape, 0, i)))
        .collect();
    assert_eq!(
        shown,
        [true, false, false, true],
        "letters 1 and 2 wait for the click"
    );
}

/// Shape 2's letters `st` to `end` turned by 100 degrees over a second, on a click.
fn turned_range(paragraphs: &[&str], st: u32, end: u32) -> (SlideTimeline, Frame) {
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:animRot by="6000000"><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"><p:txEl><p:charRg st="{st}" end="{end}"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot></p:childTnLst></p:cTn></p:par>"#
    );
    let d = slide(paragraphs, &effect);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let frame = rest(&d, 0, &tl);
    (tl, frame)
}

#[test]
fn a_character_range_over_two_lines_turns_each_line_about_its_own_middle() {
    // The third and fourth letters, the paragraph's end and the two letters after it.
    let (tl, frame) = turned_range(&["abcd", "ef"], 2, 7);
    let state = tl.state_in(&frame, &At::step(1, 500));
    let shapes: Vec<_> = state.shapes.values().collect();
    assert_eq!(shapes.len(), 2, "{:?}", state.shapes.keys());
    assert!(shapes.iter().all(|s| (s.rot - 50.0).abs() < 1e-9));
    assert!(shapes[0].cy < shapes[1].cy && shapes[0].cx > shapes[1].cx);
}

#[test]
fn a_character_range_that_ends_before_it_starts_is_the_whole_text_and_one_past_it_is_nothing() {
    let (tl, frame) = turned_range(&["abcd", "ef"], 5, 2);
    let state = tl.state_in(&frame, &At::step(1, 500));
    let whole = state.shapes.values().next().expect("the whole text");
    assert_eq!(state.shapes.len(), 1);
    let (lines, frame) = turned_range(&["abcd", "ef"], 0, 7);
    let lines = lines.state_in(&frame, &At::step(1, 500));
    let level = |k: usize| lines.shapes.values().nth(k).map_or(0.0, |s| s.cy);
    assert!((whole.cy - (level(0) + level(1)) / 2.0).abs() < 1e-6);
    for (st, end) in [(3, 3), (20, 30)] {
        let (tl, frame) = turned_range(&["abcd", "ef"], st, end);
        assert!(tl.state_in(&frame, &At::step(1, 500)).shapes.is_empty());
    }
}

/// One effect of `turns` turns on each range of `ranges`, over `lines` paragraphs of a letter.
fn turned_often(lines: usize, turns: usize, ranges: &[(u32, u32)]) -> (SlideTimeline, Frame) {
    let mut turn = String::new();
    for (r, (st, end)) in ranges.iter().enumerate() {
        for t in 0..turns {
            let id = 11 + r * turns + t;
            turn.push_str(&format!(
                r#"<p:animRot by="60000"><p:cBhvr><p:cTn id="{id}" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="2"><p:txEl><p:charRg st="{st}" end="{end}"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#
            ));
        }
    }
    in_one_effect(lines, &turn)
}

/// The behaviours `behaviours` of one effect on a click, over `lines` paragraphs of a letter.
fn in_one_effect(lines: usize, behaviours: &str) -> (SlideTimeline, Frame) {
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par>"#
    );
    let d = slide(&vec!["a"; lines], &effect);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let frame = rest(&d, 0, &tl);
    (tl, frame)
}

/// How many pieces each range of the slide plays as, and how many plays of a behaviour on a piece
/// they make together.
fn pieces_of(tl: &SlideTimeline, frame: &Frame) -> (Vec<usize>, usize) {
    let timeline = &tl.timing.timeline;
    let (targets, _) = tl.targets_in(timeline, frame.parts());
    let units = &timeline.units;
    let each = |id: &String| pieces(&targets, id).count();
    let plays = units
        .iter()
        .map(|(id, unit)| each(id) * unit.named.behaviours)
        .sum();
    (units.keys().map(each).collect(), plays)
}

#[test]
fn many_effects_on_ranges_of_many_lines_play_on_a_bounded_number_of_pieces() {
    let whole = u32::try_from(2 * 200).expect("a small number");
    // 200 lines by 200 turns is past the bound: the range turns as one piece.
    let (tl, frame) = turned_often(200, 200, &[(0, whole)]);
    assert_eq!(pieces_of(&tl, &frame), (vec![1], 200));
    let state = tl.state_in(&frame, &At::step(1, 500));
    assert_eq!(state.shapes.len(), 1);
    assert!(
        state
            .approximated
            .iter()
            .any(|u| u.what.contains("more lines than its effects play apart")),
        "{:?}",
        state.approximated
    );
    // Each of two ranges is within it and the two together are not: the bound is the slide's.
    let (tl, frame) = turned_often(200, 100, &[(0, whole), (2, whole)]);
    let (each, plays) = pieces_of(&tl, &frame);
    assert_eq!(each, [200, 1]);
    assert!(plays <= MAX_COPIES, "{plays}");
}

/// Every position goes through the values of a behaviour once for each line it plays on.
#[test]
fn an_effect_of_many_values_plays_on_its_lines_within_the_values_of_the_copies() {
    let moved = |values: usize| {
        let values: String = (0..values)
            .map(|i| format!(r#"<p:tav tm="{i}"><p:val><p:fltVal val="{i}"/></p:val></p:tav>"#))
            .collect();
        in_one_effect(
            200,
            &format!(
                r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="2"><p:txEl><p:charRg st="0" end="400"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>style.rotation</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst>{values}</p:tavLst></p:anim>"#
            ),
        )
    };
    let (tl, frame) = moved(100);
    assert_eq!(pieces_of(&tl, &frame), (vec![200], 200));
    let (tl, frame) = moved(6_000);
    assert_eq!(pieces_of(&tl, &frame), (vec![1], 1));
}

#[test]
fn several_effects_on_a_text_of_several_lines_keep_every_line_a_piece() {
    let (tl, frame) = turned_often(12, 10, &[(0, 24), (2, 10)]);
    assert_eq!(pieces_of(&tl, &frame).0, [12, 4]);
    let state = tl.state_in(&frame, &At::step(1, 500));
    assert!(state.approximated.is_empty(), "{:?}", state.approximated);
}

#[test]
fn text_units_drawn_without_paragraph_groups_leave_the_drawing_as_it_rests() {
    let d = slide(&["Alpha bravo", "charlie"], "");
    with_fonts(|text| {
        let plain = RenderOptions {
            text: Some(text),
            ..RenderOptions::default()
        };
        let units = RenderOptions {
            text_units: true,
            ..plain
        };
        let a = render_slide(&d, 0, &plain).expect("renders");
        let b = render_slide(&d, 0, &units).expect("renders");
        assert_eq!(
            a.list, b.list,
            "words are grouped only inside paragraph groups"
        );
        assert!(b.text_ranges.is_empty());
    });
}

#[test]
fn a_break_between_paragraphs_takes_a_word_turn_and_white_space_no_letter_turn() {
    let by_word = slide(
        &["Alpha bravo", "charlie"],
        &fade_by(
            10,
            2,
            600,
            r#"<p:iterate type="wd"><p:tmPct val="50000"/></p:iterate>"#,
        ),
    );
    let tl = SlideTimeline::read(&by_word, 0).expect("reads");
    // Three words and one break, 300 ms apart: the last word starts at 900 ms.
    assert_eq!(tl.step_end(1), Some(1500));
    let by_letter = slide(
        &["ab c"],
        &fade_by(
            10,
            2,
            600,
            r#"<p:iterate type="lt"><p:tmAbs val="100"/></p:iterate>"#,
        ),
    );
    let tl = SlideTimeline::read(&by_letter, 0).expect("reads");
    // Three letters, the space between them none: the last starts at 200 ms.
    assert_eq!(tl.step_end(1), Some(800));
}

#[test]
fn an_iterate_over_a_text_without_letters_plays_once() {
    for unit in ["wd", "lt"] {
        for text in [&[""][..], &["", ""][..]] {
            let iterate = format!(r#"<p:iterate type="{unit}"><p:tmPct val="50000"/></p:iterate>"#);
            let d = slide(text, &fade_by(10, 2, 600, &iterate));
            let tl = SlideTimeline::read(&d, 0).expect("reads");
            assert_eq!(tl.step_end(1), Some(600), "{unit} over {text:?}");
            assert_eq!(
                tl.clips().steps[1].clips().count(),
                1,
                "{unit} over {text:?}"
            );
            assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
        }
    }
}

#[test]
fn an_iterate_over_too_many_units_plays_once_and_is_reported() {
    let letters = "a".repeat(2100);
    let d = slide(
        &[letters.as_str()],
        &fade_by(
            10,
            2,
            500,
            r#"<p:iterate type="lt"><p:tmAbs val="10"/></p:iterate>"#,
        ),
    );
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(
        tl.step_end(1),
        Some(500),
        "played once over the whole shape"
    );
    assert!(
        tl.unplayed().iter().any(|u| u.what.contains("more units")),
        "{:?}",
        tl.unplayed()
    );
}

/// A copy for a letter holds every value of its behaviour.
#[test]
fn an_iterate_whose_copies_hold_too_many_values_plays_once_and_is_reported() {
    let letters = "a".repeat(1000);
    let value = r#"<p:tav tm="50000"><p:val><p:fltVal val="1"/></p:val></p:tav>"#;
    let list = value.repeat(2000);
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:iterate type="lt"><p:tmAbs val="10"/></p:iterate><p:childTnLst><p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="11" dur="500" fill="hold"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst>{list}</p:tavLst></p:anim></p:childTnLst></p:cTn></p:par>"#
    );
    let d = slide(&[letters.as_str()], &effect);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(
        tl.step_end(1),
        Some(500),
        "played once over the whole shape"
    );
    assert!(
        tl.unplayed().iter().any(|u| u.what.contains("more units")),
        "{:?}",
        tl.unplayed()
    );
}

#[test]
fn the_copies_of_a_slides_iterates_are_bounded_together() {
    // Each click fades 2000 letters in, two behaviours a letter: eight clicks make 32000 copies,
    // the ninth would pass the bound and plays once.
    let letters = "a".repeat(2000);
    let clicks: Vec<Vec<String>> = (0..9)
        .map(|k| {
            vec![fade_by(
                10 + 10 * k,
                2,
                500,
                r#"<p:iterate type="lt"><p:tmAbs val="1"/></p:iterate>"#,
            )]
        })
        .collect();
    let d = deck(&[slide_xml(
        &text_box(2, &[letters.as_str()]),
        "308080",
        "",
        &timing(&clicks),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert_eq!(tl.step_end(8), Some(1999 + 500));
    assert_eq!(tl.step_end(9), Some(500));
    assert!(tl.unplayed().iter().any(|u| u.what.contains("more units")));
}

/// A frame that draws `boxes`.
fn drawing(boxes: Vec<TextRangeBox>) -> Frame {
    Frame {
        list: DisplayList::new(1.0, 1.0).expect("a list"),
        faces: Vec::new(),
        text_ranges: boxes,
        graphic_parts: Vec::new(),
    }
}

/// The box of paragraph `paragraph` of the shape `s/0`, or of its letter `letter`.
fn text_box_of(paragraph: usize, letter: Option<usize>) -> TextRangeBox {
    TextRangeBox {
        shape: "s/0".into(),
        paragraph,
        key: match letter {
            Some(letter) => format!("s/0#p{paragraph}l{letter}"),
            None => format!("s/0#p{paragraph}"),
        },
        frame: Rect::new(letter.unwrap_or(0) as f64, paragraph as f64, 1.0, 1.0),
        to_page: Affine::IDENTITY,
        unit: letter.map(|index| TextUnitPlace {
            unit: TextUnit::Letter,
            index,
            part: 0,
        }),
    }
}

fn shape_drawn() -> Target {
    Target {
        key: "s/0".into(),
        parts: Vec::new(),
        rest: Rest {
            cx: 0.0,
            cy: 0.0,
            w: 1.0,
            h: 1.0,
            rot: 0.0,
        },
    }
}

#[test]
fn each_unit_is_found_by_its_place() {
    const COUNT: usize = 40_000;
    let frame = drawing((0..COUNT).map(|i| text_box_of(0, Some(i))).collect());
    let mut groups = Groups::of(frame.parts());
    for i in 0..COUNT {
        let unit = UnitTarget {
            shape: "2".into(),
            units: vec![(0, TextUnit::Letter, i..i + 1)],
            by_line: false,
            named: Copies::default(),
        };
        let found = groups.units(&unit, &shape_drawn());
        assert!(!found.as_one);
        assert_eq!(found.targets.len(), 1);
        assert_eq!(found.targets[0].key, format!("s/0#p0l{i}"));
    }
}

/// Ranges that lie one over another each cover the paragraphs they share: they are found until
/// they come to the most groups a position draws.
#[test]
fn ranges_over_the_same_paragraphs_come_out_of_one_amount() {
    const HELD: usize = 1000;
    let range = |first: usize, last: usize| TextRange {
        shape: "2".into(),
        first,
        last,
    };
    let frame = drawing((0..HELD).map(|p| text_box_of(p, None)).collect());
    let mut groups = Groups::of(frame.parts());
    let whole = range(0, usize::MAX);
    for _ in 0..MAX_GROUPS / HELD {
        let found = groups.range(&whole, &shape_drawn()).expect("found");
        assert_eq!(found.parts.len(), HELD - 1);
    }
    assert!(!groups.spent());
    assert_eq!(groups.range(&whole, &shape_drawn()), None);
    assert!(groups.spent());
    assert_eq!(groups.range(&range(0, 0), &shape_drawn()), None);

    // A drawing that holds none of them takes nothing.
    let empty = drawing(Vec::new());
    let mut groups = Groups::of(empty.parts());
    for _ in 0..=MAX_GROUPS / HELD {
        assert_eq!(groups.range(&whole, &shape_drawn()), None);
    }
    assert!(!groups.spent());
}

/// An effect over two words, played word by word 300 ms apart with each word's play 600 ms,
/// its `p:cTn` stating `extra` and holding `behaviour` (a whole behaviour on shape 2).
fn by_word(extra: &str, behaviour: &str) -> Deck {
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="42" presetClass="path" presetSubtype="0"{extra} grpId="0" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:iterate type="wd"><p:tmPct val="50000"/></p:iterate><p:childTnLst>{behaviour}</p:childTnLst></p:cTn></p:par>"#
    );
    slide(&["Alpha bravo"], &effect)
}

#[test]
fn an_iterated_effects_acceleration_shapes_each_units_own_play() {
    let path = r#"<p:animMotion origin="layout" path="M 0 0 L 0.25 0 E" pathEditMode="relative" ptsTypes="AA"><p:cBhvr><p:cTn id="11" dur="600" fill="hold"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"#;
    let d = by_word(r#" accel="50000" decel="50000" fill="hold""#, path);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    let frame = rest(&d, 0, &tl);
    let cx = |t: u32, unit: &str| tl.state_in(&frame, &At::step(1, t)).shapes[unit].cx;
    // Each word stands where it rests when its own play starts (0 ms and 300 ms).
    let at =
        |t: u32, unit: &str| cx(t, unit) - cx(if unit.ends_with("w0") { 0 } else { 300 }, unit);
    let whole = at(600, "2#p0w0");
    assert!(whole > 0.0);
    // A quarter into the first word's play its motion has eased in along PowerPoint's
    // raised-cosine ramp to 0.25 - 0.5 / pi of the way and half way through to half, and the
    // second word, starting 300 ms later, eases the same way over its own play.
    let quarter = 0.25 - 0.5 / PI;
    let share = |t: u32, unit: &str| at(t, unit) / whole;
    assert!(
        (share(150, "2#p0w0") - quarter).abs() < 1e-6,
        "{}",
        share(150, "2#p0w0")
    );
    assert!((share(300, "2#p0w0") - 0.5).abs() < 1e-6);
    assert!(
        (share(450, "2#p0w1") - quarter).abs() < 1e-6,
        "{}",
        share(450, "2#p0w1")
    );
}

#[test]
fn an_iterated_effect_removing_its_values_removes_them_when_its_last_unit_ends() {
    let colour = r#"<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr override="childStyle"><p:cTn id="11" dur="600" fill="hold"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>style.color</p:attrName></p:attrNameLst></p:cBhvr><p:to><a:srgbClr val="FF0000"/></p:to></p:animClr>"#;
    let d = by_word(r#" fill="remove""#, colour);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let frame = rest(&d, 0, &tl);
    let coloured = |t: u32| {
        let state = tl.state_in(&frame, &At::step(1, t));
        state
            .shapes
            .get("2#p0w0")
            .is_some_and(|s| !s.style.text.is_empty())
    };
    // The first word's play ends at 600 ms, the second's at 900 ms.
    assert!(
        coloured(800),
        "held after its own play while the next word plays"
    );
    assert!(!coloured(950), "gone once the last word has ended");
}

/// An entrance of the characters `st` to `end` of shape 2's text.
fn show(id: u32, st: u32, end: u32) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"><p:txEl><p:charRg st="{st}" end="{end}"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par>"#,
        id + 1
    )
}

#[test]
fn character_ranges_count_their_letters_against_the_copies_bound() {
    // Two ranges of 20000 letters each: the first is drawn letter by letter, the second would
    // pass the bound of 32768 and is reported.
    let letters = "a".repeat(40_000);
    let d = deck(&[slide_xml(
        &text_box(2, &[letters.as_str()]),
        "308080",
        "",
        &timing(&[vec![show(10, 0, 20_000)], vec![show(20, 20_000, 40_000)]]),
    )]);
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(
        tl.unplayed()
            .iter()
            .any(|u| u.what.contains("character range over more letters")),
        "{:?}",
        tl.unplayed()
    );
    let units = &tl.timing.timeline.units;
    assert_eq!(units.len(), 1);
    // The accepted range is held as one run of letters, not a list of each.
    assert!(units.values().all(|u| u.units.len() == 1));
    assert_eq!(
        units.values().map(|u| u.each().count()).sum::<usize>(),
        20_000
    );
}

/// A slide whose effects name more paragraphs than a position draws apart plays the ones found and
/// reports the rest once.
#[test]
fn a_position_past_the_groups_it_draws_reports_it_once() {
    const PARAGRAPHS: usize = 700;
    let lines = ["a"; PARAGRAPHS];
    let whole = PARAGRAPHS - 1;
    let shown = |ranges: usize| {
        let sets: String = (0..ranges)
            .map(|k| {
                let target = format!(
                    r#"<p:spTgt spid="2"><p:txEl><p:pRg st="0" end="{}"/></p:txEl></p:spTgt>"#,
                    whole + k
                );
                show_to(20 + k as u32, &format!("<p:tgtEl>{target}</p:tgtEl>"))
            })
            .collect();
        let d = slide(&lines, &effect(10, 1, "entr", "clickEffect", &sets));
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        let state = tl.state_in(&rest(&d, 0, &tl), &At::step(1, 1));
        let reports = state.approximated.iter();
        reports
            .filter(|u| u.what.contains("draws apart at a time"))
            .count()
    };
    assert_eq!(shown(9), 0);
    assert_eq!(shown(MAX_GROUPS / PARAGRAPHS + 1), 1);
}
