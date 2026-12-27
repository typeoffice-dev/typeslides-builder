//! How much of a slide's timing is read again when containers inside one another each start anew with
//! what comes on it.

use crate::paragraph_tests::text_box;
use crate::play;
use crate::stage_tests::{NOW, Running, Tree, WITH_SLIDE, dials, on, running};
use crate::tests::{deck, rest};

const TOO_OFTEN: &str = "effects started more often than a slide plays them";

/// A show whose slide turns the dial 2 for a second inside `levels` containers, each of which starts
/// with the one around it and again with a click on the shape 7, which has just come.
fn clicked(levels: usize) -> Running {
    let tree = Tree::default();
    let turn = tree.turn(2, 1000, "", "");
    clicked_around(&tree, levels, &turn)
}

/// The same around `inner`.
fn clicked_around(tree: &Tree, levels: usize, inner: &str) -> Running {
    let start = NOW.to_owned() + &on("onClick", 7, 0);
    let held = (0..levels).fold(inner.to_owned(), |held, _| {
        tree.node("par", &start, "", "", &held)
    });
    let mut show = running(&tree.step(WITH_SLIDE, &tree.turn(3, 1000, "", "")), &held);
    show.press(7);
    show.wait(500);
    show
}

/// What the slide of `show` reports with what has come on it.
fn reported(show: &Running) -> Vec<&'static str> {
    let place = show.place();
    let read = show.timeline.timing.at(place.course.as_ref());
    read.unplayed.iter().map(|unplayed| unplayed.what).collect()
}

#[test]
fn a_click_starts_containers_inside_one_another_anew() {
    let show = clicked(2);
    assert_eq!(show.angles([2, 3]), [25.0, 25.0]);
    assert_eq!(reported(&show), [""; 0]);
}

/// Each level doubles what the click starts. 60 levels with the root, the effect and its behaviour are
/// about the 64 time nodes a slide may hold one inside another.
#[test]
fn a_click_starts_a_bounded_number_of_containers_inside_one_another() {
    for levels in [20, 60] {
        let show = clicked(levels);
        assert_eq!(reported(&show), [TOO_OFTEN], "{levels} levels");
        // The turn goes on from the last start read whole.
        assert_eq!(show.angles([2, 3]), [25.0, 25.0], "{levels} levels");
    }
}

/// A turn of the dial 2 to 200 degrees within a second through `values` values.
fn through(values: u32) -> String {
    let list: String = (0..values)
        .map(|i| {
            let at = 100_000 * u64::from(i) / u64::from(values - 1);
            let angle = at as f64 / 500.0;
            format!(r#"<p:tav tm="{at}"><p:val><p:fltVal val="{angle}"/></p:val></p:tav>"#)
        })
        .collect();
    format!(
        r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="9000" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst>{list}</p:tavLst></p:anim>"#
    )
}

#[test]
fn a_behaviour_of_many_values_plays_whole_once_and_again_with_a_click() {
    let mut show = clicked_around(&Tree::default(), 0, &through(20_000));
    assert_eq!(show.angles([2]), [100.0]);
    assert_eq!(reported(&show), [""; 0]);
    show = clicked_around(&Tree::default(), 1, &through(20_000));
    show.press(7);
    show.wait(250);
    assert_eq!(show.angles([2]), [50.0]);
    assert_eq!(reported(&show), [""; 0]);
}

#[test]
fn the_values_of_a_behaviour_count_each_time_it_starts_again() {
    let show = clicked_around(&Tree::default(), 15, &through(20_000));
    assert_eq!(reported(&show), [TOO_OFTEN]);
    assert_eq!(show.angles([2, 3]), [100.0, 25.0]);
}

/// The conditions of a node are looked at each time its container starts, whether they start it (the
/// shape 7) or not (the shape 6, which nobody clicked).
#[test]
fn the_conditions_of_a_node_count_each_time_its_container_starts_again() {
    for spid in [6, 7] {
        let tree = Tree::default();
        let conds: String = (0..2000).map(|_| on("onClick", spid, 0)).collect();
        let turn = tree.turn(2, 1000, "", "");
        let node = tree.node("par", &conds, "", "", &turn);
        let show = clicked_around(&tree, 15, &node);
        assert_eq!(reported(&show), [TOO_OFTEN], "clicks on {spid}");
        let turned = if spid == 7 { 25.0 } else { 0.0 };
        assert_eq!(show.angles([2, 3]), [turned, 25.0], "clicks on {spid}");
    }
}

/// Every one of the clicks starts the child again, and each start of the child goes through them all.
#[test]
fn a_node_started_again_by_many_clicks_plays_from_the_last() {
    let tree = Tree::default();
    let mut show = clicked_around(&tree, 1, &tree.turn(2, 1000, "", ""));
    for _ in 0..300 {
        show.press(7);
        show.wait(10);
    }
    show.press(7);
    show.wait(500);
    assert_eq!(show.angles([2]), [25.0]);
    assert_eq!(reported(&show), [""; 0]);
}

/// A turn of the characters from `st` to before `end` of the shape 9.
fn turned_letters(id: u32, st: usize, end: usize) -> String {
    format!(
        r#"<p:animRot by="60000"><p:cBhvr><p:cTn id="{id}" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="9"><p:txEl><p:charRg st="{st}" end="{end}"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#
    )
}

/// A show of the dials with a text of `letters` letters, the shape 9, beside them.
fn beside_a_text(letters: usize, steps: &str, beside: &str) -> Running {
    let text = text_box(9, &["a".repeat(letters).as_str()]);
    let slide = dials(steps, beside).replacen("</p:spTree>", &(text + "</p:spTree>"), 1);
    Running::on(&deck(&[slide]))
}

/// A range past the end of its text plays nothing, and a start that finds it again does not go
/// through the text again.
#[test]
fn a_range_that_covers_no_letter_is_looked_for_once() {
    let tree = Tree::default();
    let start = NOW.to_owned() + &on("onClick", 7, 0);
    let held = (0..15).fold(turned_letters(9000, 100_000, 100_010), |held, _| {
        tree.node("par", &start, "", "", &held)
    });
    let step = tree.step(WITH_SLIDE, &tree.turn(3, 1000, "", ""));
    let mut show = beside_a_text(100_000, &step, &held);
    show.press(7);
    show.wait(500);
    assert_eq!(reported(&show), [TOO_OFTEN]);
    assert_eq!(show.angles([3]), [25.0]);
    let place = show.place();
    let read = show.timeline.timing.at(place.course.as_ref());
    assert!(read.units.is_empty(), "{:?}", read.units.keys());
}

/// 300 ranges of a text of 100000 letters go through it 300 times, past the work of one reading; as
/// many of a text of 1000 letters are far within it.
#[test]
fn the_ranges_of_a_long_text_count_the_text_each() {
    let looked = "more character ranges of long texts than the playback looks for";
    for (letters, too_many) in [(1000, false), (100_000, true)] {
        let tree = Tree::default();
        let turns: String = (0..300)
            .map(|k| turned_letters(9000 + k, k as usize, k as usize + 1))
            .collect();
        let step = tree.step(WITH_SLIDE, &tree.node("par", NOW, "", "", &turns));
        let show = beside_a_text(letters, &step, "");
        let reported = reported(&show);
        // Nothing starts again here, so nothing else is reported.
        let expected = if too_many { vec![looked] } else { Vec::new() };
        assert_eq!(reported, expected, "{letters} letters");
        let place = show.place();
        let read = show.timeline.timing.at(place.course.as_ref());
        assert_eq!(read.units.len() == 300, !too_many, "{letters} letters");
        assert!(read.units.len() > 100, "{}", read.units.len());
    }
}

/// The answer to a position holds what the slide does not play once something has come on it; what it
/// does not play from its start is asked of the timeline.
#[test]
fn a_position_reports_what_arose_with_what_came() {
    let tree = Tree::default();
    let start = NOW.to_owned() + &on("onClick", 7, 0);
    let turn = tree.turn(2, 1000, "", "");
    let held = (0..20).fold(turn, |held, _| tree.node("par", &start, "", "", &held));
    let deck = deck(&[dials(
        &tree.step(WITH_SLIDE, &tree.turn(3, 1000, "", "")),
        &held,
    )]);
    let frame = rest(&deck, 0);
    let mut show = Running::on(&deck);
    let answers = |show: &Running| {
        let at = show.place();
        let drawn = play(&frame, &show.timeline, &at)
            .expect("draws")
            .approximated;
        [show.timeline.state(&at).approximated, drawn]
            .map(|said| said.iter().map(|u| u.what).collect::<Vec<_>>())
    };
    show.wait(100);
    assert_eq!(answers(&show), [[""; 0]; 2]);
    show.press(7);
    show.wait(100);
    assert_eq!(answers(&show), [[TOO_OFTEN]; 2]);
    assert!(show.timeline.unplayed().is_empty());
}

/// The ranges of a long text use up the work of a reading; a node that starts for the first time with a
/// click after that plays, and nothing is said of starts.
#[test]
fn a_first_start_past_the_work_of_a_reading_is_not_reported() {
    let tree = Tree::default();
    let turns: String = (0..300)
        .map(|k| turned_letters(9000 + k, k as usize, k as usize + 1))
        .collect();
    let step = tree.step(WITH_SLIDE, &tree.node("par", NOW, "", "", &turns));
    let turn = tree.turn(2, 1000, "", "");
    let clicked = tree.node("par", &on("onClick", 7, 0), "", "", &turn);
    let mut show = beside_a_text(100_000, &step, &clicked);
    show.press(7);
    show.wait(500);
    assert_eq!(show.angles([2]), [25.0]);
    assert!(!reported(&show).contains(&TOO_OFTEN));
    let place = show.place();
    assert!(show.timeline.state(&place).approximated.is_empty());
}
