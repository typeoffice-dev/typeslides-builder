//! How much of a slide's timing is read again when containers inside one another each start anew with
//! what comes on it.

use crate::stage_tests::{NOW, Running, Tree, WITH_SLIDE, on, running};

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
