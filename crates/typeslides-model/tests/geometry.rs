//! Preset shapes, text warps and custom geometry evaluated from the standard's
//! definitions.

use std::collections::BTreeMap;

use typecore_model::geometry::{
    AdjustHandle, GeometryPath, PathCommand, PathFill, custom, of_shape, preset, preset_names,
    warp, warp_names,
};
use typecore_model::schema::a;
use typeslides_model::read_part;

const PT: f64 = 12_700.0;
const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn none() -> BTreeMap<String, f64> {
    BTreeMap::new()
}

/// Every point the pen moves to, in points: move and line targets and arc ends.
fn pen_points(path: &GeometryPath) -> Vec<(f64, f64)> {
    path.commands
        .iter()
        .filter_map(|c| match c {
            PathCommand::MoveTo(x, y) | PathCommand::LineTo(x, y) => Some((x / PT, y / PT)),
            PathCommand::ArcTo(a) => Some((a.end.0 / PT, a.end.1 / PT)),
            PathCommand::QuadTo { end, .. } | PathCommand::CubicTo { end, .. } => {
                Some((end.0 / PT, end.1 / PT))
            }
            PathCommand::Close => None,
        })
        .collect()
}

fn finite(path: &GeometryPath) -> bool {
    let ok = |(x, y): (f64, f64)| x.is_finite() && y.is_finite();
    path.commands.iter().all(|c| match c {
        PathCommand::MoveTo(x, y) | PathCommand::LineTo(x, y) => ok((*x, *y)),
        PathCommand::QuadTo { control, end } => ok(*control) && ok(*end),
        PathCommand::CubicTo {
            control1,
            control2,
            end,
        } => ok(*control1) && ok(*control2) && ok(*end),
        PathCommand::ArcTo(a) => ok(a.end) && a.rx.is_finite() && a.ry.is_finite(),
        PathCommand::Close => true,
    })
}

#[test]
fn every_preset_and_warp_the_standard_defines_draws_finite_paths() {
    assert_eq!(preset_names().count(), 187);
    assert_eq!(warp_names().count(), 40);
    for name in preset_names() {
        let def = preset(name).unwrap();
        for (w, h) in [(914_400.0, 457_200.0), (457_200.0, 914_400.0), (0.0, 0.0)] {
            let paths = def.paths(w, h, &none());
            assert!(!paths.is_empty(), "{name}");
            assert!(paths.iter().all(finite), "{name}");
            let r = def.text_rect(w, h, &none());
            assert!(r.left.is_finite() && r.bottom.is_finite(), "{name}");
        }
    }
    for name in warp_names() {
        let paths = warp(name).unwrap().paths(914_400.0, 457_200.0, &none());
        assert!(paths.iter().all(finite), "{name}");
    }
    assert!(preset("notAPreset").is_none());
}

#[test]
fn the_pentagon_lands_on_the_vertices_powerpoint_drew() {
    // PowerPoint 16.113 for Mac drew a 94.56 by 56.88 pt pentagon through these five
    // vertices.
    let paths = preset("pentagon")
        .unwrap()
        .paths(94.56 * PT, 56.88 * PT, &none());
    let expected = [
        (0.0, 21.73),
        (47.28, 0.0),
        (94.56, 21.73),
        (76.5, 56.88),
        (18.06, 56.88),
    ];
    let points = pen_points(&paths[0]);
    assert_eq!(points.len(), 5);
    for (p, e) in points.iter().zip(expected) {
        assert!(
            (p.0 - e.0).abs() < 0.02 && (p.1 - e.1).abs() < 0.02,
            "{points:?}"
        );
    }
}

/// `upArrow`, which the published `presetShapeDefinitions.xml` leaves out and
/// TypeCORE's `scripts/geometry-errata.xml` supplies, draws the vertices PowerPoint 16.113.4 for Mac
/// drew, in PowerPoint's order: `testing/powerpoint-probes/up-arrow`, read from its PDF
/// and measured from the frame's top-left corner in points. The PDF writes seven
/// significant digits; the largest gap between PowerPoint's vertices and the exact
/// formulas is 0.0007 pt (8.9 EMU, the 396 pt tall frame), so each vertex is pinned to
/// 0.001 pt. The over-cap cases tell `maxAdj2 = 100000 h / ss` from the duplicated
/// `upDownArrow` block's `50000 h / ss`, which pins the wide head at 36 pt and the tall
/// one at 198 pt. Only the path is measured; the text rectangle and connection sites
/// are the erratum's, not PowerPoint's.
#[test]
fn the_up_arrow_lands_on_the_vertices_powerpoint_drew() {
    type Case = (
        &'static str,
        f64,
        f64,
        &'static [(&'static str, f64)],
        [(f64, f64); 7],
    );
    #[rustfmt::skip]
    let cases: [Case; 9] = [
        ("default", 1_828_800.0, 2_743_200.0, &[], [(0.0, 72.0), (72.0, 0.0), (144.0, 72.0), (108.0, 72.0), (108.0, 216.0), (36.0, 216.0), (36.0, 72.0)]),
        ("adj-25000-75000", 1_828_800.0, 2_743_200.0, &[("adj1", 25_000.0), ("adj2", 75_000.0)], [(0.0, 108.0), (72.0, 0.0), (144.0, 108.0), (90.0, 108.0), (90.0, 216.0), (54.0, 216.0), (54.0, 108.0)]),
        ("adj-100000-100000", 1_828_800.0, 2_743_200.0, &[("adj1", 100_000.0), ("adj2", 100_000.0)], [(0.0, 144.0), (72.0, 0.0), (144.0, 144.0), (144.0, 144.0), (144.0, 216.0), (0.0, 216.0), (0.0, 144.0)]),
        ("adj1-0", 1_828_800.0, 2_743_200.0, &[("adj1", 0.0), ("adj2", 50_000.0)], [(0.0, 72.0), (72.0, 0.0), (144.0, 72.0), (72.0, 72.0), (72.0, 216.0), (72.0, 216.0), (72.0, 72.0)]),
        ("wide-default", 5_486_400.0, 914_400.0, &[], [(0.0, 36.0), (216.0, 0.0), (432.0, 36.0), (324.0, 36.0), (324.0, 72.0), (108.0, 72.0), (108.0, 36.0)]),
        ("wide-adj2-150000", 5_486_400.0, 914_400.0, &[("adj1", 50_000.0), ("adj2", 150_000.0)], [(0.0, 72.0), (216.0, 0.0), (432.0, 72.0), (324.0, 72.0), (324.0, 72.0), (108.0, 72.0), (108.0, 72.0)]),
        ("tall-adj2-300000", 914_400.0, 5_029_200.0, &[("adj1", 50_000.0), ("adj2", 300_000.0)], [(0.0, 215.9993), (36.0, 0.0), (72.0, 215.9993), (54.0002, 215.9993), (54.0002, 396.0), (18.0002, 396.0), (18.0002, 215.9993)]),
        ("tall-adj2-700000", 914_400.0, 5_029_200.0, &[("adj1", 50_000.0), ("adj2", 700_000.0)], [(0.0, 396.0), (36.0, 0.0), (72.0, 396.0), (54.0002, 396.0), (54.0002, 396.0), (18.0002, 396.0), (18.0002, 396.0)]),
        ("odd-frame", 1_234_567.0, 2_345_678.0, &[("adj1", 33_333.0), ("adj2", 66_667.0)], [(0.0, 64.8071), (48.6051, 0.0), (97.2100, 64.8071), (64.8065, 64.8071), (64.8065, 184.6991), (32.4036, 184.6991), (32.4036, 64.8071)]),
    ];
    let def = preset("upArrow").unwrap();
    for (case, w, h, adjust, expected) in cases {
        let adjust: BTreeMap<String, f64> =
            adjust.iter().map(|(n, v)| ((*n).to_owned(), *v)).collect();
        let paths = def.paths(w, h, &adjust);
        assert_eq!(paths.len(), 1, "{case}");
        assert!(
            matches!(paths[0].commands.last(), Some(PathCommand::Close)),
            "{case}"
        );
        let points = pen_points(&paths[0]);
        assert_eq!(points.len(), 7, "{case}: {points:?}");
        for (p, e) in points.iter().zip(expected) {
            assert!(
                (p.0 - e.0).abs() < 0.001 && (p.1 - e.1).abs() < 0.001,
                "{case}: {points:?}"
            );
        }
    }
}

#[test]
fn arc_angles_are_visual_angles() {
    // Only the visual reading of `arcTo`'s angles brings a swing from 45 degrees back
    // to 0 onto the right-hand edge of a 200 by 100 pt box.
    let adjust = BTreeMap::from([("adj1".to_owned(), 2_700_000.0), ("adj2".to_owned(), 0.0)]);
    let paths = preset("arc")
        .unwrap()
        .paths(200.0 * PT, 100.0 * PT, &adjust);
    let last = *pen_points(&paths[1]).last().unwrap();
    assert!(
        (last.0 - 200.0).abs() < 0.02 && (last.1 - 50.0).abs() < 0.02,
        "{last:?}"
    );
}

#[test]
fn a_shape_adjust_value_replaces_the_default() {
    let def = preset("roundRect").unwrap();
    assert_eq!(def.adjust_defaults(), vec![("adj", 16_667.0)]);
    let square = def.paths(
        100.0 * PT,
        100.0 * PT,
        &BTreeMap::from([("adj".to_owned(), 0.0)]),
    );
    assert_ne!(def.paths(100.0 * PT, 100.0 * PT, &none()), square);
}

#[test]
fn connection_sites_follow_the_standard() {
    let sites = preset("rect")
        .unwrap()
        .connection_sites(200.0, 100.0, &none());
    let points: Vec<_> = sites.iter().map(|s| (s.x, s.y, s.angle)).collect();
    assert_eq!(
        points,
        vec![
            (100.0, 0.0, 16_200_000.0),
            (0.0, 50.0, 10_800_000.0),
            (100.0, 100.0, 5_400_000.0),
            (200.0, 50.0, 0.0)
        ]
    );
}

#[test]
fn a_full_turn_arc_draws_as_two_halves_and_flags_come_from_the_standard() {
    let ellipse = preset("ellipse")
        .unwrap()
        .paths(10.0 * PT, 10.0 * PT, &none());
    let arcs = ellipse[0]
        .commands
        .iter()
        .filter(|c| matches!(c, PathCommand::ArcTo(_)))
        .count();
    assert_eq!(arcs, 4);
    let can = preset("can").unwrap().paths(50.0 * PT, 80.0 * PT, &none());
    let flags: Vec<_> = can.iter().map(|p| (p.fill, p.stroke)).collect();
    assert_eq!(
        flags,
        vec![
            (PathFill::Norm, false),
            (PathFill::Lighten, false),
            (PathFill::None, true)
        ]
    );
}

#[test]
fn a_circular_arrow_with_no_head_width_collapses_to_the_point_powerpoint_drew() {
    let adjust: BTreeMap<String, f64> = ["adj1", "adj2", "adj3", "adj4", "adj5"]
        .into_iter()
        .map(|n| (n.to_owned(), 0.0))
        .collect();
    let (w, h) = (220.0 * 9_525.0, 150.0 * 9_525.0);
    let points = pen_points(&preset("circularArrow").unwrap().paths(w, h, &adjust)[0]);
    let (x0, y0) = points[0];
    assert!(points.len() > 4);
    assert!(
        points
            .iter()
            .all(|(x, y)| (x - x0).abs() < 0.02 && (y - y0).abs() < 0.02)
    );
    let mirrored = pen_points(&preset("leftCircularArrow").unwrap().paths(w, h, &adjust)[0]);
    assert!(
        mirrored
            .iter()
            .any(|(x, _)| (x - mirrored[0].0).abs() > 40.0)
    );
}

/// A rounded rectangle's text rectangle is inset by the sagitta of its corner arc on
/// every side: SlideGlance 1's proposal deck slide 35 callout, 291 by 64.5 px with
/// `adj` 20768, insets 3.92 px, the gap that made PowerPoint break a line a token
/// earlier.
#[test]
fn a_rounded_rectangle_insets_its_text_by_the_corner_sagitta() {
    let def = preset("roundRect").unwrap();
    let adjust = BTreeMap::from([("adj".to_owned(), 20_768.0)]);
    let (l, t, r, b) = def.text_rect(291.0, 64.5, &adjust).insets(291.0, 64.5);
    assert!((l - 3.923).abs() < 0.01, "{l}");
    for side in [t, r, b] {
        assert!((side - l).abs() < 1e-9);
    }
    let plain = preset("rect").unwrap().text_rect(291.0, 64.5, &none());
    assert_eq!(plain.insets(291.0, 64.5), (0.0, 0.0, 0.0, 0.0));
    // A preset the hand-written rule never covered: a chevron's text rectangle.
    let chevron = preset("chevron").unwrap().text_rect(200.0, 100.0, &none());
    assert!(chevron.left > 0.0 && chevron.right < 200.0, "{chevron:?}");
}

#[test]
fn custom_geometry_is_evaluated_like_a_preset() {
    let geometry: a::CustomGeometry2D = read_part(
        format!(
            r#"<a:custGeom {NS}><a:avLst/><a:gdLst><a:gd name="mid" fmla="*/ w 1 2"/></a:gdLst><a:rect l="mid" t="t" r="r" b="b"/><a:pathLst><a:path w="100" h="100"><a:moveTo><a:pt x="0" y="100"/></a:moveTo><a:lnTo><a:pt x="50" y="0"/></a:lnTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#
        )
        .as_bytes(),
    )
    .unwrap();
    let def = custom(&geometry);
    let paths = def.paths(200.0, 50.0, &none());
    assert_eq!(
        pen_points(&paths[0])
            .iter()
            .map(|p| (p.0 * PT, p.1 * PT))
            .collect::<Vec<_>>(),
        vec![(0.0, 50.0), (100.0, 0.0), (200.0, 50.0)]
    );
    assert_eq!(def.text_rect(200.0, 50.0, &none()).left, 100.0);
}

#[test]
fn a_shapes_preset_and_adjust_values_come_from_its_properties() {
    let sp_pr: a::ShapeProperties = read_part(
        format!(r#"<a:spPr {NS}><a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 5000"/></a:avLst></a:prstGeom></a:spPr>"#)
            .as_bytes(),
    )
    .unwrap();
    let (def, adjust) = of_shape(&sp_pr).unwrap();
    assert_eq!(def.name, "roundRect");
    assert_eq!(adjust.get("adj"), Some(&5000.0));
}

/// PowerPoint 16.113.4 opened a preset whose `a:avLst` stated none of its adjust values or
/// all of them in the standard's order, and asked to repair every other case
/// (`testing/powerpoint-probes/adjust-values/readings.json`).
#[test]
fn a_preset_opens_with_none_or_all_of_its_adjust_values_in_the_standards_order() {
    let readings = include_str!("../../../testing/powerpoint-probes/adjust-values/readings.json");
    let cases = include_str!("../../../testing/powerpoint-probes/adjust-values/make_decks.py");
    let results = readings
        .split_once("\"cases\"")
        .expect("cases")
        .1
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('"').collect();
            (f.len() == 5).then(|| (f[1], f[3]))
        });
    let mut checked = 0;
    for (case, result) in results {
        // The case's line in make_decks.py: ("<case>", "<preset>", [names] | ALL),
        let line = cases
            .lines()
            .find(|l| l.trim_start().starts_with(&format!("(\"{case}\",")))
            .unwrap_or_else(|| panic!("{case} is not in make_decks.py"));
        let fields: Vec<&str> = line.split('"').collect();
        let preset = fields[3];
        let def = typecore_model::geometry::preset(preset).expect("preset");
        let all: Vec<&str> = def.adjusts().map(|(n, _)| n).collect();
        let stated: Vec<&str> = if line.contains(", ALL)") {
            all.clone()
        } else {
            fields[5..].iter().step_by(2).copied().collect()
        };
        let opened = result == "ok";
        assert_eq!(
            def.opens_with_adjusts(&stated),
            opened,
            "{case}: {preset} with {stated:?} (takes {all:?})"
        );
        checked += 1;
    }
    assert_eq!(checked, 25);
}

#[test]
fn a_rounded_rectangles_handle_stands_on_its_corner_and_drives_adj_within_its_range() {
    let def = preset("roundRect").unwrap();
    let handles = def.adjust_handles(1000.0, 500.0, &none());
    let [
        AdjustHandle::Xy {
            position,
            x: Some(x),
            y: None,
        },
    ] = handles.as_slice()
    else {
        panic!("{handles:?}");
    };
    // `pos x="x1" y="t"`, x1 = ss * a / 100000 with the default adj 16667.
    assert!((position.0 - 83.335).abs() < 1e-9, "{position:?}");
    assert_eq!(position.1, 0.0);
    assert_eq!(
        (x.guide.as_str(), x.min, x.max, x.value),
        ("adj", 0.0, 50000.0, 16667.0)
    );
    // Moved to x = 100 the corner is 100 / 500 of the short side.
    let moved = def
        .adjust_to(0, 1000.0, 500.0, &none(), (100.0, 40.0))
        .unwrap();
    assert_eq!(moved.get("adj"), Some(&20000.0));
    // Past the range the value holds at the handle's maximum, the standard's bound.
    let past = def
        .adjust_to(0, 1000.0, 500.0, &none(), (900.0, 0.0))
        .unwrap();
    assert_eq!(past.get("adj"), Some(&50000.0));
    assert!(
        def.adjust_to(1, 1000.0, 500.0, &none(), (0.0, 0.0))
            .is_none()
    );
}

#[test]
fn a_callouts_handle_drives_both_adjust_values_from_its_tip() {
    let def = preset("wedgeRectCallout").unwrap();
    let handles = def.adjust_handles(400.0, 200.0, &none());
    // `pos x="xPos" y="yPos"`: hc + w * adj1 / 100000, vc + h * adj2 / 100000.
    let expected = (
        200.0 + 400.0 * -20833.0 / 100000.0,
        100.0 + 200.0 * 62500.0 / 100000.0,
    );
    let position = handles[0].position();
    assert!((position.0 - expected.0).abs() < 1e-9 && (position.1 - expected.1).abs() < 1e-9);
    assert_eq!(
        handles[0]
            .ranges()
            .map(|r| r.guide.as_str())
            .collect::<Vec<_>>(),
        ["adj1", "adj2"]
    );
    let moved = def
        .adjust_to(0, 400.0, 200.0, &none(), (500.0, -60.0))
        .unwrap();
    assert_eq!(moved.get("adj1"), Some(&75000.0));
    assert_eq!(moved.get("adj2"), Some(&-80000.0));
}

#[test]
fn an_arcs_polar_handle_takes_the_angle_of_the_point() {
    let def = preset("arc").unwrap();
    let (w, h) = (600.0, 300.0);
    let handles = def.adjust_handles(w, h, &none());
    assert!(
        handles
            .iter()
            .all(|handle| matches!(handle, AdjustHandle::Polar { radius: None, angle: Some(a), .. } if a.max == 21599999.0)),
        "{handles:?}"
    );
    // Straight below the centre is a quarter turn.
    let moved = def.adjust_to(0, w, h, &none(), (w / 2.0, h)).unwrap();
    let angle = moved["adj1"];
    assert!((angle - 5_400_000.0).abs() <= 60.0, "{angle}");
    // The handle stands where it was moved to.
    let at = def.adjust_handles(w, h, &moved)[0].position();
    assert!(
        (at.0 - w / 2.0).abs() < 0.01 && (at.1 - h).abs() < 0.01,
        "{at:?}"
    );
}

#[test]
fn a_custom_geometrys_polar_handle_is_read_with_its_bounds() {
    let geometry: a::CustomGeometry2D = read_part(
        format!(
            r#"<a:custGeom {NS}><a:avLst><a:gd name="len" fmla="val 30000"/><a:gd name="ang" fmla="val 0"/></a:avLst><a:gdLst><a:gd name="rl" fmla="*/ ss len 100000"/><a:gd name="hx" fmla="cos rl ang"/><a:gd name="hy" fmla="sin rl ang"/><a:gd name="px" fmla="+- hc hx 0"/><a:gd name="py" fmla="+- vc hy 0"/><a:gd name="top" fmla="val 50000"/></a:gdLst><a:ahLst><a:ahPolar gdRefR="len" minR="0" maxR="top" gdRefAng="ang" minAng="0" maxAng="21599999"><a:pos x="px" y="py"/></a:ahPolar></a:ahLst><a:pathLst><a:path><a:moveTo><a:pt x="hc" y="vc"/></a:moveTo><a:lnTo><a:pt x="px" y="py"/></a:lnTo></a:path></a:pathLst></a:custGeom>"#
        )
        .as_bytes(),
    )
    .unwrap();
    let def = custom(&geometry);
    let handles = def.adjust_handles(200.0, 200.0, &none());
    let [
        AdjustHandle::Polar {
            position,
            radius: Some(radius),
            angle: Some(angle),
        },
    ] = handles.as_slice()
    else {
        panic!("{handles:?}");
    };
    assert_eq!(*position, (160.0, 100.0));
    // `maxR` names a guide.
    assert_eq!(
        (radius.min, radius.max, radius.value),
        (0.0, 50000.0, 30000.0)
    );
    assert_eq!((angle.min, angle.max), (0.0, 21599999.0));
    // Moved straight up by 50: a three-quarter turn and a quarter of the short side.
    let moved = def
        .adjust_to(0, 200.0, 200.0, &none(), (100.0, 50.0))
        .unwrap();
    assert!((moved["ang"] - 16_200_000.0).abs() <= 60.0, "{moved:?}");
    assert!((moved["len"] - 25_000.0).abs() <= 1.0, "{moved:?}");
    // Moved further than the greatest radius, it stops there.
    let far = def
        .adjust_to(0, 200.0, 200.0, &none(), (100.0, -500.0))
        .unwrap();
    assert_eq!(far["len"], 50_000.0);
}

#[test]
fn every_presets_handles_stand_at_finite_positions_within_finite_or_open_ranges() {
    let mut handles = 0;
    for name in preset_names() {
        let def = preset(name).unwrap();
        for handle in def.adjust_handles(914_400.0, 609_600.0, &none()) {
            handles += 1;
            let (x, y) = handle.position();
            assert!(x.is_finite() && y.is_finite(), "{name}: {handle:?}");
            for range in handle.ranges() {
                assert!(range.min <= range.max, "{name}: {range:?}");
                assert!(range.value.is_finite(), "{name}: {range:?}");
            }
        }
    }
    // presetShapeDefinitions.xml with its errata holds 243 `ahXY` and `ahPolar` elements.
    assert_eq!(handles, 243);
}

/// A custom geometry whose `a:pathLst` holds `paths`, each the commands of one `a:path`.
fn custom_of(paths: &[&str]) -> typecore_model::geometry::Definition {
    custom_with(&paths.iter().map(|p| ("", *p)).collect::<Vec<_>>())
}

/// A custom geometry whose `a:pathLst` holds `paths`, each the attributes and the commands of
/// one `a:path`.
fn custom_with(paths: &[(&str, &str)]) -> typecore_model::geometry::Definition {
    let list: String = paths
        .iter()
        .map(|(attrs, p)| format!("<a:path {attrs}>{p}</a:path>"))
        .collect();
    let geometry: a::CustomGeometry2D = read_part(
        format!(
            r#"<a:custGeom {NS}><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>{list}</a:pathLst></a:custGeom>"#
        )
        .as_bytes(),
    )
    .unwrap();
    custom(&geometry)
}

const MOVE: &str = r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo>"#;
const LINE: &str = r#"<a:lnTo><a:pt x="10" y="0"/></a:lnTo>"#;
const CUBIC: &str =
    r#"<a:cubicBezTo><a:pt x="1" y="1"/><a:pt x="2" y="2"/><a:pt x="3" y="3"/></a:cubicBezTo>"#;
const QUAD: &str = r#"<a:quadBezTo><a:pt x="1" y="1"/><a:pt x="2" y="2"/></a:quadBezTo>"#;
const ARC: &str = r#"<a:arcTo wR="5" hR="5" stAng="0" swAng="5400000"/>"#;
const CLOSE: &str = "<a:close/>";

/// PowerPoint 16.114 for Mac drew neither the fill nor the line of a custom geometry with a
/// path command that has no open subpath: a command after a close that is not a move (a
/// second close, a line, a curve or an arc), or a first command that is not a move. It drew
/// the whole geometry as nothing, the geometry's other paths included
/// (`testing/powerpoint-probes/path-validity`).
#[test]
fn a_command_with_no_open_subpath_makes_the_geometry_draw_nothing() {
    let rect = format!("{MOVE}{LINE}{LINE}{CLOSE}");
    assert!(!custom_of(&[&rect]).draws_nothing());
    for (name, bad) in [
        ("close, close", format!("{MOVE}{LINE}{LINE}{CLOSE}{CLOSE}")),
        ("close, line", format!("{MOVE}{LINE}{CLOSE}{LINE}")),
        ("close, cubic", format!("{MOVE}{LINE}{CLOSE}{CUBIC}")),
        ("close, quad", format!("{MOVE}{LINE}{CLOSE}{QUAD}")),
        ("close, arc", format!("{MOVE}{LINE}{CLOSE}{ARC}")),
        ("line first", format!("{LINE}{LINE}{CLOSE}")),
        ("cubic first", format!("{CUBIC}{LINE}{CLOSE}")),
        ("quad first", format!("{QUAD}{LINE}{CLOSE}")),
        ("arc first", format!("{ARC}{LINE}{CLOSE}")),
        ("close first", format!("{CLOSE}{MOVE}{LINE}{CLOSE}")),
    ] {
        assert!(custom_of(&[&bad]).draws_nothing(), "{name}");
        assert!(custom_of(&[&rect, &bad]).draws_nothing(), "{name} second");
        assert!(custom_of(&[&bad, &rect]).draws_nothing(), "{name} first");
    }
}

/// The same measurement drew a move followed by a close, two moves in a row, a path with no
/// close, and a close followed by a move as geometry, and an empty path beside a valid one;
/// a geometry with no path, or only empty paths, it drew as nothing.
#[test]
fn a_geometry_whose_commands_all_have_an_open_subpath_draws() {
    let rect = format!("{MOVE}{LINE}{LINE}{CLOSE}");
    for (name, ok) in [
        (
            "move, close",
            format!("{MOVE}{CLOSE}{MOVE}{LINE}{LINE}{CLOSE}"),
        ),
        ("move, move", format!("{MOVE}{MOVE}{LINE}{LINE}{CLOSE}")),
        ("no close", format!("{MOVE}{LINE}{LINE}")),
        ("close, move", format!("{rect}{rect}")),
        ("arc after move", format!("{MOVE}{ARC}{CLOSE}")),
    ] {
        assert!(!custom_of(&[&ok]).draws_nothing(), "{name}");
    }
    assert!(!custom_of(&["", &rect]).draws_nothing());
    assert!(custom_of(&[]).draws_nothing());
    assert!(custom_of(&[""]).draws_nothing());
    assert!(custom_of(&["", ""]).draws_nothing());
}

#[test]
fn no_preset_draws_nothing() {
    for name in preset_names() {
        assert!(!preset(name).unwrap().draws_nothing(), "{name}");
    }
}

/// PowerPoint 16.114 drew nothing for an invalid path whatever it stated: `fill="none"`,
/// `stroke="0"` and a size of 0 did not save it, alone or beside a valid path, while a valid
/// path of size 0 drew (`testing/powerpoint-probes/path-validity`, `pathattrs`).
#[test]
fn an_invalid_path_draws_nothing_whatever_attributes_it_states() {
    let valid = format!("{MOVE}{LINE}{LINE}{CLOSE}");
    let invalid = format!("{MOVE}{LINE}{LINE}{CLOSE}{CLOSE}");
    for attrs in [
        "",
        r#"fill="none""#,
        r#"stroke="0""#,
        r#"w="0" h="0""#,
        r#"fill="none" stroke="0""#,
    ] {
        assert!(custom_with(&[(attrs, &invalid)]).draws_nothing(), "{attrs}");
        assert!(
            custom_with(&[("", &valid), (attrs, &invalid)]).draws_nothing(),
            "{attrs} second"
        );
        assert!(
            custom_with(&[(attrs, &invalid), ("", &valid)]).draws_nothing(),
            "{attrs} first"
        );
        assert!(
            !custom_with(&[(attrs, &valid)]).draws_nothing(),
            "{attrs} valid"
        );
    }
}
