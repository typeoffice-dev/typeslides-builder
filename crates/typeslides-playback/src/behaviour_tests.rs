//! What a behaviour changes when it states less, more or other than PowerPoint's own effects do,
//! as PowerPoint 16.114 played it (`testing/powerpoint-probes/time-dials`,
//! `testing/powerpoint-probes/embedded-parts`).

use typecore_color::{ResolvedColor, Rgb};

use crate::colour::{ColourSpace, ColourStep};
use crate::filter::{FilterSpec, Side};
use crate::state::{ActiveFilter, ShapeState};
use crate::tests::{deck, effect, holds, rect, rest, show_to, slide_xml, timing, two_boxes};
use crate::{At, SlideTimeline, play};

const TARGET: &str = r#"<p:tgtEl><p:spTgt spid="2"/></p:tgtEl>"#;

/// The timeline of a slide whose first box plays `behaviours` in one effect of `class` on a click,
/// its time node stating `attrs`.
fn played(class: &str, attrs: &str, behaviours: &str) -> SlideTimeline {
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="10" presetClass="{class}" presetSubtype="0"{attrs} nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par>"#
    );
    SlideTimeline::read(&deck(&[two_boxes("", &timing(&[vec![effect]]))]), 0).expect("reads")
}

/// `p:animEffect` over 2000 ms stating `attrs`.
fn animate_effect(attrs: &str) -> String {
    format!(
        r#"<p:animEffect {attrs}><p:cBhvr><p:cTn id="12" dur="2000"/>{TARGET}</p:cBhvr></p:animEffect>"#
    )
}

fn at(tl: &SlideTimeline, ms: u32) -> ShapeState {
    tl.state(&At::step(1, ms))
        .shapes
        .get("2")
        .cloned()
        .expect("something changes the box")
}

/// Whether the box shows at `ms`, and through which filters; a box nothing changes shows whole.
fn shows(tl: &SlideTimeline, ms: u32) -> (bool, Vec<ActiveFilter>) {
    tl.state(&At::step(1, ms))
        .shapes
        .get("2")
        .map_or((true, Vec::new()), |s| (s.visible, s.filters.clone()))
}

const HOLD: &str = r#" fill="hold""#;

#[test]
fn a_filter_its_effect_stops_halfway_stays_there() {
    // An effect of 1000 ms over filters of 2000: a fade stood at 50.9 % entering and leaving, a
    // wipe at 66.9 % and 33.6 % of the area (its soft edge halfway through).
    let half = format!(r#" dur="1000"{HOLD}"#);
    for (class, transition, leaving) in [("entr", "in", false), ("exit", "out", true)] {
        let filter = animate_effect(&format!(r#"transition="{transition}" filter="fade""#));
        let behaviours = if leaving {
            filter
        } else {
            format!("{}{filter}", show_to(11, TARGET))
        };
        let tl = played(class, &half, &behaviours);
        let halfway = ActiveFilter {
            spec: FilterSpec::Fade,
            progress: 0.5,
            leaving,
        };
        for ms in [1000, 1500, 9000] {
            assert_eq!(shows(&tl, ms), (true, vec![halfway]), "{class} {ms}");
        }
        // Without a fill the effect takes back what it had changed: the entrance is gone again, the
        // exit whole.
        let tl = played(class, r#" dur="1000""#, &behaviours);
        assert_eq!(shows(&tl, 1500), (leaving, Vec::new()), "{class}");
    }
}

#[test]
fn a_filter_that_ran_to_its_end_leaves_the_shape_whole() {
    let behaviours = format!(
        "{}{}",
        show_to(11, TARGET),
        animate_effect(r#"transition="in" filter="wipe(up)""#)
    );
    let tl = played("entr", HOLD, &behaviours);
    assert_eq!(at(&tl, 1000).filters[0].spec, FilterSpec::Wipe(Side::Top));
    assert_eq!(shows(&tl, 2000), (true, Vec::new()));
}

#[test]
fn a_property_list_changes_nothing_and_an_unknown_filter_shows_the_shape_whole() {
    let play = |attrs: &str| {
        let behaviours = format!("{}{}", show_to(11, TARGET), animate_effect(attrs));
        let tl = played("entr", HOLD, &behaviours);
        assert!(tl.unplayed().is_empty(), "{attrs}: {:?}", tl.unplayed());
        shows(&tl, 500)
    };
    let plain = play(r#"transition="in" filter="fade""#);
    assert_eq!(plain.1.len(), 1);
    assert_eq!(
        play(r#"transition="in" filter="fade" prLst="opacity: 0.5""#),
        plain
    );
    for transition in ["", r#"transition="none""#] {
        let shown = play(&format!(r#"{transition} filter="fade""#));
        assert_eq!(shown, plain, "{transition:?} enters");
    }
    assert_eq!(play(r#"transition="in" filter="image;fade""#), plain);
    for filter in ["wipe", "nothing", "image", ""] {
        let whole = play(&format!(r#"transition="in" filter="{filter}""#));
        assert_eq!(whole, (true, Vec::new()), "{filter}");
    }
}

#[test]
fn a_colour_of_the_whole_shape_moves_its_fill_its_line_and_its_text_from_black() {
    let darken = |value: &str| {
        format!(
            r#"<p:animClr clrSpc="rgb"><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"/>{TARGET}<p:attrNameLst><p:attrName>ppt_c</p:attrName></p:attrNameLst></p:cBhvr>{value}</p:animClr>"#
        )
    };
    let solid = |hex: u32| {
        ResolvedColor::new(
            Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
            1.0,
        )
    };
    let red = r#"<p:to><a:srgbClr val="FF0000"/></p:to>"#;
    let green = r#"<p:from><a:srgbClr val="00FF00"/></p:from>"#;
    for (value, from) in [
        (red.to_owned(), 0x000000),
        (format!("{green}{red}"), 0x00FF00),
    ] {
        let tl = played("emph", HOLD, &darken(&value));
        assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
        let style = at(&tl, 500).style;
        let step = ColourStep::Toward {
            from: Some(solid(from)),
            to: solid(0xFF0000),
            space: ColourSpace::Rgb { reversed: false },
            progress: 0.5,
        };
        for steps in [&style.fill, &style.line, &style.text] {
            assert_eq!(steps, &vec![step], "{value}");
        }
    }
}

#[test]
fn a_property_reads_in_any_case_and_only_the_first_named_changes() {
    let named = |names: &[&str]| {
        let names: String = names
            .iter()
            .map(|n| format!("<p:attrName>{n}</p:attrName>"))
            .collect();
        format!(
            r#"<p:set><p:cBhvr><p:cTn id="11" dur="1" fill="hold"/>{TARGET}<p:attrNameLst>{names}</p:attrNameLst></p:cBhvr><p:to><p:strVal val="0.5"/></p:to></p:set>"#
        )
    };
    let tl = played("emph", HOLD, &named(&["STYLE.Opacity", "r"]));
    let shape = at(&tl, 10);
    assert_eq!((shape.opacity, shape.rot), (0.5, 0.0));
}

#[test]
fn an_after_effect_timed_from_neither_click_never_plays() {
    let hides = |rel: &str| {
        let after = format!(
            r#"<p:subTnLst><p:set><p:cBhvr override="childStyle"><p:cTn dur="1" fill="hold" display="0"{rel} afterEffect="1"/>{TARGET}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="hidden"/></p:to></p:set></p:subTnLst>"#
        );
        let effect = |id: u32, spid: u32, after: &str| {
            let target = format!(r#"<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>"#);
            format!(
                r#"<p:par><p:cTn id="{id}" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{}</p:childTnLst>{after}</p:cTn></p:par>"#,
                show_to(id + 1, &target)
            )
        };
        let steps = [vec![effect(10, 2, &after)], vec![effect(20, 3, "")]];
        let tl = SlideTimeline::read(&deck(&[two_boxes("", &timing(&steps))]), 0).expect("reads");
        assert!(tl.unplayed().is_empty(), "{rel}: {:?}", tl.unplayed());
        [(1, 5000), (2, 5000)].map(|(step, t)| !tl.state(&At::step(step, t)).shapes["2"].visible)
    };
    assert_eq!(hides(r#" masterRel="sameClick""#), [true, true]);
    assert_eq!(hides(r#" masterRel="nextClick""#), [false, true]);
    assert_eq!(hides(r#" masterRel="lastClick""#), [false, false]);
    assert_eq!(hides(""), [false, false]);
}

#[test]
fn an_effect_on_a_part_of_an_embedded_chart_plays_on_the_whole_object() {
    let part =
        r#"<p:tgtEl><p:spTgt spid="2"><p:oleChartEl type="series" lvl="1"/></p:spTgt></p:tgtEl>"#;
    let behaviours = format!(
        "{}{}",
        show_to(11, part),
        animate_effect(r#"transition="in" filter="fade""#).replace(TARGET, part)
    );
    let tl = played("entr", HOLD, &behaviours);
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    assert!(!tl.state(&At::step(0, 0)).shapes["2"].visible);
    assert_eq!(at(&tl, 1000).filters[0].progress, 0.5);
    assert!(at(&tl, 2000).filters.is_empty());
}

#[test]
fn the_ends_of_a_change_are_formulas_only_in_brackets() {
    let width = |ends: &str| {
        let anim = format!(
            r#"<p:anim {ends} calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="12" dur="1000"{HOLD}/>{TARGET}<p:attrNameLst><p:attrName>ppt_w</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"#
        );
        let tl = played("emph", HOLD, &anim);
        assert!(tl.unplayed().is_empty(), "{ends}: {:?}", tl.unplayed());
        let wide = |ms| Some(tl.state(&At::step(1, ms)).shapes.get("2")?.w);
        wide(0).zip(wide(1000)).map(|(first, last)| last / first)
    };
    // Each read from PowerPoint 16.114's movie of a box 240 pt wide.
    for (ends, factor) in [
        (r##"from="(#ppt_w)" to="(#ppt_w/2)""##, Some(0.5)),
        (r##"to="(#ppt_w/2)""##, Some(0.5)),
        (r##"by="(#ppt_w/2)""##, Some(1.5)),
        (r##"from="(#ppt_w)" to="#ppt_w/2""##, None),
        (r##"from="#ppt_w" to="(#ppt_w/2)""##, None),
        (r##"to="#ppt_w/2""##, None),
        (r##"from="#ppt_w" to="#ppt_h""##, None),
        (r##"from="(#ppt_w)" to="(#ppt_w)/2""##, None),
        (r##"from="(#ppt_w)" to="-(-#ppt_w/2)""##, None),
        (r##"from="0.25" to="0.25/2""##, None),
        (r##"by="#ppt_w/2""##, None),
    ] {
        let shown = width(ends);
        let same = match (shown, factor) {
            (Some(shown), Some(factor)) => (shown - factor).abs() < 1e-6,
            (shown, factor) => shown.is_none_or(|f| (f - 1.0).abs() < 1e-9) && factor.is_none(),
        };
        assert!(same, "{ends}: {shown:?}, not {factor:?}");
    }
}

#[test]
fn a_change_that_states_its_start_and_how_far_it_goes_sets_out_from_that_start() {
    let time = r#"<p:cTn id="12" dur="4000" fill="hold"/>"#;
    let animated = |name: &str, values: &str| {
        let tl = played(
            "emph",
            HOLD,
            &format!(
                r#"<p:anim calcmode="lin" valueType="num" {values}><p:cBhvr>{time}{TARGET}<p:attrNameLst><p:attrName>{name}</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"#
            ),
        );
        assert!(tl.unplayed().is_empty(), "{values}: {:?}", tl.unplayed());
        tl
    };
    // From 20 degrees by 90: 20 at the start, 110 at the end, steadily.
    let spun = played(
        "emph",
        HOLD,
        &format!(
            r#"<p:animRot by="5400000" from="1200000"><p:cBhvr>{time}{TARGET}</p:cBhvr></p:animRot>"#
        ),
    );
    for tl in [spun, animated("style.rotation", r#"from="20" by="90""#)] {
        for (ms, turn) in [(0, 20.0), (2000, 65.0), (4000, 110.0), (9000, 110.0)] {
            assert!(
                (at(&tl, ms).rot - turn).abs() < 1e-9,
                "{ms}: {}",
                at(&tl, ms).rot
            );
        }
    }
    // From half its size by one and a half: three quarters of it at the end.
    let grown = played(
        "emph",
        HOLD,
        &format!(
            r#"<p:animScale><p:cBhvr>{time}{TARGET}</p:cBhvr><p:by x="150000" y="150000"/><p:from x="50000" y="50000"/></p:animScale>"#
        ),
    );
    for (ms, size) in [(0, 0.5), (2000, 0.625), (4000, 0.75)] {
        let (x, y) = at(&grown, ms).scale;
        assert!(
            (x - size).abs() < 1e-9 && (y - size).abs() < 1e-9,
            "{ms}: {x} {y}"
        );
    }
    // The same through formulas: from the box's place on by half its width.
    let moved = animated("ppt_x", r##"from="(#ppt_x)" by="(#ppt_w/2)""##);
    let (rest, w) = (at(&moved, 0).cx, at(&moved, 0).w);
    assert!((at(&moved, 4000).cx - rest - w / 2.0).abs() < 1e-9);
}

#[test]
fn a_change_played_again_starts_over_whatever_it_says_of_building_on_its_last_play() {
    let turn = |accumulate: &str| {
        played(
            "emph",
            HOLD,
            &format!(
                r#"<p:animRot by="3600000"><p:cBhvr{accumulate}><p:cTn id="12" dur="2000" repeatCount="2000" fill="hold"/>{TARGET}</p:cBhvr></p:animRot>"#
            ),
        )
    };
    for tl in [turn(""), turn(r#" accumulate="always""#)] {
        for (ms, angle) in [(1000, 30.0), (3000, 30.0), (4000, 60.0)] {
            assert!(
                (at(&tl, ms).rot - angle).abs() < 1e-9,
                "{ms}: {}",
                at(&tl, ms).rot
            );
        }
    }
}

/// A behaviour of 2000 ms, starting `begin` ms into its effect: `name` the element, `values` its
/// attributes, `inside` what follows its `p:cBhvr`, on the property `property`.
fn over_two_seconds(name: &str, values: &str, property: &str, inside: &str, begin: u32) -> String {
    format!(
        r#"<p:{name} {values}><p:cBhvr><p:cTn id="{}" dur="2000" fill="hold"><p:stCondLst><p:cond delay="{begin}"/></p:stCondLst></p:cTn>{TARGET}<p:attrNameLst><p:attrName>{property}</p:attrName></p:attrNameLst></p:cBhvr>{inside}</p:{name}>"#,
        20 + begin
    )
}

/// What a turn states, in degrees (`from`, `to`, `by`), as `p:animRot` or as `p:anim`.
type Turn<'a> = (&'a str, &'a [(&'a str, i64)]);

/// Two turns, and what the shape stands at with the second after the first, as the second starts and
/// at the end, and with both at once, at the start and at the end.
type Turns<'a> = (Turn<'a>, Turn<'a>, (f64, f64), (f64, f64));

fn turning((name, values): Turn<'_>, begin: u32) -> String {
    let unit = if name == "animRot" { 60_000 } else { 1 };
    let values: String = values
        .iter()
        .map(|(which, degrees)| format!(r#" {which}="{}""#, degrees * unit))
        .collect();
    over_two_seconds(name, &values, "style.rotation", "", begin)
}

#[test]
fn of_two_turns_the_later_says_where_the_shape_stands_and_what_is_added_stays_on_top() {
    // Each read from PowerPoint 16.114's movie (`testing/powerpoint-probes/time-dials`).
    let rows: [Turns<'_>; 10] = [
        (
            ("animRot", &[("by", 60)]),
            ("animRot", &[("to", 90)]),
            (120.0, 150.0),
            (0.0, 150.0),
        ),
        (
            ("animRot", &[("to", 60)]),
            ("animRot", &[("to", 90)]),
            (60.0, 90.0),
            (0.0, 90.0),
        ),
        (
            ("animRot", &[("to", 60)]),
            ("animRot", &[("by", 30)]),
            (60.0, 90.0),
            (0.0, 90.0),
        ),
        (
            ("animRot", &[("by", 60)]),
            ("animRot", &[("from", 10), ("to", 40)]),
            (70.0, 100.0),
            (10.0, 100.0),
        ),
        (
            ("animRot", &[("to", 60)]),
            ("animRot", &[("from", 10), ("by", 30)]),
            (10.0, 40.0),
            (10.0, 40.0),
        ),
        (
            ("anim", &[("from", 0), ("to", 60)]),
            ("animRot", &[("to", 90)]),
            (60.0, 90.0),
            (0.0, 90.0),
        ),
        (
            ("animRot", &[("by", 60)]),
            ("anim", &[("to", 90)]),
            (120.0, 150.0),
            (0.0, 150.0),
        ),
        (
            ("anim", &[("from", 0), ("to", 60)]),
            ("anim", &[("by", 30)]),
            (60.0, 90.0),
            (0.0, 90.0),
        ),
        (
            ("anim", &[("by", 60)]),
            ("anim", &[("to", 90)]),
            (120.0, 150.0),
            (0.0, 150.0),
        ),
        (
            ("animRot", &[("from", 20), ("to", 60)]),
            ("anim", &[("from", 10), ("to", 40)]),
            (10.0, 40.0),
            (10.0, 40.0),
        ),
    ];
    for (first, second, after, together) in rows {
        let turns = |begin: u32, ms: u32| {
            let behaviours = turning(first, 0) + &turning(second, begin);
            at(&played("emph", HOLD, &behaviours), ms).rot
        };
        let middle = |(from, to): (f64, f64)| (from + to) / 2.0;
        for (begin, ms, turn) in [
            (2000, 2000, after.0),
            (2000, 3000, middle(after)),
            (2000, 4000, after.1),
            (0, 0, together.0),
            (0, 1000, middle(together)),
            (0, 2000, together.1),
        ] {
            let shown = turns(begin, ms);
            assert!(
                (shown - turn).abs() < 1e-9,
                "{first:?}, {second:?} from {begin} at {ms}: {shown}, not {turn}"
            );
        }
    }
}

#[test]
fn of_two_stretches_the_later_says_the_size_and_a_factor_grows_what_stands() {
    let stretch = |values: &[(&str, u32)], begin: u32| {
        let points: String = values
            .iter()
            .map(|(name, percent)| format!(r#"<p:{name} x="{0}" y="{0}"/>"#, percent * 1000))
            .collect();
        over_two_seconds("animScale", "", "ppt_w", &points, begin)
    };
    for (first, second, after, together) in [
        (
            &[("by", 50)][..],
            &[("to", 100)][..],
            (0.5, 1.0),
            (1.0, 1.0),
        ),
        (&[("to", 50)], &[("to", 100)], (0.5, 1.0), (1.0, 1.0)),
        (&[("to", 50)], &[("by", 150)], (0.5, 0.75), (1.0, 0.75)),
        (
            &[("by", 50)],
            &[("from", 80), ("to", 100)],
            (0.8, 1.0),
            (0.8, 1.0),
        ),
        (
            &[("to", 50)],
            &[("by", 125), ("from", 80)],
            (0.8, 1.0),
            (0.8, 1.0),
        ),
        (
            &[("from", 80), ("to", 50)],
            &[("to", 70)],
            (0.5, 0.7),
            (1.0, 0.7),
        ),
        (
            &[("from", 80), ("to", 50)],
            &[("from", 100), ("to", 70)],
            (1.0, 0.7),
            (1.0, 0.7),
        ),
    ] {
        for (begin, ms, size) in [
            (2000, 2000, after.0),
            (2000, 4000, after.1),
            (0, 0, together.0),
            (0, 2000, together.1),
        ] {
            let behaviours = stretch(first, 0) + &stretch(second, begin);
            let shown = at(&played("emph", HOLD, &behaviours), ms).scale;
            assert!(
                (shown.0 - size).abs() < 1e-9 && (shown.1 - size).abs() < 1e-9,
                "{first:?}, {second:?} from {begin} at {ms}: {shown:?}, not {size}"
            );
        }
    }
}

#[test]
fn a_motion_path_counts_from_where_the_shape_rests_whatever_moved_it_before() {
    let moving =
        |(name, values): (&str, &str), begin| over_two_seconds(name, values, "ppt_x", "", begin);
    let path_to_30 = ("animMotion", r#"origin="layout" path="M 0 0 L 0.3 0""#);
    let path_to_40 = ("animMotion", r#"origin="layout" path="M 0 0 L 0.4 0""#);
    let to_40 = ("anim", r#"to="0.4" calcmode="lin" valueType="num""#);
    let to_60 = ("anim", r#"to="0.6" calcmode="lin" valueType="num""#);
    let by_20 = ("anim", r#"by="0.2" calcmode="lin" valueType="num""#);
    let place = |behaviours: &str, ms| {
        let tl = played("emph", HOLD, behaviours);
        at(&tl, ms).cx / tl.size.0
    };
    let rest = place(&moving(to_40, 0), 0);
    // Where the middle stands, as a share of the slide's width: with the second move after the
    // first, as it starts and at its end, and with both at once.
    for (first, second, after, together) in [
        (
            path_to_30,
            path_to_40,
            (rest, rest + 0.4),
            (rest, rest + 0.4),
        ),
        (to_40, path_to_30, (rest, rest + 0.3), (rest, rest + 0.3)),
        (path_to_30, to_60, (rest + 0.3, 0.6), (rest, 0.6)),
        (to_40, by_20, (0.4, 0.6), (rest, 0.6)),
    ] {
        for (begin, ms, stands) in [
            (2000, 2000, after.0),
            (2000, 4000, after.1),
            (0, 0, together.0),
            (0, 2000, together.1),
        ] {
            let shown = place(&(moving(first, 0) + &moving(second, begin)), ms);
            assert!(
                (shown - stands).abs() < 1e-9,
                "{first:?}, {second:?} from {begin} at {ms}: {shown}, not {stands}"
            );
        }
    }
}

#[test]
fn a_property_without_its_mark_counts_from_where_the_shape_stands_as_the_change_begins() {
    let through = |from: &str, to: &str, begin: u32| {
        let points = format!(
            r#"<p:tavLst><p:tav tm="0"><p:val><p:strVal val="{from}"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="{to}"/></p:val></p:tav></p:tavLst>"#
        );
        let how = r#"calcmode="lin" valueType="num""#;
        over_two_seconds("anim", how, "ppt_x", &points, begin)
    };
    let along = r#"origin="layout" path="M 0 0 L 0.3 0""#;
    let path = over_two_seconds("animMotion", along, "ppt_x", "", 0);
    let place = |behaviours: &str, ms| {
        let tl = played("exit", HOLD, behaviours);
        let shape = at(&tl, ms);
        (shape.cx / tl.size.0, shape.w / tl.size.0)
    };
    let (rest, width) = place(&through("#ppt_x", "#ppt_x", 0), 0);
    // The second is how PowerPoint writes a way out of the slide (`presetClass="exit"`).
    for (from, to, starts, ends) in [
        ("#ppt_x", "#ppt_x+0.1", rest, rest + 0.1),
        ("ppt_x", "1+ppt_w/2", rest + 0.3, 1.0 + width / 2.0),
        ("ppt_x", "ppt_x+0.2", rest + 0.3, rest + 0.5),
    ] {
        // After a path along three tenths of the slide, and halfway through it.
        for (begin, starts) in [
            (2000, starts),
            (1000, starts - 0.15 * f64::from(starts > rest)),
        ] {
            let ends = if to.starts_with("ppt_x") {
                starts + 0.2
            } else {
                ends
            };
            for (ms, stands) in [
                (begin, starts),
                (begin + 1000, (starts + ends) / 2.0),
                (begin + 2000, ends),
            ] {
                let shown = place(&(path.clone() + &through(from, to, begin)), ms).0;
                assert!(
                    (shown - stands).abs() < 1e-9,
                    "{from} to {to} from {begin} at {ms}: {shown}, not {stands}"
                );
            }
        }
    }
}

#[test]
fn a_change_that_begins_as_another_ends_sets_out_from_its_end() {
    // The widths of a boomerang's way out as PowerPoint writes them, neither kept once it is over.
    let to = |width: &str, begin: u32| {
        format!(
            r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{}" dur="500"><p:stCondLst><p:cond delay="{begin}"/></p:stCondLst></p:cTn>{TARGET}<p:attrNameLst><p:attrName>ppt_w</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="ppt_w"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="{width}"/></p:val></p:tav></p:tavLst></p:anim>"#,
            20 + begin
        )
    };
    let tl = played("exit", HOLD, &(to("ppt_w*.05", 0) + &to("ppt_w/.05", 500)));
    let whole = at(&tl, 0).w;
    for (ms, share) in [(250, 0.525), (500, 0.05), (750, 0.525)] {
        let shown = at(&tl, ms).w / whole;
        assert!((shown - share).abs() < 1e-9, "{shown} at {ms}, not {share}");
    }
}

#[test]
fn a_turn_counts_from_the_one_the_shape_rests_at() {
    let turned =
        rect(2, (40, 40, 90, 90), "FFFFFF").replace("<a:xfrm>", r#"<a:xfrm rot="1800000">"#);
    let points = r##"<p:tavLst><p:tav tm="0"><p:val><p:strVal val="#ppt_r"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="#ppt_r+60"/></p:val></p:tav></p:tavLst>"##;
    let set = r#"<p:to><p:strVal val="90"/></p:to>"#;
    // As PowerPoint 16.114 showed one that rests at 30 degrees.
    for (behaviour, start, end) in [
        (turning(("animRot", &[("to", 90)]), 0), 30.0, 120.0),
        (
            turning(("anim", &[("from", 90), ("to", 0)]), 0),
            120.0,
            30.0,
        ),
        (
            over_two_seconds(
                "anim",
                r#"calcmode="lin" valueType="num""#,
                "ppt_r",
                points,
                0,
            ),
            30.0,
            90.0,
        ),
        (
            over_two_seconds("set", "", "style.rotation", set, 0),
            120.0,
            120.0,
        ),
    ] {
        let effect = effect(10, 0, "emph", "clickEffect", &behaviour);
        let timing = timing(&[vec![effect]]);
        let deck = deck(&[slide_xml(&turned, "308080", "", &timing)]);
        let tl = SlideTimeline::read(&deck, 0).expect("reads");
        for (ms, turn) in [(0, start), (2000, end)] {
            let shown = at(&tl, ms).rot;
            assert!(
                (shown - turn).abs() < 1e-9,
                "{behaviour} at {ms}: {shown}, not {turn}"
            );
        }
    }
}

/// The entrance numbered 34 as PowerPoint writes it: the shape comes from the left for 600 ms, then
/// overshoots, leaning back and pressed together, and returns over 400 ms.
#[test]
fn the_entrance_that_leans_back_stands_where_powerpoint_draws_it() {
    let anim = |id: u32, values: &str, sum: &str, time: &str, name: &str| {
        format!(
            r#"<p:anim {values} calcmode="lin" valueType="num"><p:cBhvr{sum}><p:cTn id="{id}" {time}</p:cTn>{TARGET}<p:attrNameLst><p:attrName>{name}</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"#
        )
    };
    let from = |delay: u32| format!(r#"<p:stCondLst><p:cond delay="{delay}"/></p:stCondLst>"#);
    let back = |decel: u32| {
        format!(
            r#"dur="200" decel="{decel}" autoRev="1" fill="hold">{}"#,
            from(600)
        )
    };
    let behaviours = [
        show_to(11, TARGET),
        anim(
            12,
            r##"from="(-#ppt_w/2)" to="(#ppt_x)""##,
            "",
            &format!(r#"dur="600" fill="hold">{}"#, from(0)),
            "ppt_x",
        ),
        anim(13, r#"from="0" to="-1.0""#, "", &back(50_000), "xshear"),
        format!(
            r#"<p:animScale><p:cBhvr><p:cTn id="14" {}</p:cTn>{TARGET}</p:cBhvr><p:from x="100000" y="100000"/><p:to x="80000" y="100000"/></p:animScale>"#,
            back(100_000)
        ),
        anim(
            15,
            r##"by="(#ppt_h/3+#ppt_w*0.1)""##,
            r#" additive="sum""#,
            &back(100_000),
            "ppt_x",
        ),
    ];
    let entrance = effect(10, 34, "entr", "clickEffect", &behaviours.concat());
    let shape = rect(2, (360, 210, 240, 120), "FFFFFF");
    let slide = slide_xml(&shape, "3080D0", "", &timing(&[vec![entrance]]));
    let tl = SlideTimeline::read(&deck(&[slide]), 0).expect("reads");
    // The time of a frame of the exported movie, where its middle stood, how wide it was and how
    // far it leaned (`testing/powerpoint-probes/shear`, slide 13).
    for (ms, middle, width, lean) in [
        (424, 405.0, 320.0, 0.0),
        (688, 735.5, 272.0, -0.587),
        (753, 764.5, 258.0, -0.948),
        (919, 730.0, 275.0, -0.535),
        (1017, 640.0, 320.0, 0.0),
    ] {
        let shape = at(&tl, ms);
        let found = (shape.cx, shape.w * shape.scale.0, shape.shear.0);
        assert!(
            (found.0 - middle).abs() < 3.0
                && (found.1 - width).abs() < 3.0
                && (found.2 - lean).abs() < 0.02,
            "{ms} ms: {found:?}, not {:?}",
            (middle, width, lean)
        );
    }
}

/// A turn by `by` 60000ths of a degree whose time node states `time`, bouncing over the last
/// `share` thousandths of a percent of it.
fn bouncing_turn(share: u32, by: u32, time: &str) -> String {
    format!(
        r#"<p:animRot by="{by}" p14:bounceEnd="{share}"><p:cBhvr><p:cTn id="12" {time}/>{TARGET}<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#
    )
}

#[test]
fn a_change_that_bounces_ends_early_and_swings_past_its_end() {
    let turn = bouncing_turn(50_000, 6_000_000, r#"dur="6000" fill="hold""#);
    let tl = played("emph", HOLD, &turn);
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    assert_eq!(tl.step_end(1), Some(6000));
    let rot = |ms: u32| at(&tl, ms).rot;
    // The dial of PowerPoint 16.114's movie stood at 102.25 degrees at 3169 ms and at 99.57 at 3630.
    for (ms, angle) in [
        (1500, 50.0),
        (3000, 100.0),
        (3169, 102.25),
        (3630, 99.57),
        (6000, 100.0),
        (9000, 100.0),
    ] {
        assert!((rot(ms) - angle).abs() < 0.08, "{ms}: {}", rot(ms));
    }
}

#[test]
fn a_change_played_again_or_back_bounces_once() {
    // Of 2000 ms the last 800 bounce: a second play starts at 1200 and ends at 2400, and the bounce
    // of the first adds to it from 1200 to 2000 alone.
    let again = r#"dur="2000" repeatCount="2000" fill="hold""#;
    let tl = played("emph", HOLD, &bouncing_turn(40_000, 6_000_000, again));
    assert_eq!(tl.step_end(1), Some(2400));
    let rot = |tl: &SlideTimeline, ms: u32| at(tl, ms).rot;
    let steady = |ms: u32| f64::from(ms % 1200) / 12.0;
    let added = |ms: u32| rot(&tl, ms) - steady(ms);
    assert!(added(1240) > 1.0, "{}", added(1240));
    assert!(added(2100).abs() < 1e-9, "{}", added(2100));
    assert!((rot(&tl, 2500) - 100.0).abs() < 1e-9);
    // Played back it bounces on its way back.
    let back = r#"dur="2000" autoRev="1" fill="hold""#;
    let tl = played("emph", HOLD, &bouncing_turn(40_000, 6_000_000, back));
    let added = |ms: u32| rot(&tl, ms) - (100.0 - f64::from(ms - 1200) / 12.0);
    assert!(added(1240) > 1.0, "{}", added(1240));
    assert!(added(2100).abs() < 1e-9, "{}", added(2100));
}

#[test]
fn a_change_whose_values_go_bounces_to_its_end_first() {
    let turn = bouncing_turn(50_000, 6_000_000, r#"dur="6000""#);
    let tl = played("emph", HOLD, &turn);
    assert!(at(&tl, 3169).rot > 102.0);
    let gone = tl.state(&At::step(1, 6000));
    assert!(gone.shapes.get("2").is_none_or(|s| s.rot == 0.0));
}

#[test]
fn a_place_bounces_by_its_whole_change_and_a_path_the_way_it_ends() {
    // The squares of PowerPoint 16.114's movie, on a slide of 960 by 540 points.
    let behaviour = |kind: &str, attrs: &str, name: &str, inner: &str| {
        format!(
            r#"<p:{kind} {attrs} p14:bounceEnd="50000"><p:cBhvr><p:cTn id="12" dur="6000" fill="hold"/>{TARGET}{name}</p:cBhvr>{inner}</p:{kind}>"#
        )
    };
    let slow_end = behaviour(
        "anim",
        r#"calcmode="lin" valueType="num""#,
        "<p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst>",
        r##"<p:tavLst><p:tav tm="0"><p:val><p:strVal val="#ppt_x"/></p:val></p:tav><p:tav tm="80000"><p:val><p:strVal val="#ppt_x+0.6"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="#ppt_x+0.625"/></p:val></p:tav></p:tavLst>"##,
    );
    let bent = behaviour(
        "animMotion",
        r#"origin="layout" path="M 0 0 L 0.45 0 L 0.45 0.08 E" pathEditMode="relative""#,
        "",
        "",
    );
    let moved = |behaviour: &str, ms: u32| {
        let tl = played("emph", HOLD, behaviour);
        assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
        let (from, to) = (at(&tl, 0), at(&tl, ms));
        (to.cx - from.cx, to.cy - from.cy)
    };
    let near = |found: f64, points: f64| (found - points).abs() < 1.0;
    // Points of 1/72 inch are 4/3 px.
    let points = |(x, y): (f64, f64)| (x * 0.75, y * 0.75);
    for (ms, x) in [(1485, 357.0), (3000, 600.0), (3299, 624.0), (3993, 594.0)] {
        let (found, _) = points(moved(&slow_end, ms));
        assert!(near(found, x), "{ms}: {found}");
    }
    for (ms, x, y) in [
        (990, 168.0, 0.0),
        (2805, 432.0, 25.0),
        (3300, 432.0, 57.0),
        (3993, 432.0, 41.0),
    ] {
        let (across, down) = points(moved(&bent, ms));
        assert!(near(across, x) && near(down, y), "{ms}: {across} {down}");
    }
}

#[test]
fn a_growth_a_path_and_a_place_bounce_too() {
    let behaviour = |kind: &str, attrs: &str, name: &str, inner: &str| {
        format!(
            r#"<p:{kind} {attrs} p14:bounceEnd="50000"><p:cBhvr><p:cTn id="12" dur="6000" fill="hold"/>{TARGET}{name}</p:cBhvr>{inner}</p:{kind}>"#
        )
    };
    let growth = behaviour("animScale", "", "", r#"<p:by x="300000" y="300000"/>"#);
    let path = behaviour(
        "animMotion",
        r#"origin="layout" path="M 0 0 L 0.625 0 E" pathEditMode="relative""#,
        "",
        "",
    );
    let place = behaviour(
        "anim",
        r#"calcmode="lin" valueType="num""#,
        "<p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst>",
        r##"<p:tavLst><p:tav tm="0"><p:val><p:strVal val="#ppt_x"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="#ppt_x+0.625"/></p:val></p:tav></p:tavLst>"##,
    );
    // The share of the change each stands past its end at its first turn, a little after the
    // middle: a small change in its own unit swings on a slower spring than a turn of 100.
    let past = |behaviour: &str, value: fn(&ShapeState) -> f64| {
        let tl = played("emph", HOLD, behaviour);
        assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
        let (first, last) = (value(&at(&tl, 0)), value(&at(&tl, 6000)));
        let most = (3000..6000)
            .step_by(5)
            .map(|ms| (value(&at(&tl, ms)) - last) / (last - first))
            .fold(0.0, f64::max);
        assert!((value(&at(&tl, 1500)) - (first + last) / 2.0).abs() < 1e-6);
        most
    };
    let (grown, moved, placed) = (
        past(&growth, |s| s.scale.0),
        past(&path, |s| s.cx),
        past(&place, |s| s.cx),
    );
    assert!((moved - placed).abs() < 1e-9, "{moved} {placed}");
    assert!(
        grown > 0.03 && moved > grown && moved < 0.05,
        "{grown} {moved}"
    );
}

#[test]
fn an_element_whose_place_or_size_is_past_every_number_is_left_out_alone() {
    // A finite share of the slide whose length in px is not finite.
    for property in ["ppt_x", "ppt_y", "ppt_w", "ppt_h"] {
        let set = format!(
            r#"<p:set><p:cBhvr><p:cTn id="12" dur="1"{HOLD}/>{TARGET}<p:attrNameLst><p:attrName>{property}</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="1e307"/></p:to></p:set>"#
        );
        let effect = effect(10, 9, "emph", "clickEffect", &set);
        let d = deck(&[two_boxes("", &timing(&[vec![effect]]))]);
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        let drawn = play(&rest(&d, 0), &tl, &At::step(1, 500)).expect("the slide is drawn");
        let key = |spid: &str| &tl.targets()[spid].key;
        let left_out: Vec<&String> = drawn.skipped.iter().map(|s| &s.key).collect();
        assert_eq!(left_out, [key("2")], "{property}");
        assert!(!holds(&drawn.frame.list, key("2")), "{property}");
    }
}
