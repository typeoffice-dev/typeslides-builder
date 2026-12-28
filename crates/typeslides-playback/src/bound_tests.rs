//! Slides whose effects, inputs and colours are few in the file and many once played: each is
//! played as far as one amount of work goes and reported, and an ordinary slide keeps clear of it.

use typecore_color::{ResolvedColor, Rgb};

use crate::colour::{ColourStep, MAX_STEPS, pass_through};
use crate::colour_tests::{animclr, emphasis, filled};
use crate::paragraph_tests::text_box;
use crate::stage_tests::{NOW, Running, Tree, dials, on};
use crate::tests::{deck, slide_xml, timing};
use crate::time::TimeFilter;
use crate::unit_tests::fade_by;
use crate::{At, Fired, SlideTimeline, TriggerEvent};

fn reported(tl: &SlideTimeline, what: &str) -> bool {
    tl.unplayed().iter().any(|u| u.what.contains(what))
}

/// Two thousand letters come in one after another, each by a behaviour of `keys` values.
fn letters_moving(keys: usize) -> SlideTimeline {
    let values: String = (0..keys)
        .map(|k| {
            let at = k * 100_000 / keys;
            format!(r#"<p:tav tm="{at}"><p:val><p:fltVal val="{k}"/></p:val></p:tav>"#)
        })
        .collect();
    let moves = format!(
        r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="80" dur="500" fill="hold"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst>{values}</p:tavLst></p:anim>"#
    );
    let by_letter = r#"<p:iterate type="lt"><p:tmAbs val="1"/></p:iterate>"#;
    let effect = fade_by(10, 2, 500, by_letter);
    let (before, end) = effect.rsplit_once("</p:childTnLst>").expect("an effect");
    let effect = format!("{before}{moves}</p:childTnLst>{end}");
    let letters = "a".repeat(2000);
    let tree = text_box(2, &[letters.as_str()]);
    let slide = slide_xml(&tree, "308080", "", &timing(&[vec![effect]]));
    SlideTimeline::read(&deck(&[slide]), 0).expect("reads")
}

#[test]
fn the_values_of_a_behaviour_count_with_each_letter_that_plays_it() {
    let few = letters_moving(21);
    assert!(few.unplayed().is_empty(), "{:?}", few.unplayed());
    assert_eq!(few.step_end(1), Some(1999 + 500));
    let many = letters_moving(600);
    assert!(reported(&many, "more units"));
    assert_eq!(many.step_end(1), Some(500), "played as one");
}

#[test]
fn a_time_filter_is_read_up_to_its_most_points() {
    let filter = |points: usize| {
        let pairs: Vec<String> = (0..points)
            .map(|k| {
                let at = k as f64 / (points - 1) as f64;
                format!("{at},{}", at * at)
            })
            .collect();
        TimeFilter::parse(&pairs.join("; "))
    };
    assert_eq!(filter(257), None);
    let longest = filter(256).expect("reads");
    for k in 0..=1000 {
        let at = f64::from(k) / 1000.0;
        assert!((longest.apply(at) - at * at).abs() < 1e-5, "{at}");
    }
}

#[test]
fn a_time_filter_answers_at_around_and_past_its_points() {
    let filter = TimeFilter::parse("0.2,0.1; 0.5,1; 0.5,0; 0.8,0.6").expect("reads");
    let expected = [
        (-1.0, 0.1),
        (0.0, 0.1),
        (0.2, 0.1),
        (0.35, 0.55),
        (0.5, 1.0),
        (0.65, 0.3),
        (0.8, 0.6),
        (1.0, 0.6),
        (f64::INFINITY, 0.6),
    ];
    for (at, progress) in expected {
        let shown = filter.apply(at);
        assert!((shown - progress).abs() < 1e-9, "{at}: {shown}");
    }
    assert!(filter.apply(f64::NAN).is_finite());
}

#[test]
fn a_shape_is_drawn_through_so_many_filters_and_the_rest_are_reported_once() {
    let shown = |filters: usize| {
        let wipes: String = (0..filters)
            .map(|k| {
                format!(
                    r#"<p:animEffect transition="in" filter="wipe(left)"><p:cBhvr><p:cTn id="{}" dur="1000"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl></p:cBhvr></p:animEffect>"#,
                    20 + k
                )
            })
            .collect();
        let effect = emphasis(1, &wipes);
        let slide = slide_xml(
            &filled(2, "336699", "text"),
            "308080",
            "",
            &timing(&[vec![effect]]),
        );
        let tl = SlideTimeline::read(&deck(&[slide]), 0).expect("reads");
        let state = tl.state(&At::step(1, 500));
        let reports = state.approximated.iter();
        let reports = reports.filter(|u| u.what.contains("filters")).count();
        (state.shapes["2"].filters.len(), reports)
    };
    assert_eq!(shown(7), (7, 0));
    assert_eq!(shown(32), (32, 0));
    assert_eq!(shown(40), (32, 1));
}

#[test]
fn a_colour_passes_through_its_last_changes_and_the_rest_are_reported() {
    let approximated = |steps: usize| {
        let by = r#"<p:by><p:rgb r="1000" g="0" b="0"/></p:by>"#;
        let changes: String = (20..)
            .take(steps)
            .map(|id| animclr(id, "fillcolor", "rgb", by))
            .collect();
        let slide = slide_xml(
            &filled(2, "336699", "text"),
            "308080",
            "",
            &timing(&[vec![emphasis(24, &changes)]]),
        );
        let tl = SlideTimeline::read(&deck(&[slide]), 0).expect("reads");
        let state = tl.state(&At::step(1, 500));
        let reports = state.approximated.iter();
        let reports = reports.filter(|u| u.what.contains("colour")).count();
        (state.shapes["2"].style.fill.len(), reports)
    };
    assert_eq!(approximated(MAX_STEPS), (MAX_STEPS, 0));
    assert_eq!(approximated(MAX_STEPS + 6), (MAX_STEPS, 1));
}

#[test]
fn a_change_that_sets_a_colour_stands_for_those_before_it() {
    let red = ResolvedColor {
        rgb: Rgb::new(255, 0, 0),
        alpha: 1.0,
    };
    let mut steps = Vec::new();
    for _ in 0..3 * MAX_STEPS {
        assert!(pass_through(&mut steps, ColourStep::Set(red)));
    }
    assert_eq!(steps, [ColourStep::Set(red)]);
}

/// Bookmarks reached at one time, each of which starts an effect in the step of a sequence that one more
/// starts again after each. Whether the step still plays hangs on the effects that came in it, so the
/// slide is read again for each of them. All of them come, and the readings take no more than those of
/// one passing of time.
#[test]
fn events_of_media_at_one_time_come_within_the_work_of_one() {
    const MARKS: usize = 1000;
    let reached = |name: &str| {
        format!(
            r#"<p:cond evt="onMediaBookmark" delay="0"><p:tgtEl><p14:bmkTgt spid="2" bmkName="{name}"/></p:tgtEl></p:cond>"#
        )
    };
    let heard = |marks: usize| {
        let tree = Tree::default();
        let effects: String = (0..marks)
            .map(|n| {
                tree.turn(3, 1000, "", "")
                    .replace(NOW, &reached(&n.to_string()))
            })
            .collect();
        let sequence = tree.trigger(7, "", &tree.step(NOW, &effects));
        let sequence = sequence.replace(&on("onClick", 7, 0), &reached("again"));
        let mut show = Running::on(&deck(&[dials("", &sequence)]));
        let fired: Vec<Fired> = (0..marks)
            .flat_map(|n| [n.to_string(), "again".into()])
            .map(|name| Fired {
                spid: "2".into(),
                event: TriggerEvent::MediaBookmark(name),
            })
            .collect();
        assert!(show.plan.hear(&show.at, &mut show.route, &fired));
        show.place().course.expect("a course")
    };
    let few = heard(20);
    assert_eq!((few.events.len(), few.hurried), (20, false));
    let many = heard(MARKS);
    assert_eq!((many.events.len(), many.hurried), (MARKS, true));
}
