//! How many time nodes a slide starts when containers inside one another each start anew with what
//! comes on it.

use crate::stage_tests::{NOW, Running, Tree, WITH_SLIDE, on, running};

/// A show whose slide turns the dial 2 for a second inside `levels` containers, each of which starts
/// with the one around it and again with a click on the shape 7, which has just come.
fn clicked(levels: usize) -> Running {
    let tree = Tree::default();
    let start = NOW.to_owned() + &on("onClick", 7, 0);
    let turn = tree.turn(2, 1000, "", "");
    let held = (0..levels).fold(turn, |held, _| tree.node("par", &start, "", "", &held));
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
        assert_eq!(
            reported(&show),
            ["effects started more often than a slide plays them"],
            "{levels} levels"
        );
        // What the main sequence plays was read before the containers beside it.
        assert_eq!(show.angles([3]), [25.0], "{levels} levels");
    }
}
