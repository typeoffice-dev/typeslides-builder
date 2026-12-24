//! Shape editing answers: point editing of a geometry's paths and its custom geometry written
//! back, a freeform from pointer samples, and shape merge.

use std::collections::BTreeMap;
use std::time::Instant;

use kurbo::{BezPath, Shape};
use sha2::{Digest, Sha256};
use typecore_model::geometry::{
    Contour, EditError, EditPath, HandleSide, MergeOp, Merged, NodeKind, NodeRef, PathCommand,
    PathFill, ScribbleRule, Segment, SegmentKind, SegmentRef, Stroke, curve, custom, freeform,
    merge, polygon, preset, scribble,
};
use typecore_model::schema::a;
use typecore_ooxml::write_fragment;
use typeslides_model::read_part;

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn none() -> BTreeMap<String, f64> {
    BTreeMap::new()
}

fn close(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
}

fn node(part: usize, contour: usize, node: usize) -> NodeRef {
    NodeRef {
        part,
        contour,
        node,
    }
}

fn custom_xml(paths: &str) -> a::CustomGeometry2D {
    read_part(
        format!(r#"<a:custGeom {NS}><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/><a:pathLst>{paths}</a:pathLst></a:custGeom>"#)
            .as_bytes(),
    )
    .unwrap()
}

/// The contours as one kurbo path, every contour closed where it is closed.
fn bez(contours: &[Contour]) -> BezPath {
    let mut p = BezPath::new();
    for c in contours {
        p.move_to(c.start);
        for s in &c.segments {
            match *s {
                Segment::Line { end } => p.line_to(end),
                Segment::Curve {
                    control1,
                    control2,
                    end,
                } => p.curve_to(control1, control2, end),
            }
        }
        if c.closed {
            p.close_path();
        }
    }
    p
}

fn area(path: &EditPath) -> f64 {
    path.parts
        .iter()
        .map(|p| bez(&p.contours).area())
        .sum::<f64>()
        .abs()
}

#[test]
fn an_ellipse_shows_four_smooth_vertices_at_its_sides() {
    let (w, h) = (2_000_000.0, 1_000_000.0);
    let path = preset("ellipse").unwrap().edit_path(w, h, &none());
    let nodes = path.nodes();
    let points: Vec<(f64, f64)> = nodes.iter().map(|n| n.point).collect();
    let expected = [(0.0, h / 2.0), (w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h)];
    assert_eq!(points.len(), 4, "{points:?}");
    for (p, e) in points.iter().zip(expected) {
        assert!(close(*p, e), "{p:?} != {e:?}");
    }
    assert!(
        nodes.iter().all(|n| n.kind == NodeKind::Smooth),
        "{nodes:?}"
    );
    let k = 4.0 / 3.0 * libm::tan(std::f64::consts::PI / 8.0);
    let after = nodes[0].after.unwrap();
    assert!(close(after, (0.0, h / 2.0 - k * h / 2.0)), "{after:?}");
    assert!(path.parts[0].contours[0].closed);
}

#[test]
fn an_arc_is_split_where_it_crosses_a_quarter_turn() {
    // A half turn from the left of a circle through its top to its right: two quarter cubics,
    // the vertex between them at the top.
    let g = custom_xml(
        r#"<a:path w="200" h="200"><a:moveTo><a:pt x="0" y="100"/></a:moveTo><a:arcTo wR="100" hR="100" stAng="10800000" swAng="10800000"/></a:path>"#,
    );
    let path = custom(&g).edit_path(200.0, 200.0, &none());
    let c = &path.parts[0].contours[0];
    assert_eq!(c.segments.len(), 2, "{c:?}");
    assert!(close(c.segments[0].end(), (100.0, 0.0)), "{c:?}");
    assert!(close(c.segments[1].end(), (200.0, 100.0)), "{c:?}");
    // An arc starting off the quarter turns is cut at the next one: from the top left (225
    // degrees) through the top to the right, cut at the top.
    let g = custom_xml(
        r#"<a:path w="200" h="200"><a:moveTo><a:pt x="29" y="29"/></a:moveTo><a:arcTo wR="100" hR="100" stAng="13500000" swAng="8100000"/></a:path>"#,
    );
    let c = &custom(&g).edit_path(200.0, 200.0, &none()).parts[0].contours[0];
    assert_eq!(c.segments.len(), 2, "{c:?}");
}

#[test]
fn an_arc_past_a_full_turn_ends_where_powerpoint_ends_it() {
    // PowerPoint 16.114 drew an arc from the circle's rightmost point swinging 420, -420, 450,
    // -450 and 810 degrees as one full turn ending where it began (`arc-over-turn`); the drawn
    // path and the point-editing path both end there.
    for sw in ["25200000", "-25200000", "27000000", "-27000000", "48600000"] {
        let g = custom_xml(&format!(
            r#"<a:path w="400" h="400"><a:moveTo><a:pt x="400" y="200"/></a:moveTo><a:arcTo wR="200" hR="200" stAng="0" swAng="{sw}"/></a:path>"#
        ));
        let def = custom(&g);
        let drawn = def.paths(400.0, 400.0, &none());
        let end = drawn[0]
            .commands
            .iter()
            .rev()
            .find_map(|c| match c {
                PathCommand::ArcTo(a) => Some(a.end),
                _ => None,
            })
            .unwrap();
        assert!(
            close(end, (400.0, 200.0)),
            "{sw}: drawn arc ends at {end:?}"
        );
        let edited = def.edit_path(400.0, 400.0, &none());
        let last = edited.parts[0].contours[0].segments.last().unwrap().end();
        assert!(
            close(last, (400.0, 200.0)),
            "{sw}: edit path ends at {last:?}"
        );
    }
}

#[test]
fn an_arc_of_many_turns_is_drawn_as_one_turn_in_a_bounded_number_of_pieces() {
    for (st, sw) in [
        ("0", "21600000000000"),
        ("0", "-21600000000000"),
        ("2700000", "21600000000000"),
        ("2160000000000000000000", "5400000"),
    ] {
        let g = custom_xml(&format!(
            r#"<a:path w="200" h="200"><a:moveTo><a:pt x="200" y="100"/></a:moveTo><a:arcTo wR="100" hR="100" stAng="{st}" swAng="{sw}"/></a:path>"#
        ));
        let start = Instant::now();
        let path = custom(&g).edit_path(200.0, 200.0, &none());
        assert!(start.elapsed().as_secs() < 1, "{st} {sw}");
        let c = &path.parts[0].contours[0];
        assert!(
            (1..=5).contains(&c.segments.len()),
            "{st} {sw}: {} pieces",
            c.segments.len()
        );
    }
}

#[test]
fn a_rectangle_shows_four_corners_joined_by_straight_segments() {
    let path = preset("rect").unwrap().edit_path(100.0, 50.0, &none());
    let nodes = path.nodes();
    assert_eq!(nodes.len(), 4);
    assert!(nodes.iter().all(|n| n.kind == NodeKind::Corner));
    // The handles stand on the edges, a third of the way along each.
    let (before, after) = (nodes[1].before.unwrap(), nodes[1].after.unwrap());
    assert!(close(before, (200.0 / 3.0, 0.0)), "{before:?}");
    assert!(close(after, (100.0, 50.0 / 3.0)), "{after:?}");
    for s in 0..4 {
        let r = SegmentRef {
            part: 0,
            contour: 0,
            segment: s,
        };
        assert_eq!(path.segment_kind(r), Some(SegmentKind::Straight));
    }
}

#[test]
fn a_quadratic_curve_is_shown_as_the_cubic_that_draws_it() {
    let g = custom_xml(
        r#"<a:path w="300" h="300"><a:moveTo><a:pt x="0" y="300"/></a:moveTo><a:quadBezTo><a:pt x="150" y="0"/><a:pt x="300" y="300"/></a:quadBezTo></a:path>"#,
    );
    let path = custom(&g).edit_path(300.0, 300.0, &none());
    let Segment::Curve {
        control1, control2, ..
    } = path.parts[0].contours[0].segments[0]
    else {
        panic!("not a curve");
    };
    assert!(close(control1, (100.0, 100.0)), "{control1:?}");
    assert!(close(control2, (200.0, 100.0)), "{control2:?}");
}

#[test]
fn a_moved_vertex_takes_its_handles_with_it() {
    let mut path = preset("ellipse").unwrap().edit_path(200.0, 100.0, &none());
    let before = path.nodes()[1];
    path.move_node(node(0, 0, 1), (110.0, -20.0)).unwrap();
    let after = path.nodes()[1];
    assert!(close(after.point, (110.0, -20.0)));
    let moved = |p: Option<(f64, f64)>| p.map(|(x, y)| (x + 10.0, y - 20.0));
    assert!(close(after.before.unwrap(), moved(before.before).unwrap()));
    assert!(close(after.after.unwrap(), moved(before.after).unwrap()));
    // The start of a closed contour is also the end of its last segment.
    path.move_node(node(0, 0, 0), (-5.0, 50.0)).unwrap();
    let c = &path.parts[0].contours[0];
    assert!(close(c.segments.last().unwrap().end(), (-5.0, 50.0)));
}

#[test]
fn a_handle_moves_its_opposite_as_the_vertex_kind_says() {
    let base = preset("ellipse").unwrap().edit_path(200.0, 200.0, &none());
    let top = node(0, 0, 1);
    let at = base.nodes()[1].point;

    let mut smooth = base.clone();
    smooth
        .move_handle(top, HandleSide::After, (at.0 + 30.0, at.1 + 40.0))
        .unwrap();
    let n = smooth.nodes()[1];
    assert!(
        close(n.before.unwrap(), (at.0 - 30.0, at.1 - 40.0)),
        "{n:?}"
    );

    let mut straight = base.clone();
    straight.set_kind(top, NodeKind::Straight).unwrap();
    let other = base.nodes()[1].before.unwrap();
    let other_len = libm::hypot(other.0 - at.0, other.1 - at.1);
    straight
        .move_handle(top, HandleSide::After, (at.0, at.1 + 10.0))
        .unwrap();
    let n = straight.nodes()[1];
    assert!(close(n.before.unwrap(), (at.0, at.1 - other_len)), "{n:?}");

    let mut corner = base.clone();
    corner.set_kind(top, NodeKind::Corner).unwrap();
    corner
        .move_handle(top, HandleSide::After, (at.0 + 30.0, at.1 + 40.0))
        .unwrap();
    assert_eq!(corner.nodes()[1].before, base.nodes()[1].before);
}

/// A quarter of an ellipse of 4 × 3 in, its vertices from the left one clockwise, with what is done
/// to the segment from the top to the right one; the segments the path is left with, in EMU.
fn quarter(edit: impl Fn(&mut EditPath, SegmentRef)) -> (Contour, [(f64, f64); 4]) {
    let (w, h) = (3_657_600.0, 2_743_200.0);
    let mut path = preset("ellipse").unwrap().edit_path(w, h, &none());
    let sides = [(0.0, h / 2.0), (w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h)];
    let r = SegmentRef {
        part: 0,
        contour: 0,
        segment: 1,
    };
    edit(&mut path, r);
    (path.parts[0].contours[0].clone(), sides)
}

/// A sixth of the way from `a` to `b`, as a distance on each axis.
fn sixth(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    ((b.0 - a.0) / 6.0, (b.1 - a.1) / 6.0)
}

fn moved(p: (f64, f64), by: (f64, f64), times: f64) -> (f64, f64) {
    (p.0 + by.0 * times, p.1 + by.1 * times)
}

#[test]
fn a_vertex_added_on_a_curve_bends_it_anew() {
    let (c, [left, top, right, bottom]) = quarter(|path, r| {
        let added = path.insert_node(r, 0.5).unwrap();
        assert_eq!(added, node(0, 0, 2));
        assert_eq!(path.nodes()[2].kind, NodeKind::Smooth);
    });
    let (untouched, _) = quarter(|_, _| ());
    let place = c.node(2).unwrap();
    let handle = |i, side| c.handle(i, side).unwrap();
    let was = |i, side| untouched.handle(i, side).unwrap();
    assert!(close(place, untouched.segments[1].point_at(top, 0.5)));
    // Each bends along the line between the vertices beside it; the one before the added vertex on
    // the side of the added one alone.
    let (at_top, at_place, at_right) =
        (sixth(left, place), sixth(top, right), sixth(place, bottom));
    for (i, side, wants) in [
        (1, HandleSide::Before, was(1, HandleSide::Before)),
        (1, HandleSide::After, moved(top, at_top, 1.0)),
        (2, HandleSide::Before, moved(place, at_place, -1.0)),
        (2, HandleSide::After, moved(place, at_place, 1.0)),
        (3, HandleSide::Before, moved(right, at_right, -1.0)),
        (3, HandleSide::After, moved(right, at_right, 1.0)),
        (4, HandleSide::Before, was(3, HandleSide::Before)),
    ] {
        assert!(
            close(handle(i, side), wants),
            "{i} {side:?}: {:?} for {wants:?}",
            handle(i, side)
        );
    }
}

#[test]
fn a_curve_dragged_bends_about_the_vertex_it_gains() {
    let by = (444_000.0, -310_000.0);
    let (c, [left, top, right, bottom]) = quarter(|path, r| {
        assert_eq!(path.pull_segment(r, 0.5, by), Ok(node(0, 0, 2)));
    });
    let (untouched, _) = quarter(|_, _| ());
    let pressed = untouched.segments[1].point_at(top, 0.5);
    let place = moved(pressed, by, 1.0);
    assert!(close(c.node(2).unwrap(), place));
    // The vertex after it bends as it did for the place that was pressed.
    let (at_top, at_place, at_right) = (
        sixth(left, place),
        sixth(top, right),
        sixth(pressed, bottom),
    );
    for (i, at, along) in [(1, top, at_top), (2, place, at_place), (3, right, at_right)] {
        for (side, times) in [(HandleSide::Before, -1.0), (HandleSide::After, 1.0)] {
            let (is, wants) = (c.handle(i, side).unwrap(), moved(at, along, times));
            assert!(close(is, wants), "{i} {side:?}: {is:?} for {wants:?}");
        }
    }
}

#[test]
fn a_curve_taken_out_opens_the_contour_and_leaves_the_last_curve_its_controls() {
    let (c, [_, top, right, _]) = quarter(|path, r| path.delete_segment(r).unwrap());
    let (untouched, _) = quarter(|_, _| ());
    assert_eq!((c.closed, c.segments.len()), (false, 3));
    assert!(close(c.start, right), "{:?} for {right:?}", c.start);
    let (Segment::Curve { control2, end, .. }, Segment::Curve { control2: was, .. }) =
        (c.segments[2], untouched.segments[0])
    else {
        panic!("{c:?}");
    };
    assert!(close(end, (top.0 + 91_440.0, top.1 + 91_440.0)));
    assert!(close(control2, was));
}

#[test]
fn a_deleted_vertex_joins_its_segments() {
    let mut path = preset("rect").unwrap().edit_path(100.0, 100.0, &none());
    path.delete_node(node(0, 0, 2)).unwrap();
    let points: Vec<(f64, f64)> = path.nodes().iter().map(|n| n.point).collect();
    assert_eq!(points, vec![(0.0, 0.0), (100.0, 0.0), (0.0, 100.0)]);
    // The start of a closed contour: the contour starts at the vertex after it and stays
    // closed.
    let mut path = preset("rect").unwrap().edit_path(100.0, 100.0, &none());
    path.delete_node(node(0, 0, 0)).unwrap();
    let c = &path.parts[0].contours[0];
    assert!(c.closed);
    assert_eq!(c.start, (100.0, 0.0));
    let points: Vec<(f64, f64)> = path.nodes().iter().map(|n| n.point).collect();
    assert_eq!(points, vec![(100.0, 0.0), (100.0, 100.0), (0.0, 100.0)]);
    assert_eq!(c.segments.last().unwrap().end(), c.start);
    path.delete_node(node(0, 0, 0)).unwrap();
    assert_eq!(path.delete_node(node(0, 0, 0)), Err(EditError::TooFewNodes));
}

#[test]
fn a_corner_made_smooth_turns_its_handles_onto_one_line() {
    let mut path = preset("rect").unwrap().edit_path(120.0, 60.0, &none());
    path.set_kind(node(0, 0, 1), NodeKind::Smooth).unwrap();
    let n = path.nodes()[1];
    let (b, a) = (n.before.unwrap(), n.after.unwrap());
    let (u, v) = (
        (b.0 - n.point.0, b.1 - n.point.1),
        (a.0 - n.point.0, a.1 - n.point.1),
    );
    assert!((u.0 * v.1 - u.1 * v.0).abs() < 1e-6, "{u:?} {v:?}");
    assert!((libm::hypot(u.0, u.1) - libm::hypot(v.0, v.1)).abs() < 1e-6);
    assert!(u.0 * v.0 + u.1 * v.1 < 0.0);
    assert_eq!(n.kind, NodeKind::Smooth);
}

/// The rectangle 4 by 3 in at (3, 2) in and what each row of the point menus wrote of it in
/// PowerPoint 16.114, in inches (`testing/powerpoint-probes/shape-editing`).
#[test]
fn the_rows_write_a_rectangle_as_powerpoint_does() {
    const INCH: f64 = 914_400.0;
    let rect = preset("rect")
        .unwrap()
        .edit_path(4.0 * INCH, 3.0 * INCH, &none());
    let segment = |segment: usize| SegmentRef {
        part: 0,
        contour: 0,
        segment,
    };
    let curve = |control1, control2, end| Segment::Curve {
        control1,
        control2,
        end,
    };
    let line = |end| Segment::Line { end };
    let top = curve((2.0 / 3.0, -0.5), (10.0 / 3.0, -0.5), (4.0, 0.0));
    let (right, bottom) = (line((4.0, 3.0)), line((0.0, 3.0)));
    let left = curve((-2.0 / 3.0, 2.5), (-2.0 / 3.0, 0.5), (0.0, 0.0));
    let opened = curve((0.0, 2.0), (0.1, 0.1), (0.1, 0.1));
    let pulled = curve((2.0 / 3.0, 0.0), (4.0 / 3.0, -0.5), (2.0, -0.5));

    type Row = Box<dyn Fn(&mut EditPath)>;
    let rows: [(Row, (f64, f64), Vec<Segment>); 6] = [
        (
            Box::new(move |p| p.set_segment(segment(0), SegmentKind::Curved).unwrap()),
            (0.0, 0.0),
            vec![top, right, bottom, line((0.0, 0.0))],
        ),
        (
            Box::new(|p| p.set_kind(node(0, 0, 0), NodeKind::Smooth).unwrap()),
            (0.0, 0.0),
            vec![top, right, bottom, left],
        ),
        (
            Box::new(|p| p.set_kind(node(0, 0, 0), NodeKind::Straight).unwrap()),
            (0.0, 0.0),
            vec![line((4.0, 0.0)), right, bottom, line((0.0, 0.0))],
        ),
        (
            Box::new(|p| p.open_at(node(0, 0, 0)).unwrap()),
            (0.0, 0.0),
            vec![line((4.0, 0.0)), right, bottom, opened],
        ),
        (
            Box::new(move |p| p.delete_segment(segment(0)).unwrap()),
            (4.0, 0.0),
            vec![right, bottom, opened],
        ),
        (
            Box::new(move |p| {
                p.pull_segment(segment(0), 0.5, (0.0, -0.5 * INCH)).unwrap();
            }),
            (0.0, 0.0),
            vec![pulled, line((4.0, 0.0)), right, bottom, line((0.0, 0.0))],
        ),
    ];
    let points = |s: &Segment| match *s {
        Segment::Line { end } => vec![end],
        Segment::Curve {
            control1,
            control2,
            end,
        } => vec![control1, control2, end],
    };
    for (i, (row, start, wants)) in rows.iter().enumerate() {
        let mut path = rect.clone();
        row(&mut path);
        let c = &path.parts[0].contours[0];
        let inches = |p: (f64, f64)| (p.0 / INCH, p.1 / INCH);
        assert!(close(inches(c.start), *start), "row {i}: {:?}", c.start);
        assert_eq!(c.kinds.len(), c.node_count(), "row {i}");
        assert_eq!(c.segments.len(), wants.len(), "row {i}");
        for (is, want) in c.segments.iter().zip(wants) {
            let (is, want) = (points(is), points(want));
            assert_eq!(is.len(), want.len(), "row {i}");
            assert!(
                is.iter().zip(&want).all(|(a, b)| close(inches(*a), *b)),
                "row {i}: {is:?} for {want:?}"
            );
        }
    }
}

#[test]
fn a_segment_turns_between_straight_and_curved() {
    let mut path = preset("rect").unwrap().edit_path(90.0, 90.0, &none());
    let r = SegmentRef {
        part: 0,
        contour: 0,
        segment: 0,
    };
    path.set_segment(r, SegmentKind::Curved).unwrap();
    assert_eq!(
        path.parts[0].contours[0].segments[0],
        Segment::Curve {
            control1: (15.0, -15.0),
            control2: (75.0, -15.0),
            end: (90.0, 0.0)
        }
    );
    path.set_segment(r, SegmentKind::Straight).unwrap();
    assert_eq!(
        path.parts[0].contours[0].segments[0],
        Segment::Line { end: (90.0, 0.0) }
    );
}

#[test]
fn a_contour_opens_at_a_vertex_and_closes_again() {
    let mut path = preset("rect").unwrap().edit_path(100.0, 100.0, &none());
    path.open_at(node(0, 0, 2)).unwrap();
    let c = &path.parts[0].contours[0];
    assert!(!c.closed);
    assert_eq!(c.start, (100.0, 100.0));
    // The two ends stand a tenth of an inch apart on each axis.
    let last = c.segments.last().unwrap().end();
    assert_eq!(last, (100.0 + 91_440.0, 100.0 + 91_440.0));
    assert_eq!(path.nodes().len(), 5);
    assert_eq!(path.open_at(node(0, 0, 0)), Err(EditError::AlreadyThere));
    path.close(0, 0).unwrap();
    assert!(path.parts[0].contours[0].closed);
    assert_eq!(path.nodes().len(), 5);
    // Ends put on one place close as one vertex.
    let mut path = preset("rect").unwrap().edit_path(100.0, 100.0, &none());
    path.open_at(node(0, 0, 2)).unwrap();
    path.move_node(node(0, 0, 4), (100.0, 100.0)).unwrap();
    path.close(0, 0).unwrap();
    assert_eq!(path.nodes().len(), 4);
}

#[test]
fn a_segment_goes_from_a_closed_contour_alone() {
    let mut path = preset("rect").unwrap().edit_path(100.0, 60.0, &none());
    let segment = |segment: usize| SegmentRef {
        part: 0,
        contour: 0,
        segment,
    };
    assert_eq!(path.delete_segment(segment(4)), Err(EditError::NotFound));
    path.delete_segment(segment(3)).unwrap();
    let c = &path.parts[0].contours[0];
    assert_eq!((c.segments.len(), c.kinds.len(), c.closed), (3, 4, false));
    assert_eq!(c.start, (0.0, 0.0));
    // Open now, it keeps every segment it has.
    let open = path.clone();
    for s in 0..3 {
        assert_eq!(
            path.delete_segment(segment(s)),
            Err(EditError::AlreadyThere)
        );
    }
    assert_eq!(path, open);
}

#[test]
fn the_nearest_segment_is_found_within_the_tolerance() {
    let path = preset("rect").unwrap().edit_path(100.0, 100.0, &none());
    let (r, t, d) = path.nearest_segment((40.0, 3.0), 5.0).unwrap();
    assert_eq!(r.segment, 0);
    assert!((t - 0.4).abs() < 1e-9 && (d - 3.0).abs() < 1e-9);
    assert!(path.nearest_segment((50.0, 50.0), 5.0).is_none());
}

#[test]
fn an_edited_path_is_written_back_as_powerpoint_writes_a_path_shape() {
    let mut path = preset("ellipse")
        .unwrap()
        .edit_path(1_000_000.0, 500_000.0, &none());
    path.move_node(node(0, 0, 1), (500_000.4, -100_000.6))
        .unwrap();
    let written = path.to_custom_geometry();
    let xml = write_fragment(&written, "a:custGeom");
    assert!(xml.contains(r#"<a:path w="1000000" h="500000">"#), "{xml}");
    assert!(xml.contains(r#"<a:pt x="500000" y="-100001"/>"#), "{xml}");
    // A guide pair and a connection site at every point a command ends on: the move and the
    // four curve ends.
    assert!(
        xml.contains(r#"<a:gd name="csX1" fmla="*/ 500000 w 1000000"/>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<a:gd name="csY1" fmla="*/ -100001 h 500000"/>"#),
        "{xml}"
    );
    assert_eq!(xml.matches("<a:cxn ang=\"0\">").count(), 5, "{xml}");
    assert!(
        xml.contains(r#"<a:cxn ang="0"><a:pos x="csX4" y="csY4"/></a:cxn>"#),
        "{xml}"
    );
    assert!(
        xml.contains("<a:avLst/>") && xml.contains("<a:ahLst/>"),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<a:rect l="l" t="t" r="r" b="b"/>"#),
        "{xml}"
    );
    assert_eq!(xml.matches("<a:cubicBezTo>").count(), 4, "{xml}");
    assert!(xml.contains("<a:close/>"), "{xml}");
    // Read back, it shows the same vertices, in whole units, and its sites stand on them.
    let def = custom(&read_part::<a::CustomGeometry2D>(xml.as_bytes()).unwrap());
    let back = def.edit_path(1_000_000.0, 500_000.0, &none());
    let rounded: Vec<(f64, f64)> = path
        .nodes()
        .iter()
        .map(|n| (n.point.0.round(), n.point.1.round()))
        .collect();
    let read: Vec<(f64, f64)> = back.nodes().iter().map(|n| n.point).collect();
    assert_eq!(rounded, read);
    let sites = def.connection_sites(1_000_000.0, 500_000.0, &none());
    assert_eq!((sites[1].x, sites[1].y), (500_000.0, -100_001.0));
}

#[test]
fn a_custom_geometrys_vertex_on_its_bounds_shows_as_a_corner() {
    // PowerPoint 16.114's kinds for two custom geometries (`shape-editing`, vertex kinds).
    let g = custom_xml(
        r#"<a:path w="300" h="200"><a:moveTo><a:pt x="0" y="200"/></a:moveTo><a:cubicBezTo><a:pt x="0" y="140"/><a:pt x="40" y="40"/><a:pt x="100" y="40"/></a:cubicBezTo><a:cubicBezTo><a:pt x="130" y="40"/><a:pt x="160" y="0"/><a:pt x="200" y="0"/></a:cubicBezTo><a:cubicBezTo><a:pt x="240" y="0"/><a:pt x="300" y="60"/><a:pt x="300" y="100"/></a:cubicBezTo><a:cubicBezTo><a:pt x="340" y="100"/><a:pt x="300" y="200"/><a:pt x="300" y="200"/></a:cubicBezTo><a:close/></a:path>"#,
    );
    let kinds: Vec<NodeKind> = custom(&g)
        .edit_path(300.0, 200.0, &none())
        .nodes()
        .iter()
        .map(|n| n.kind)
        .collect();
    assert_eq!(
        &kinds[1..4],
        &[NodeKind::Straight, NodeKind::Corner, NodeKind::Corner]
    );
    let g = custom_xml(
        r#"<a:path w="600" h="200"><a:moveTo><a:pt x="0" y="200"/></a:moveTo><a:cubicBezTo><a:pt x="0" y="100"/><a:pt x="50" y="100"/><a:pt x="100" y="100"/></a:cubicBezTo><a:cubicBezTo><a:pt x="150" y="100"/><a:pt x="200" y="50"/><a:pt x="250" y="50"/></a:cubicBezTo><a:cubicBezTo><a:pt x="330" y="50"/><a:pt x="370" y="70"/><a:pt x="400" y="100"/></a:cubicBezTo><a:cubicBezTo><a:pt x="430" y="130"/><a:pt x="600" y="200"/><a:pt x="600" y="200"/></a:cubicBezTo><a:close/></a:path>"#,
    );
    let kinds: Vec<NodeKind> = custom(&g)
        .edit_path(600.0, 200.0, &none())
        .nodes()
        .iter()
        .map(|n| n.kind)
        .collect();
    assert_eq!(
        &kinds[1..4],
        &[NodeKind::Smooth, NodeKind::Corner, NodeKind::Smooth]
    );
}

#[test]
fn a_dragged_vertex_between_an_arc_and_an_edge_bends_the_edge() {
    // PowerPoint 16.114 drew a rounded rectangle's top edge as a curve once the vertex between
    // it and the corner's arc was dragged up; a rectangle's edges stayed straight.
    let (w, h) = (3_657_600.0, 2_743_200.0);
    let mut rounded = preset("roundRect").unwrap().edit_path(w, h, &none());
    let at = rounded
        .nodes()
        .into_iter()
        .find(|n| n.point.1.abs() < 1e-6 && n.point.0 < w / 2.0)
        .unwrap();
    let (x0, dy) = (at.point.0, -446_567.0);
    rounded.move_node(at.at, (x0, dy)).unwrap();
    let c = &rounded.parts[0].contours[0];
    let leaving = c.segments[at.at.node];
    let Segment::Curve {
        control1,
        control2,
        end,
    } = leaving
    else {
        panic!("the top edge stays straight: {leaving:?}");
    };
    let third = (w - 2.0 * x0) / 3.0;
    assert!(close(control1, (x0 + third, dy)), "{control1:?}");
    assert!(close(control2, (x0 + 2.0 * third, 0.0)), "{control2:?}");
    assert!(close(end, (w - x0, 0.0)), "{end:?}");
    let mut rect = preset("rect").unwrap().edit_path(100.0, 100.0, &none());
    rect.move_node(node(0, 0, 0), (-10.0, -10.0)).unwrap();
    assert!(
        rect.parts[0].contours[0]
            .segments
            .iter()
            .all(|s| matches!(s, Segment::Line { .. }))
    );
}

#[test]
fn an_edited_path_is_refitted_to_the_box_bounding_its_curves() {
    let mut path = preset("rect").unwrap().edit_path(100.0, 100.0, &none());
    path.move_node(node(0, 0, 0), (-50.0, -50.0)).unwrap();
    let ((x, y), fitted) = path.refit().unwrap();
    assert_eq!(
        (x, y, fitted.width, fitted.height),
        (-50.0, -50.0, 150.0, 150.0)
    );
    assert_eq!(fitted.parts[0].contours[0].start, (0.0, 0.0));
    assert_eq!(
        fitted.nodes().iter().map(|n| n.kind).collect::<Vec<_>>(),
        path.nodes().iter().map(|n| n.kind).collect::<Vec<_>>()
    );
}

#[test]
fn an_edited_path_is_written_in_the_authored_form() {
    let path = preset("triangle").unwrap().edit_path(100.0, 80.0, &none());
    let authored = path.to_authored();
    assert_eq!(authored.len(), 1);
    assert_eq!((authored[0].width, authored[0].height), (100, 80));
    assert_eq!(authored[0].d, "M 0 80 L 50 0 L 100 80 L 0 80 Z");
    assert_eq!(authored[0].fill, PathFill::Norm);
}

fn square(x: f64, y: f64, s: f64) -> Vec<Contour> {
    preset("rect")
        .unwrap()
        .edit_path(s, s, &none())
        .filled_contours([1.0, 0.0, 0.0, 1.0, x, y])
}

#[test]
fn two_overlapping_squares_merge_five_ways() {
    let (a, b) = (square(0.0, 0.0, 2.0), square(1.0, 1.0, 2.0));
    let shapes = [a, b];
    let one = |op| {
        let out = merge(&shapes, op).unwrap();
        assert_eq!(out.len(), 1, "{op:?}: {out:?}");
        out.into_iter().next().unwrap()
    };
    let union = one(MergeOp::Union);
    assert!((area(&union.path) - 7.0).abs() < 1e-6);
    assert_eq!(
        (union.x, union.y, union.path.width, union.path.height),
        (0.0, 0.0, 3.0, 3.0)
    );
    let inter = one(MergeOp::Intersect);
    assert!((area(&inter.path) - 1.0).abs() < 1e-6);
    assert_eq!(
        (inter.x, inter.y, inter.path.width, inter.path.height),
        (1.0, 1.0, 1.0, 1.0)
    );
    let sub = one(MergeOp::Subtract);
    assert!((area(&sub.path) - 3.0).abs() < 1e-6);
    assert_eq!((sub.path.width, sub.path.height), (2.0, 2.0));
    let comb = one(MergeOp::Combine);
    assert!(
        (area(&comb.path) - 6.0).abs() < 1e-6,
        "{}",
        area(&comb.path)
    );
    let frags = merge(&shapes, MergeOp::Fragment).unwrap();
    let covers: Vec<Vec<usize>> = frags.iter().map(|f| f.covered_by.clone()).collect();
    assert_eq!(covers, vec![vec![0, 1], vec![0], vec![1]]);
    let areas: Vec<f64> = frags.iter().map(|f| area(&f.path)).collect();
    for (got, want) in areas.iter().zip([1.0, 3.0, 3.0]) {
        assert!((got - want).abs() < 1e-6, "{areas:?}");
    }
}

#[test]
fn a_union_is_framed_where_powerpoint_frames_it() {
    // The rectangle (2, 2, 3, 2.5) in and the ellipse (4, 3, 3, 2.5) in: PowerPoint 16.114's union
    // stands at (1828800, 1828800), 4572000 by 3200400, and its intersection at (3657600,
    // 2809632), 914400 by 1305168 (`shape-editing`, merge).
    let inch = 914_400.0;
    let rect = preset("rect")
        .unwrap()
        .edit_path(3.0 * inch, 2.5 * inch, &none())
        .filled_contours([1.0, 0.0, 0.0, 1.0, 2.0 * inch, 2.0 * inch]);
    let ellipse = preset("ellipse")
        .unwrap()
        .edit_path(3.0 * inch, 2.5 * inch, &none())
        .filled_contours([1.0, 0.0, 0.0, 1.0, 4.0 * inch, 3.0 * inch]);
    let shapes = [rect, ellipse];
    let union = &merge(&shapes, MergeOp::Union).unwrap()[0];
    let frame = |m: &Merged| {
        (
            m.x.round(),
            m.y.round(),
            m.path.width.round(),
            m.path.height.round(),
        )
    };
    assert_eq!(
        frame(union),
        (1_828_800.0, 1_828_800.0, 4_572_000.0, 3_200_400.0)
    );
    let inter = &merge(&shapes, MergeOp::Intersect).unwrap()[0];
    let (x, y, w, h) = frame(inter);
    assert_eq!((x, w), (3_657_600.0, 914_400.0));
    // PowerPoint's own intersection points stand a few hundred EMU off the exact ones.
    assert!(
        (y - 2_809_632.0).abs() < 2_000.0 && (h - 1_305_168.0).abs() < 2_000.0,
        "{y} {h}"
    );
}

#[test]
fn a_merge_keeps_a_circle_curved() {
    let circle = preset("ellipse")
        .unwrap()
        .edit_path(2.0, 2.0, &none())
        .filled_contours([1.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
    let shapes = [square(0.0, 0.0, 2.0), circle];
    let out = merge(&shapes, MergeOp::Union).unwrap();
    let curved = out[0].path.parts[0]
        .contours
        .iter()
        .flat_map(|c| &c.segments)
        .any(|s| matches!(s, Segment::Curve { .. }));
    assert!(curved, "{out:?}");
    // Square (4) plus the half circle outside it (pi / 2).
    assert!(
        (area(&out[0].path) - (4.0 + std::f64::consts::FRAC_PI_2)).abs() < 1e-3,
        "{}",
        area(&out[0].path)
    );
}

#[test]
fn a_turned_shape_merges_where_it_is_drawn() {
    // A square turned 45 degrees about its centre (1, 1) against an upright one: their
    // intersection is the regular octagon whose sides lie 1 from the centre.
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let turned = preset("rect")
        .unwrap()
        .edit_path(2.0, 2.0, &none())
        .filled_contours([s, s, -s, s, 1.0, 1.0 - 2.0 * s]);
    let shapes = [square(0.0, 0.0, 2.0), turned];
    let out = merge(&shapes, MergeOp::Intersect).unwrap();
    assert_eq!(out.len(), 1);
    let octagon = 8.0 * (std::f64::consts::SQRT_2 - 1.0);
    assert!(
        (area(&out[0].path) - octagon).abs() < 1e-6,
        "{}",
        area(&out[0].path)
    );
}

#[test]
fn shapes_apart_have_no_intersection() {
    let shapes = [square(0.0, 0.0, 1.0), square(5.0, 5.0, 1.0)];
    assert!(merge(&shapes, MergeOp::Intersect).unwrap().is_empty());
    assert_eq!(merge(&shapes, MergeOp::Union).unwrap().len(), 1);
    assert!(merge(&shapes[..1], MergeOp::Union).is_err());
}

#[test]
fn a_polygon_is_framed_by_its_points() {
    let ((x, y), path) = polygon(&[(10.0, 10.0), (30.0, 10.0), (20.0, 40.0)], true).unwrap();
    assert_eq!((x, y, path.width, path.height), (10.0, 10.0, 20.0, 30.0));
    let c = &path.parts[0].contours[0];
    assert_eq!(c.start, (0.0, 0.0));
    assert!(
        c.closed && c.segments.len() == 3 && c.segments[2].end() == c.start,
        "{c:?}"
    );
    assert!(path.nodes().iter().all(|n| n.kind == NodeKind::Corner));
    let ((_, _), open) = polygon(&[(0.0, 0.0), (5.0, 5.0)], false).unwrap();
    assert_eq!(open.parts[0].fill, PathFill::None);
    assert!(polygon(&[(1.0, 1.0), (1.0, 1.0)], false).is_none());
}

/// A rule of `tolerance` and `straight` pixels for samples already in pixels, every sample kept,
/// corners cut past 45 degrees.
fn screen_rule(tolerance: f64, straight: f64) -> ScribbleRule {
    ScribbleRule {
        pixel: 1.0,
        spacing: 0.0,
        tolerance,
        straight,
        corner: std::f64::consts::FRAC_PI_4,
    }
}

#[test]
fn a_scribble_is_fitted_within_its_tolerance() {
    // Samples along a half circle of radius 100.
    let samples: Vec<(f64, f64)> = (0..=60)
        .map(|i| {
            let t = std::f64::consts::PI * f64::from(i) / 60.0;
            (100.0 - 100.0 * libm::cos(t), 100.0 - 100.0 * libm::sin(t))
        })
        .collect();
    let rule = screen_rule(1.0, 0.25);
    let ((x, y), path) = scribble(&samples, &rule, false).unwrap();
    let segments = &path.parts[0].contours[0].segments;
    assert!(segments.len() <= 6, "{} segments", segments.len());
    // The samples are taken on whole pixels first, half a pixel off each way at most.
    for s in &samples {
        let (_, _, near) = path
            .nearest_segment((s.0 - x, s.1 - y), 10.0)
            .expect("a segment near");
        assert!(near < rule.tolerance + 0.71, "sample {s:?} is {near} off");
    }
}

#[test]
fn a_scribbles_straight_stretch_is_a_line() {
    let samples: Vec<(f64, f64)> = (0..=20)
        .map(|i| (f64::from(i) * 5.0, f64::from(i) * 2.0))
        .collect();
    let (_, path) = scribble(&samples, &screen_rule(1.0, 0.25), false).unwrap();
    assert_eq!(
        path.parts[0].contours[0].segments,
        vec![Segment::Line { end: (100.0, 40.0) }]
    );
}

#[test]
fn a_curve_bends_at_each_point_along_the_line_between_its_neighbours() {
    let points = [(0.0, 60.0), (60.0, 0.0), (120.0, 60.0), (60.0, 120.0)];
    let (at, path) = curve(&points, true).unwrap();
    let contour = &path.parts[0].contours[0];
    assert!(contour.closed);
    assert_eq!(contour.segments.len(), 4);
    // At every point the controls stand a sixth of its neighbours' line, 120 long, to each side:
    // level at the top and the bottom, upright at the two sides.
    let corner = |p: (f64, f64)| (p.0 - at.0, p.1 - at.1);
    let controls = |i: usize| match contour.segments[i] {
        Segment::Curve {
            control1, control2, ..
        } => (control1, control2),
        Segment::Line { .. } => panic!("{contour:?}"),
    };
    assert!(close(controls(0).1, corner((40.0, 0.0))), "{contour:?}");
    assert!(close(controls(1).0, corner((80.0, 0.0))), "{contour:?}");
    assert!(close(controls(1).1, corner((120.0, 40.0))), "{contour:?}");
    assert!(close(controls(3).1, corner((0.0, 80.0))), "{contour:?}");
    assert!(close(controls(0).0, corner((0.0, 40.0))), "{contour:?}");
    assert!(curve(&[(1.0, 1.0), (1.0, 1.0)], false).is_none());
}

#[test]
fn a_freeform_joins_clicks_with_lines_and_simplifies_its_drags_alone() {
    let along: Vec<(f64, f64)> = (0..=40)
        .map(|i| {
            let t = f64::from(i) / 40.0 * std::f64::consts::PI;
            (200.0 - 100.0 * libm::cos(t), 100.0 - 100.0 * libm::sin(t))
        })
        .collect();
    let strokes = [
        Stroke::To((100.0, 100.0)),
        Stroke::Along(along),
        Stroke::To((400.0, 100.0)),
    ];
    let rule = screen_rule(1.0, 0.25);
    let ((x, y), path) = freeform((0.0, 100.0), &strokes, &rule, false).unwrap();
    assert!((x - 0.0).abs() < 1e-6 && y.abs() < 1.5, "{x} {y}");
    let contour = &path.parts[0].contours[0];
    let line = |s: &Segment| matches!(s, Segment::Line { .. });
    let last = contour.segments.len() - 1;
    assert!(line(&contour.segments[0]) && line(&contour.segments[last]));
    assert!(!contour.segments[1..last].iter().any(line), "{contour:?}");
    assert!(last > 1 && last < 20, "{last} segments");
    // Closed, a line leads back to the first point.
    let (_, path) = freeform((0.0, 100.0), &strokes, &rule, true).unwrap();
    let contour = &path.parts[0].contours[0];
    assert!(contour.closed);
    assert!(close(contour.segments[last + 1].end(), contour.start));
}

/// The scribble of the PowerPoint reading (`shape-editing`, freeform speeds and zooms) in EMU:
/// a half circle of radius 1.5 in about (5, 4.5) in, a straight run down to the right, a right
/// angle and a straight run up to the right.
fn reading_scribble() -> Vec<(f64, f64)> {
    let mut pts: Vec<(f64, f64)> = (0..=90)
        .map(|i| {
            let a = 2.0 * f64::from(i) * std::f64::consts::PI / 180.0;
            (5.0 - 1.5 * libm::cos(a), 4.5 - 1.5 * libm::sin(a))
        })
        .collect();
    pts.extend((1..=20).map(|i| (6.5 + 0.05 * f64::from(i), 4.5 + 0.05 * f64::from(i))));
    pts.extend((1..=20).map(|i| (7.5 + 0.05 * f64::from(i), 5.5 - 0.05 * f64::from(i))));
    pts.into_iter()
        .map(|(x, y)| (x * 914_400.0, y * 914_400.0))
        .collect()
}

#[test]
fn a_scribble_keeps_as_many_vertices_as_powerpoint_at_two_zooms() {
    // PowerPoint 16.114 wrote this scribble with 77 vertices drawn at 86 screen points to the
    // inch and 42 at 43 (the same at 15 and 40 ms between pointer moves), on a display of two
    // pixels to the screen point.
    for (ppi, powerpoint) in [(86.0215, 77.0), (43.0108, 42.0)] {
        let rule = ScribbleRule::powerpoint(914_400.0 / (2.0 * ppi));
        let (_, path) = scribble(&reading_scribble(), &rule, false).unwrap();
        let vertices = path.nodes().len() as f64;
        assert!(
            (vertices - powerpoint).abs() <= 1.0,
            "{ppi} points to the inch: {vertices} vertices"
        );
    }
}

#[test]
fn a_scribble_keeps_a_right_angle_as_a_corner() {
    // PowerPoint 16.114 turned 84 degrees at the scribble's right angle (7.5, 5.5) in, drawn at 86
    // screen points to the inch.
    let rule = ScribbleRule::powerpoint(914_400.0 / (2.0 * 86.0215));
    let ((x, y), path) = scribble(&reading_scribble(), &rule, false).unwrap();
    let c = &path.parts[0].contours[0];
    let near = |p: (f64, f64)| {
        (p.0 + x - 7.5 * 914_400.0).abs() < 20_000.0 && (p.1 + y - 5.5 * 914_400.0).abs() < 20_000.0
    };
    let k = c
        .segments
        .iter()
        .position(|s| near(s.end()))
        .expect("a vertex at the right angle");
    let v = c.segments[k].end();
    let before = match c.segments[k] {
        Segment::Curve { control2, .. } => control2,
        Segment::Line { .. } => c
            .segments
            .get(k.wrapping_sub(1))
            .map_or(c.start, Segment::end),
    };
    let after = match c.segments[k + 1] {
        Segment::Curve { control1, .. } => control1,
        Segment::Line { end } => end,
    };
    let (u, w) = (
        (v.0 - before.0, v.1 - before.1),
        (after.0 - v.0, after.1 - v.1),
    );
    let turn = libm::atan2(u.0 * w.1 - u.1 * w.0, u.0 * w.0 + u.1 * w.1).abs() * 180.0
        / std::f64::consts::PI;
    assert!(
        turn > 75.0,
        "the path turns {turn} degrees at the right angle"
    );
}

#[test]
fn a_scribble_keeps_a_cusp_as_a_corner() {
    // Two quarter circles meeting at a cusp at (100, 100): the left one arrives going down, the
    // right one leaves going up.
    let quarter = |i: i32| libm::sin(std::f64::consts::FRAC_PI_2 * f64::from(i) / 20.0);
    let quarter_c = |i: i32| libm::cos(std::f64::consts::FRAC_PI_2 * f64::from(i) / 20.0);
    let mut samples: Vec<(f64, f64)> = (0..=20)
        .map(|i| (100.0 * quarter(i), 100.0 - 100.0 * quarter_c(i)))
        .collect();
    samples.extend(
        (1..=20)
            .rev()
            .map(|i| (200.0 - 100.0 * quarter(i), 100.0 - 100.0 * quarter_c(i)))
            .skip(1),
    );
    samples.push((200.0, 0.0));
    let (_, path) = scribble(&samples, &screen_rule(1.0, 0.25), false).unwrap();
    let nodes = path.nodes();
    let peak = nodes
        .iter()
        .find(|n| close(n.point, (100.0, 100.0)))
        .expect("a vertex at the turn");
    assert_eq!(peak.kind, NodeKind::Corner);
}

/// Every coordinate of `merged` as its exact bits, frame first, in path order.
fn merged_bits(out: &[Merged]) -> Vec<u64> {
    let mut bits = Vec::new();
    for m in out {
        bits.extend([m.x, m.y, m.path.width, m.path.height].map(f64::to_bits));
        for c in m.path.parts.iter().flat_map(|p| &p.contours) {
            bits.extend([c.start.0, c.start.1].map(f64::to_bits));
            for s in &c.segments {
                let pts: Vec<(f64, f64)> = match *s {
                    Segment::Line { end } => vec![end],
                    Segment::Curve {
                        control1,
                        control2,
                        end,
                    } => vec![control1, control2, end],
                };
                bits.extend(
                    pts.into_iter()
                        .flat_map(|(x, y)| [x.to_bits(), y.to_bits()]),
                );
            }
        }
    }
    bits
}

#[test]
fn merge_results_are_the_same_bits_on_every_target() {
    // The rectangle and the ellipse of the PowerPoint reading, and the rectangle against a
    // copy of itself turned 30 degrees: every merge's every coordinate, exactly. The merge runs
    // on +, -, *, / and square roots alone (linesweeper, polycool, the vendored kurbo), each
    // rounded exactly by IEEE 754, so these bits hold natively and in wasm32; the consistency
    // run's `edit-merge` stage checks the same on every platform.
    let inch = 914_400.0;
    let rect = preset("rect")
        .unwrap()
        .edit_path(3.0 * inch, 2.5 * inch, &none())
        .filled_contours([1.0, 0.0, 0.0, 1.0, 2.0 * inch, 2.0 * inch]);
    let ellipse = preset("ellipse")
        .unwrap()
        .edit_path(3.0 * inch, 2.5 * inch, &none())
        .filled_contours([1.0, 0.0, 0.0, 1.0, 4.0 * inch, 3.0 * inch]);
    let (s, c) = (0.5, libm::sqrt(3.0) / 2.0);
    let turned = preset("rect")
        .unwrap()
        .edit_path(3.0 * inch, 2.5 * inch, &none())
        .filled_contours([c, s, -s, c, 3.0 * inch, 1.5 * inch]);
    let mut bits = Vec::new();
    for shapes in [[rect.clone(), ellipse], [rect, turned]] {
        for op in [
            MergeOp::Union,
            MergeOp::Combine,
            MergeOp::Fragment,
            MergeOp::Intersect,
            MergeOp::Subtract,
        ] {
            bits.extend(merged_bits(&merge(&shapes, op).unwrap()));
        }
    }
    let digest = Sha256::digest(
        bits.iter()
            .flat_map(|b| b.to_le_bytes())
            .collect::<Vec<u8>>(),
    );
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        (bits.len(), hex.as_str()),
        (
            504,
            "981f9ee07bf020ac4dca8fa73fbd3f0bde2bbe2d386448367ab2d1dd4b5a5c6b"
        )
    );
}

/// The geometry every writer here makes is geometry PowerPoint draws: none puts a command after a
/// close that is not a move, or starts a path with anything but a move
/// (`testing/powerpoint-probes/path-validity`).
#[test]
fn what_the_writers_make_is_never_geometry_powerpoint_draws_as_nothing() {
    let drawn = |path: &EditPath| !custom(&path.to_custom_geometry()).draws_nothing();
    for closed in [false, true] {
        let triangle = [(0.0, 0.0), (100.0, 0.0), (50.0, 80.0)];
        let (_, polygon) = polygon(&triangle, closed).expect("a polygon");
        assert!(drawn(&polygon), "polygon, closed {closed}");
        let samples: Vec<(f64, f64)> = (0..40)
            .map(|i| (f64::from(i) * 3.0, f64::from(i % 5) * 4.0))
            .collect();
        let (_, scribbled) =
            scribble(&samples, &ScribbleRule::powerpoint(1.0), closed).expect("a scribble");
        assert!(drawn(&scribbled), "scribble, closed {closed}");
    }
    for name in [
        "rect",
        "ellipse",
        "donut",
        "frame",
        "star5",
        "noSmoking",
        "chartX",
    ] {
        let path = preset(name)
            .unwrap()
            .edit_path(1_000_000.0, 500_000.0, &none());
        assert!(drawn(&path), "{name}");
    }
}
