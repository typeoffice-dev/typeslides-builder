//! The clocks of a timing tree's nodes inside one another, as PowerPoint 16.114 played them
//! (`testing/powerpoint-probes/time-dials`): a turn of 100 degrees in 1000 ms that begins 500 ms
//! into its effect, read while its behaviour, its effect, the effect's group or the click step
//! repeats, reverses, changes the pace or stops.

use crate::tests::{deck, slide_xml};
use crate::{At, SlideTimeline};

const BOX: &str = r#"<p:sp><p:nvSpPr><p:cNvPr id="SPID" name="dial"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1524000" y="2159000"/><a:ext cx="2540000" cy="508000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></p:spPr></p:sp>"#;

/// The attributes each level states beside its start and its `fill`.
#[derive(Clone, Copy, Default)]
struct Levels<'a> {
    behaviour: &'a str,
    effect: &'a str,
    group: &'a str,
    click: &'a str,
}

/// The same attributes on one level at a time: the behaviour, the effect, the group.
fn each(attrs: &str) -> [Levels<'_>; 3] {
    [
        Levels {
            behaviour: attrs,
            ..Levels::default()
        },
        Levels {
            effect: attrs,
            ..Levels::default()
        },
        Levels {
            group: attrs,
            ..Levels::default()
        },
    ]
}

/// A turn of the dial `spid` by `degrees` over `ms`, starting `begin` ms into its effect.
fn turn(id: u32, spid: u32, (degrees, ms, begin): (u32, u32, u32), attrs: &str) -> String {
    format!(
        r#"<p:animRot by="{}"><p:cBhvr><p:cTn id="{id}" dur="{ms}"{attrs} fill="hold"><p:stCondLst><p:cond delay="{begin}"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#,
        degrees * 60_000
    )
}

/// A container starting `begin` ms into its own.
fn container(kind: &str, id: u32, begin: &str, attrs: &str, children: &str) -> String {
    let fill = if attrs.contains("fill=") {
        ""
    } else {
        r#" fill="hold""#
    };
    format!(
        r#"<p:{kind}><p:cTn id="{id}"{attrs}{fill}><p:stCondLst><p:cond delay="{begin}"/></p:stCondLst><p:childTnLst>{children}</p:childTnLst></p:cTn></p:{kind}>"#
    )
}

/// The timeline of a slide of three dials, 2, 3 and 4, whose root holds the main sequence of
/// `clicks` and `beside` it.
fn timeline(clicks: &str, beside: &str) -> SlideTimeline {
    let timing = format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{clicks}</p:childTnLst></p:cTn></p:seq>{beside}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
    );
    let tree: String = (2..5)
        .map(|spid| BOX.replace("SPID", &spid.to_string()))
        .collect();
    let d = deck(&[slide_xml(&tree, "3080D0", "", &timing)]);
    SlideTimeline::read(&d, 0).expect("the slide reads")
}

/// The dial's timeline: one click step whose levels state `levels`.
fn dial(levels: Levels<'_>) -> SlideTimeline {
    let behaviour = turn(6, 2, (100, 1000, 500), levels.behaviour);
    let effect = format!(
        r#" presetID="8" presetClass="emph" presetSubtype="0"{} nodeType="clickEffect""#,
        levels.effect
    );
    let effect = container("par", 5, "0", &effect, &behaviour);
    let group = container("par", 4, "0", levels.group, &effect);
    timeline(&container("par", 3, "indefinite", levels.click, &group), "")
}

/// Asserts the angles the dial of `levels` shows, as `(ms into the step, degrees)`.
fn shows(levels: Levels<'_>, angles: &[(u32, f64)]) {
    let tl = dial(levels);
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    for &(ms, degrees) in angles {
        let shown = angle(&tl, At::step(1, ms), "2");
        assert!(
            (shown - degrees).abs() < 1e-6,
            "{ms} ms into {}/{}/{}/{}: {shown} against {degrees}",
            levels.behaviour,
            levels.effect,
            levels.group,
            levels.click,
        );
    }
}

fn angle(tl: &SlideTimeline, at: At, spid: &str) -> f64 {
    tl.state(&at).shapes.get(spid).map_or(0.0, |s| s.rot)
}

#[test]
fn a_container_that_repeats_plays_its_children_anew() {
    let [behaviour, effect, group] = each(r#" repeatCount="2500""#);
    // The behaviour's own plays follow one another; a container's play is all its children last,
    // the rest before the turn with it.
    shows(
        behaviour,
        &[
            (400, 0.0),
            (1000, 50.0),
            (2000, 50.0),
            (3000, 50.0),
            (6000, 50.0),
        ],
    );
    for container in [effect, group] {
        shows(
            container,
            &[
                (1000, 50.0),
                (1700, 0.0),
                (2500, 50.0),
                (3200, 0.0),
                (3600, 10.0),
                (3750, 25.0),
                (6000, 25.0),
            ],
        );
    }
}

#[test]
fn a_repeat_duration_alone_plays_a_node_until_it_has_passed() {
    let [behaviour, effect, group] = each(r#" repeatDur="3700""#);
    shows(behaviour, &[(1000, 50.0), (2000, 50.0), (6000, 70.0)]);
    for container in [effect, group] {
        shows(
            container,
            &[(1000, 50.0), (2500, 50.0), (3600, 10.0), (6000, 20.0)],
        );
    }
}

#[test]
fn a_container_that_reverses_plays_its_children_back() {
    let [behaviour, effect, group] = each(r#" autoRev="1""#);
    shows(behaviour, &[(1000, 50.0), (2000, 50.0), (6000, 0.0)]);
    for container in [effect, group] {
        shows(
            container,
            &[(1000, 50.0), (2000, 50.0), (2600, 0.0), (6000, 0.0)],
        );
    }
    // One and a half plays end where the second play's forward half does.
    let [behaviour, effect, group] = each(r#" repeatCount="1500" autoRev="1""#);
    shows(behaviour, &[(2000, 50.0), (3000, 50.0), (6000, 100.0)]);
    for container in [effect, group] {
        shows(
            container,
            &[(2000, 50.0), (3000, 0.0), (4000, 50.0), (6000, 100.0)],
        );
    }
}

#[test]
fn a_containers_speed_paces_its_childrens_starts_too() {
    let [behaviour, effect, group] = each(r#" spd="50000""#);
    shows(behaviour, &[(500, 0.0), (1500, 50.0), (2500, 100.0)]);
    for container in [effect, group] {
        shows(
            container,
            &[(1000, 0.0), (2000, 50.0), (3000, 100.0), (6000, 100.0)],
        );
    }
}

/// Asserts the angles a dial of PowerPoint's movie shows, as `(ms into the step, degrees)`, each
/// read from a frame to a tenth of a degree, the frame's time to a few ms.
fn stands(levels: Levels<'_>, angles: &[(u32, f64)]) {
    let tl = dial(levels);
    for &(ms, degrees) in angles {
        let shown = angle(&tl, At::step(1, ms), "2");
        assert!(
            (shown - degrees).abs() < 1.0,
            "{ms} ms into {}/{}/{}: {shown} against {degrees}",
            levels.behaviour,
            levels.effect,
            levels.group,
        );
    }
}

#[test]
fn a_speed_below_0_plays_a_behaviour_back_and_a_containers_children_not_at_all() {
    let [behaviour, effect, group] = each(r#" spd="-100000""#);
    shows(
        behaviour,
        &[(400, 0.0), (500, 100.0), (1000, 50.0), (6000, 0.0)],
    );
    for container in [effect, group] {
        shows(container, &[(400, 0.0), (1000, 0.0), (6000, 0.0)]);
    }
}

#[test]
fn the_accelerations_of_a_container_bend_its_childrens_time() {
    let [behaviour, effect, group] = each(r#" accel="50000""#);
    stands(
        behaviour,
        &[(660, 1.8), (825, 12.3), (858, 15.6), (1485, 98.0)],
    );
    for container in [effect, group] {
        stands(container, &[(758, 1.2), (1485, 98.0)]);
    }
    let [behaviour, effect, group] = each(r#" accel="30000" decel="50000""#);
    stands(
        behaviour,
        &[
            (594, 1.2),
            (693, 8.9),
            (726, 13.3),
            (1123, 77.7),
            (1319, 97.0),
        ],
    );
    for container in [effect, group] {
        stands(
            container,
            &[
                (561, 6.0),
                (924, 65.3),
                (958, 69.9),
                (1123, 88.4),
                (1353, 99.3),
            ],
        );
    }
}

#[test]
fn a_time_filter_that_goes_back_ends_a_behaviour_there_and_a_container_at_its_childrens_ends() {
    let [behaviour, effect, group] = each(r#" tmFilter="0,0; .5,1; 1,0""#);
    shows(behaviour, &[(750, 50.0), (1250, 50.0), (6000, 0.0)]);
    for container in [effect, group] {
        // The turn has started, so it goes on past its start until the filter is through.
        shows(
            container,
            &[
                (500, 50.0),
                (1000, 50.0),
                (1250, 0.0),
                (1400, -30.0),
                (1500, 100.0),
                (6000, 100.0),
            ],
        );
    }
}

#[test]
fn a_click_steps_reversal_takes_back_what_its_children_changed() {
    let once = Levels {
        click: r#" autoRev="1""#,
        ..Levels::default()
    };
    shows(once, &[(1000, 50.0), (1500, 0.0), (2000, 0.0), (6000, 0.0)]);
    let again = Levels {
        click: r#" repeatCount="1500" autoRev="1""#,
        ..Levels::default()
    };
    shows(
        again,
        &[(1000, 50.0), (2000, 0.0), (4000, 50.0), (4500, 0.0)],
    );
}

#[test]
fn a_node_that_states_no_fill_leaves_nothing_behind() {
    // `container` fills a hold in where the attributes state no fill.
    let turned = turn(6, 2, (100, 1000, 0), "");
    let effect = |attrs: &str| {
        let effect = container(
            "par",
            5,
            "0",
            r#" presetID="8" presetClass="emph" presetSubtype="0" nodeType="clickEffect""#,
            &turned,
        );
        let held = r#" fill="hold"><p:stCondLst><p:cond delay="0"/>"#;
        assert!(effect.contains(held), "{effect}");
        let stated = effect.replacen(
            held,
            &format!(r#"{attrs}><p:stCondLst><p:cond delay="0"/>"#),
            1,
        );
        timeline(
            &container(
                "par",
                3,
                "indefinite",
                "",
                &container("par", 4, "0", "", &stated),
            ),
            "",
        )
    };
    let longer = effect(r#" dur="2500""#);
    assert_eq!(angle(&longer, At::step(1, 2400), "2"), 100.0);
    assert_eq!(angle(&longer, At::step(1, 2500), "2"), 0.0);
    for fill in [r#" fill="remove""#, r#" fill="transition""#, ""] {
        assert_eq!(angle(&effect(fill), At::step(1, 1000), "2"), 0.0, "{fill}");
    }
    for fill in [r#" fill="hold""#, r#" fill="freeze""#] {
        assert_eq!(
            angle(&effect(fill), At::step(1, 1000), "2"),
            100.0,
            "{fill}"
        );
    }
}

#[test]
fn an_exclusive_groups_child_ends_the_one_playing_where_it_stands() {
    // Two turns of 50 degrees a second beside the main sequence, the second starting while the
    // first plays.
    let child = |id: u32, spid: u32, begin: &str, ms: u32, fill: &str| {
        let behaviour = turn(id + 3, spid, (ms / 20, ms, 0), "");
        let effect = container(
            "par",
            id + 2,
            "0",
            r#" presetID="8" presetClass="emph" presetSubtype="0" nodeType="withEffect""#,
            &behaviour,
        );
        let group = container("par", id + 1, "0", "", &effect);
        container("par", id, begin, fill, &group)
    };
    let main = container(
        "par",
        3,
        "indefinite",
        "",
        &container(
            "par",
            4,
            "0",
            "",
            &container(
                "par",
                5,
                "0",
                r#" presetID="8" presetClass="emph" presetSubtype="0" nodeType="clickEffect""#,
                &turn(6, 4, (200, 4000, 0), ""),
            ),
        ),
    );
    let group = |kind: &str, fill: &str| {
        let children = [
            child(10, 2, "500", 4000, fill),
            child(20, 3, "1500", 2000, fill),
        ]
        .concat();
        timeline(&main, &container(kind, 9, "0", "", &children))
    };
    let first = |tl: &SlideTimeline, ms: u32| angle(tl, At::step(0, ms), "2");
    let second = |tl: &SlideTimeline, ms: u32| angle(tl, At::step(0, ms), "3");
    let held = group("excl", r#" fill="hold""#);
    assert!(held.unplayed().is_empty(), "{:?}", held.unplayed());
    assert!((first(&held, 1000) - 25.0).abs() < 1e-6);
    // It stands at the 50 degrees the second one's start found, and does not go on once that
    // one has ended.
    for ms in [1500, 3000, 6000] {
        assert!(
            (first(&held, ms) - 50.0).abs() < 1e-6,
            "{ms}: {}",
            first(&held, ms)
        );
    }
    assert!((second(&held, 2500) - 50.0).abs() < 1e-6);
    assert!((second(&held, 6000) - 100.0).abs() < 1e-6);
    let removed = group("excl", r#" fill="remove""#);
    assert!((first(&removed, 1400) - 45.0).abs() < 1e-6);
    assert_eq!(first(&removed, 1500), 0.0);
    // A p:par plays both.
    let both = group("par", r#" fill="hold""#);
    assert!((first(&both, 3000) - 125.0).abs() < 1e-6);
}
