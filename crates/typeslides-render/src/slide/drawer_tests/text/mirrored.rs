//! The words of a mirrored shape whose text rectangle is off the middle of its box.

use typecore_draw::{Item, Point};

use super::{all, para, render, text_shape};

/// Where the words of a right triangle 400 by 200 px begin on the page and the way its x axis
/// runs there, `turn` the attributes of its `a:xfrm`, `body_pr` those of its body.
fn begins(turn: &str, body_pr: &str) -> (Point, Point) {
    let insets = r#"lIns="0" tIns="0" rIns="0" bIns="0""#;
    let slide = text_shape(
        "rtTriangle",
        &format!("{insets} {body_pr}"),
        &para(">", "x"),
    )
    .replace("<a:xfrm>", &format!("<a:xfrm {turn}>"));
    let drawn = render(slide);
    let (at, origin) = all(&drawn)
        .into_iter()
        .find_map(|(at, item)| match item {
            Item::Glyphs(run) => Some((at, run.origin())),
            _ => None,
        })
        .expect("a run");
    let along = at.apply(Point::new(origin.x + 1.0, origin.y));
    let from = at.apply(origin);
    (from, Point::new(along.x - from.x, along.y - from.y))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// The text rectangle of a right triangle runs from a twelfth of its box to seven twelfths across
/// and from seven twelfths to eleven down. PowerPoint 16.114 mirrored it with the outline, and set
/// the words in it unmirrored, by half a turn for `flipV`
/// (`testing/powerpoint-probes/mirrored-text`).
#[test]
fn the_text_rectangle_is_mirrored_with_the_outline_and_the_words_are_not() {
    let (as_it_is, _) = begins("", "");
    let ascent = as_it_is.y - 200.0 * 7.0 / 12.0;
    assert!(ascent > 5.0, "{as_it_is:?}");
    for (turn, x, y, way) in [
        ("", 400.0 / 12.0, 200.0 * 7.0 / 12.0 + ascent, 1.0),
        (
            r#"flipH="1""#,
            400.0 * 5.0 / 12.0,
            200.0 * 7.0 / 12.0 + ascent,
            1.0,
        ),
        (
            r#"flipV="1""#,
            400.0 * 7.0 / 12.0,
            200.0 * 5.0 / 12.0 - ascent,
            -1.0,
        ),
        (
            r#"flipH="1" flipV="1""#,
            400.0 * 11.0 / 12.0,
            200.0 * 5.0 / 12.0 - ascent,
            -1.0,
        ),
    ] {
        let (from, along) = begins(turn, "");
        assert!(close(from.x, x) && close(from.y, y), "{turn}: {from:?}");
        assert!(
            close(along.x, way) && close(along.y, 0.0),
            "{turn}: {along:?}"
        );
    }
}

/// `@rot` and `@upright` turn the words about the middle of the mirrored rectangle, and `flipV`
/// adds no half turn to an upright body (`testing/powerpoint-probes/mirrored-text`, PowerPoint
/// 16.114).
#[test]
fn a_turned_body_turns_about_the_middle_of_its_text_rectangle() {
    let ascent = begins("", "").0.y - 200.0 * 7.0 / 12.0;
    // The rectangle is 200 by 66.67 px, its middle at (133.33, 150), at (266.67, 150) mirrored.
    let (from, along) = begins(r#"flipH="1""#, r#"rot="5400000""#);
    assert!(
        close(from.x, 800.0 / 3.0 + 100.0 / 3.0 - ascent),
        "{from:?}"
    );
    assert!(
        close(from.y, 50.0) && close(along.y, 1.0),
        "{from:?}, {along:?}"
    );
    for (turn, x, y) in [
        (r#"rot="5400000""#, 150.0, 100.0 / 3.0),
        (r#"rot="5400000" flipV="1""#, 250.0, 100.0 / 3.0),
    ] {
        let (from, along) = begins(turn, r#"upright="1""#);
        assert!(
            close(along.x, 1.0) && close(along.y, 0.0),
            "{turn}: {along:?}"
        );
        assert!(close(from.x, x - 100.0 / 3.0), "{turn}: {from:?}");
        assert!(close(from.y, y - 100.0 + ascent), "{turn}: {from:?}");
    }
}
