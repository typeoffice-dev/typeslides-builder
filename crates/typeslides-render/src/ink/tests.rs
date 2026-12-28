//! SlideGlance 1's ink tests, asserting items where it asserted SVG text,
//! and content parts drawn from slides written as XML.

use std::time::{Duration, Instant};

use typecore_draw::{Affine, PathEl, Rect};
use typecore_model::ink::{InkBrush, InkEffect};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::a;

use super::*;
use crate::slide::{RenderOptions, Rendered, render_slide};
use crate::test_support::Fixture;
use typecore_render::fill::tight_bounds;

fn trace(brush: InkBrush, points: &[(f64, f64, Option<f64>)]) -> InkTrace {
    InkTrace {
        brush,
        points: points
            .iter()
            .map(|&(x, y, pressure)| InkPoint { x, y, pressure })
            .collect(),
        at: None,
    }
}

fn pen(width_px: f64) -> InkBrush {
    InkBrush {
        width: width_px * EMU_PER_PX,
        height: width_px * EMU_PER_PX,
        ..InkBrush::default()
    }
}

fn strokes(
    traces: &[InkTrace],
    w: f64,
    h: f64,
    correction: f64,
) -> Result<Option<Vec<Item>>, DrawError> {
    let mut samples = SLIDE_INK_SAMPLES;
    strokes_within(traces, w, h, correction, &mut samples)
}

/// The traces drawn into a 200 by 100 px frame.
fn drawn(traces: Vec<InkTrace>, correction: f64) -> Vec<Item> {
    strokes(&traces, 200.0, 100.0, correction)
        .expect("valid")
        .expect("strokes")
}

fn path_of(item: &Item) -> &PathItem {
    match item {
        Item::Path(p) => p,
        other => panic!("not a path: {other:?}"),
    }
}

fn points_of(p: &PathItem) -> Vec<(f64, f64)> {
    p.path
        .elements()
        .iter()
        .filter_map(|e| match e {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => Some((p.x, p.y)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_points_box_is_stretched_onto_the_frame() {
    // Points from (1000, 500) to (3000, 900): onto 200 by 100 px.
    let t = trace(pen(4.0), &[(1000.0, 500.0, None), (3000.0, 900.0, None)]);
    let items = drawn(vec![t], 1.0);
    assert_eq!(points_of(path_of(&items[0])), [(0.0, 0.0), (200.0, 100.0)]);
}

/// A content part framed 200 by 100 px.
fn framed() -> p::ContentPart {
    p::ContentPart {
        xfrm: Some(Box::new(a::Transform2D {
            ext: Some(Box::new(a::PositiveSize2D {
                cx: Some(Emu(1_905_000)),
                cy: Some(Emu(952_500)),
                ..Default::default()
            })),
            ..Default::default()
        })),
        ..Default::default()
    }
}

#[test]
fn a_parts_stroke_drawn_whole_is_the_one_the_part_draws() {
    // The pen beside a highlighter is faded with it, and pressure narrows it.
    let highlighter = InkBrush {
        raster_op: InkRasterOp::MaskPen,
        ..pen(8.0)
    };
    let traces = vec![
        trace(
            pen(4.0),
            &[
                (0.0, 0.0, Some(0.2)),
                (500.0, 400.0, Some(0.9)),
                (1000.0, 800.0, Some(0.4)),
            ],
        ),
        trace(
            highlighter,
            &[(2000.0, 900.0, None), (4000.0, 1000.0, None)],
        ),
    ];
    let mut budget = InkBudget::FULL;
    let part = PartStrokes::new(&framed(), traces.clone(), &budget).expect("strokes");
    assert_eq!(part.points().collect::<Vec<_>>(), [3, 2]);
    let whole: Vec<Item> = (0..2)
        .filter_map(|i| part.drawn(i, usize::MAX).expect("valid"))
        .collect();
    assert_eq!(whole, drawn(traces, 1.0));
    let at_once = part.whole(&mut budget).expect("valid");
    assert_eq!(at_once.into_iter().flatten().collect::<Vec<_>>(), whole);
}

#[test]
fn the_parts_of_a_slide_drawn_stroke_by_stroke_share_its_fitted_samples() {
    // Each part draws one stroke of few points in many samples, up to when the slide has none
    // left: a part made after that draws its strokes through their points.
    let traces = vec![trace(fitted_pen(), &wave(30, 0.0))];
    let mut budget = InkBudget {
        samples: 1_000,
        ..InkBudget::FULL
    };
    let mut counts = Vec::new();
    for _ in 0..200 {
        let part = PartStrokes::new(&framed(), traces.clone(), &budget).expect("strokes");
        let whole = part.whole(&mut budget).expect("valid");
        let again = part.drawn(0, usize::MAX).expect("valid");
        assert_eq!(whole, [again], "drawn again within the share it had");
        counts.push(drawn_points(
            &whole.into_iter().flatten().collect::<Vec<_>>(),
        ));
    }
    assert_eq!(budget.samples, 0);
    assert!(counts[0] > 60, "{} points", counts[0]);
    assert_eq!(counts.last(), Some(&30));
    let drawn: usize = counts.iter().sum();
    assert!(drawn <= 1_000 + 200 * 30 + counts[0], "{drawn} points");
}

#[test]
fn a_stroke_under_way_stands_where_the_finished_one_does() {
    // The second stroke reaches the box's far corner: the first is placed by both.
    let part = PartStrokes::new(
        &framed(),
        vec![
            trace(
                pen(4.0),
                &[(0.0, 0.0, None), (500.0, 500.0, None), (1000.0, 0.0, None)],
            ),
            trace(pen(4.0), &[(2000.0, 1000.0, None), (2000.0, 900.0, None)]),
        ],
        &InkBudget::FULL,
    )
    .expect("strokes");
    let points = |n| {
        points_of(path_of(
            &part.drawn(0, n).expect("valid").expect("a stroke"),
        ))
    };
    assert_eq!(points(2), [(0.0, 0.0), (50.0, 50.0)]);
    assert_eq!(points(3), [(0.0, 0.0), (50.0, 50.0), (100.0, 0.0)]);
    assert_eq!(part.drawn(0, 0).expect("valid"), None);
    assert_eq!(part.drawn(2, 1).expect("valid"), None, "no such stroke");
}

#[test]
fn a_flat_axis_sits_at_the_frame_edge() {
    let t = trace(pen(4.0), &[(0.0, 700.0, None), (100.0, 700.0, None)]);
    let items = drawn(vec![t], 1.0);
    assert_eq!(points_of(path_of(&items[0])), [(0.0, 0.0), (200.0, 0.0)]);
}

fn round_tip_width(brush: InkBrush, pressure: Option<f64>, others: Vec<InkTrace>) -> f64 {
    let mut traces = vec![trace(brush, &[(0.0, 0.0, pressure), (1.0, 1.0, pressure)])];
    traces.extend(others);
    let items = drawn(traces, 1.0);
    let stroke = path_of(&items[0]).stroke.as_ref().expect("a stroke");
    assert_eq!((stroke.cap, stroke.join), (LineCap::Round, LineJoin::Round));
    stroke.width()
}

fn ellipse(width_px: f64, height_px: f64) -> InkBrush {
    InkBrush {
        width: width_px * EMU_PER_PX,
        height: height_px * EMU_PER_PX,
        ..InkBrush::default()
    }
}

#[test]
fn a_round_tip_without_pressure_is_as_wide_as_the_larger_side() {
    // `ink-brushes` `tipaxes`: 0.1 by 0.5 cm and 0.5 by 0.1 cm tips both drew 0.5 cm lines.
    assert_eq!(round_tip_width(ellipse(5.0, 20.0), None, Vec::new()), 20.0);
    assert_eq!(round_tip_width(ellipse(20.0, 5.0), None, Vec::new()), 20.0);
}

#[test]
fn a_round_tip_with_pressure_is_as_wide_as_the_brush() {
    // `ink-brushes` `tipaxes-f`: at full pressure the 0.1 by 0.5 cm tip drew 0.175 cm.
    assert_eq!(
        round_tip_width(ellipse(5.0, 20.0), Some(0.5), Vec::new()),
        5.0
    );
    assert_eq!(
        round_tip_width(ellipse(20.0, 5.0), Some(0.5), Vec::new()),
        20.0
    );
}

#[test]
fn a_round_tip_in_a_part_holding_a_highlighter_is_as_wide_as_the_brush() {
    // `ink-brushes` `tipaxes-hl`: the 0.1 by 0.5 cm tip drew 0.1 cm beside a highlighter.
    let highlighter = InkBrush {
        raster_op: InkRasterOp::MaskPen,
        ..InkBrush::default()
    };
    let beside = vec![trace(highlighter, &[(0.0, 5.0, None), (9.0, 5.0, None)])];
    assert_eq!(round_tip_width(ellipse(5.0, 20.0), None, beside), 5.0);
}

#[test]
fn a_transparent_pen_beside_a_round_tip_changes_nothing() {
    // `ink-brushes` `tipaxes-t`.
    let clear = InkBrush {
        transparency: 128,
        ..InkBrush::default()
    };
    let beside = vec![trace(clear, &[(0.0, 5.0, None), (9.0, 5.0, None)])];
    assert_eq!(round_tip_width(ellipse(5.0, 20.0), None, beside), 20.0);
}

#[test]
fn a_rectangle_tip_sweeps_its_own_width_and_height() {
    let mut brush = pen(20.0);
    brush.height = 6.0 * EMU_PER_PX;
    brush.tip = InkTip::Rectangle;
    let items = drawn(
        vec![trace(brush, &[(0.0, 0.0, None), (10.0, 0.0, None)])],
        1.0,
    );
    let p = path_of(&items[0]);
    assert!(p.stroke.is_none() && p.fill.is_some());
    // The tip at the start: 20 wide, 6 high.
    assert_eq!(
        points_of(p)[..4],
        [(-10.0, -3.0), (-10.0, 3.0), (10.0, 3.0), (10.0, -3.0)]
    );
}

#[test]
fn a_part_of_many_points_is_drawn_from_a_bounded_number() {
    let count = MAX_RENDERED_POINTS * 5;
    let mut brush = pen(4.0);
    brush.tip = InkTip::Rectangle;
    let points: Vec<(f64, f64, Option<f64>)> = (0..count)
        .map(|i| (i as f64, (i % 7) as f64, Some(0.5)))
        .collect();
    let started = Instant::now();
    let items = drawn(vec![trace(brush, &points)], 1.0);
    assert!(started.elapsed() < Duration::from_secs(10));
    let p = path_of(&items[0]);
    // One tip and one sweep a kept point, each a closed piece.
    let pieces = p
        .path
        .elements()
        .iter()
        .filter(|e| matches!(e, PathEl::Close))
        .count();
    assert!(pieces <= 2 * (MAX_RENDERED_POINTS + 1), "{pieces} pieces");
    let b = tight_bounds(&p.path);
    // The first point and the last are kept, at the frame's two edges.
    assert!(b.x <= 0.0 && b.x + b.width >= 200.0, "{b:?}");
}

#[test]
fn traces_past_the_limit_are_left_out() {
    let traces: Vec<InkTrace> = (0..MAX_RENDERED_TRACES + 50)
        .map(|_| trace(pen(2.0), &[(0.0, 0.0, None), (1.0, 1.0, None)]))
        .collect();
    assert_eq!(drawn(traces, 1.0).len(), MAX_RENDERED_TRACES);
}

#[test]
fn a_pen_wider_than_a_slide_and_hostile_numbers_draw_finite_paths() {
    let mut brush = pen(1.0);
    brush.width = f64::MAX;
    brush.height = f64::INFINITY;
    let points = [
        (f64::MIN_POSITIVE / 4.0, 0.0, None),
        (0.0, f64::MAX, None),
        (f64::MAX, -f64::MAX, Some(f64::NAN)),
    ];
    for tip in [InkTip::Ellipse, InkTip::Rectangle] {
        let mut brush = brush.clone();
        brush.tip = tip;
        let items = strokes(&[trace(brush, &points)], 200.0, 100.0, f64::INFINITY)
            .expect("finite numbers only")
            .expect("strokes");
        for item in &items {
            let p = path_of(item);
            assert!(p.path.elements().len() < 1_000);
            assert!(p.stroke.as_ref().is_none_or(|s| s.width() <= MAX_TIP_PX));
        }
    }
}

#[test]
fn pressure_scales_the_tip_unless_ignored() {
    assert!((pressure_scale(0.0) - 0.25).abs() < 1e-12);
    assert!((pressure_scale(0.5) - 1.0).abs() < 1e-12);
    assert!((pressure_scale(1.0) - 1.75).abs() < 1e-12);
    let points = [(0.0, 0.0, Some(1.0)), (10.0, 0.0, Some(1.0))];
    let pressed = drawn(vec![trace(pen(8.0), &points)], 1.0);
    // 8 px at 1.75: a tip 14 px across, filled.
    let p = path_of(&pressed[0]);
    assert!(p.fill.is_some());
    let b = tight_bounds(&p.path);
    assert!((b.height - 14.0).abs() < 1e-6, "{b:?}");
    let mut ignoring = pen(8.0);
    ignoring.ignore_pressure = true;
    let flat = drawn(vec![trace(ignoring, &points)], 1.0);
    assert_eq!(
        path_of(&flat[0]).stroke.as_ref().map(|s| s.width()),
        Some(8.0)
    );
}

fn alpha(item: &Item) -> f64 {
    match path_of(item).stroke.as_ref().map(|s| &s.paint) {
        Some(Paint::Solid(c)) => c.alpha,
        other => panic!("a solid stroke: {other:?}"),
    }
}

#[test]
fn transparency_is_the_stroke_s_alpha_and_a_highlighter_caps_it_at_half() {
    let line = [(0.0, 0.0, None), (1.0, 1.0, None)];
    let mut clear = pen(4.0);
    clear.transparency = 200;
    let mut highlighter = pen(4.0);
    highlighter.transparency = 51;
    highlighter.raster_op = InkRasterOp::MaskPen;
    let items = drawn(vec![trace(clear.clone(), &line)], 1.0);
    assert!((alpha(&items[0]) - 55.0 / 255.0).abs() < 1e-9);
    let items = drawn(vec![trace(highlighter, &line)], 1.0);
    assert!((alpha(&items[0]) - 0.5).abs() < 1e-9);
    let items = drawn(vec![trace(pen(4.0), &line), trace(clear, &line)], 1.0);
    assert!((alpha(&items[0]) - 1.0).abs() < 1e-9);
}

#[test]
fn every_stroke_of_a_part_holding_a_highlighter_is_half_opaque() {
    // PowerPoint 16.114 draws a pen beside a highlighter in one part at alpha 128, before it or
    // after it (`testing/powerpoint-probes/ink-brushes`).
    let line = [(0.0, 0.0, None), (1.0, 1.0, None)];
    let mut highlighter = pen(4.0);
    highlighter.raster_op = InkRasterOp::MaskPen;
    for traces in [
        vec![trace(pen(4.0), &line), trace(highlighter.clone(), &line)],
        vec![trace(highlighter.clone(), &line), trace(pen(4.0), &line)],
    ] {
        let items = drawn(traces, 1.0);
        assert!(items.iter().all(|i| (alpha(i) - 0.5).abs() < 1e-9));
    }
}

#[test]
fn the_pen_keeps_its_size_in_a_scaled_group() {
    let items = drawn(
        vec![trace(pen(4.0), &[(0.0, 0.0, None), (1.0, 1.0, None)])],
        0.5,
    );
    assert_eq!(
        path_of(&items[0]).stroke.as_ref().map(|s| s.width()),
        Some(2.0)
    );
}

#[test]
fn a_single_sample_is_a_dot() {
    let items = drawn(vec![trace(pen(6.0), &[(5.0, 5.0, None)])], 1.0);
    assert_eq!(points_of(path_of(&items[0])), [(0.0, 0.0), (0.0, 0.0)]);
}

const INKML: &str = r##"<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.1" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions><inkml:trace brushRef="#br0">0 0, 1000 500</inkml:trace></inkml:ink>"##;

/// A slide holding `content` with the InkML file related as `rIdI`.
fn ink_fixture(content: String) -> Fixture {
    Fixture {
        slide: content,
        assets: vec![("ink/ink1.xml".into(), INKML.as_bytes().to_vec())],
        slide_rels: vec![Relationship {
            id: "rIdI".into(),
            kind: RelKind::Ink,
            target: RelTarget::Asset("ink/ink1.xml".into()),
        }],
        ..Fixture::default()
    }
}

fn content_part(element: &str, xfrm: &str) -> String {
    format!(
        r#"<{element} xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" r:id="rIdI"><p14:nvContentPartPr><p14:cNvPr id="5" name="Ink 1"/><p14:cNvContentPartPr/><p14:nvPr/></p14:nvContentPartPr><p14:xfrm{xfrm}><a:off x="952500" y="476250"/><a:ext cx="1905000" cy="952500"/></p14:xfrm></{element}>"#
    )
}

#[test]
fn a_content_part_draws_its_strokes_in_its_frame_without_its_flips() {
    let f = ink_fixture(content_part("p:contentPart", r#" flipV="1""#));
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    let Item::Group(g) = &drawn.list.items[1] else {
        panic!("the ink's group");
    };
    assert_eq!(g.key.as_ref().map(|k| k.as_str()), Some("slide/0"));
    assert_eq!(g.transform, Affine::translate(100.0, 50.0));
    let p = path_of(&g.items[0]);
    assert_eq!(tight_bounds(&p.path), Rect::new(0.0, 0.0, 200.0, 100.0));
    let Some(Paint::Solid(c)) = p.stroke.as_ref().map(|s| &s.paint) else {
        panic!("a solid stroke");
    };
    assert_eq!(c.rgb, Rgb::new(255, 0, 0));
    // 0.1 cm: 36000 EMU, 3.78 px.
    assert!((p.stroke.as_ref().map_or(0.0, |s| s.width()) - 36_000.0 / EMU_PER_PX).abs() < 1e-9);
}

#[test]
fn a_p14_content_part_draws_nothing_and_says_nothing() {
    let f = ink_fixture(content_part("p14:contentPart", ""));
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    assert_eq!(drawn.list.items.len(), 1, "the background alone");
    assert!(drawn.not_drawn.is_empty() && drawn.approximated.is_empty());
}

/// PowerPoint 16.113.4 drew the same content part as 1785 pixels related as
/// custom XML and as nothing related by `inkXml`
/// (`testing/powerpoint-probes/ink-relationship/readings.json`).
#[test]
fn a_content_part_related_by_ink_xml_draws_nothing_and_says_nothing() {
    let ink = ink_fixture(content_part("p:contentPart", ""));
    let drawn = render_slide(&ink.deck(), 0, &RenderOptions::default()).expect("a slide");
    assert_eq!(drawn.list.items.len(), 2, "the background and the strokes");
    let mut f = ink_fixture(content_part("p:contentPart", ""));
    f.slide_rels[0].kind = RelKind::InkXml;
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    assert_eq!(drawn.list.items.len(), 1, "the background alone");
    assert!(drawn.not_drawn.is_empty() && drawn.approximated.is_empty());
}

#[test]
fn every_part_a_slide_reads_takes_its_text_and_points_off_one_budget() {
    // The file holds one trace of two points.
    let mut budget = InkBudget {
        bytes: SLIDE_INK_BYTES,
        points: 3,
        samples: SLIDE_INK_SAMPLES,
    };
    assert_eq!(budget.read(INKML.as_bytes())[0].points.len(), 2);
    assert_eq!(budget.points, 1);
    assert_eq!(budget.bytes, SLIDE_INK_BYTES - INKML.len());
    // What is left reads one point, and then nothing.
    assert_eq!(budget.read(INKML.as_bytes())[0].points.len(), 1);
    assert!(budget.read(INKML.as_bytes()).is_empty());
    // Text past the bytes left is not read.
    let mut short = InkBudget {
        bytes: INKML.len() / 2,
        points: 100,
        samples: SLIDE_INK_SAMPLES,
    };
    assert!(short.read(INKML.as_bytes()).is_empty());
    assert_eq!(short.bytes, 0);
    // Nor is another file, one with the times of its points either.
    assert!(short.is_spent());
    assert!(short.read_timed(INKML.as_bytes()).is_empty());
    let mut timed = InkBudget::FULL;
    assert_eq!(timed.read_timed(INKML.as_bytes()).len(), 1);
    assert_eq!(timed.bytes, SLIDE_INK_BYTES - INKML.len());
    assert_eq!(timed.points, SLIDE_INK_POINTS - 2);
}

#[test]
fn many_content_parts_naming_one_file_each_draw_it() {
    let f = ink_fixture(content_part("p:contentPart", "").repeat(4));
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    assert_eq!(drawn.list.items.len(), 5);
}

/// The InkML file of one trace of `points` points.
fn inkml_of(points: usize) -> String {
    let trace: Vec<String> = (0..points)
        .map(|i| format!("{} {}", i % 1000, i / 1000))
        .collect();
    INKML.replace("0 0, 1000 500", &trace.join(","))
}

/// Each slide drawn takes its ink off a budget of its own: three parts
/// naming a file of three fifths of the budget's points draw two (the
/// second from what is left), and drawing the slide again K times draws
/// the same each time.
#[test]
fn a_slides_ink_budget_bounds_what_it_reads_and_starts_full_on_every_render() {
    let mut f = ink_fixture(content_part("p:contentPart", "").repeat(3));
    f.assets = vec![(
        "ink/ink1.xml".into(),
        inkml_of(SLIDE_INK_POINTS * 3 / 5).into_bytes(),
    )];
    let deck = f.deck();
    let first = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
    assert_eq!(first.list.items.len(), 3, "the background and two parts");
    for _ in 0..8 {
        let again = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
        assert_eq!(again.list, first.list);
    }
}

#[test]
fn a_slide_s_ink_is_placed_where_the_part_draws_it() {
    let f = ink_fixture(content_part("p:contentPart", ""));
    let inks = slide_inks(&f.deck(), 0);
    assert_eq!(inks.len(), 1);
    assert_eq!(inks[0].asset, "ink/ink1.xml");
    // The box of the points, 0..1000 by 0..500 InkML units, stretched onto the frame.
    let points: Vec<(f64, f64)> = inks[0].traces[0]
        .points
        .iter()
        .map(|p| (p.x, p.y))
        .collect();
    assert_eq!(points, [(952_500.0, 476_250.0), (2_857_500.0, 1_428_750.0)]);
    assert_eq!(inks[0].traces[0].brush.color, [255, 0, 0]);
    // A turned part is not placed, and neither is a p14 one.
    let turned = ink_fixture(content_part("p:contentPart", r#" rot="5400000""#));
    assert!(slide_inks(&turned.deck(), 0).is_empty());
    let p14 = ink_fixture(content_part("p14:contentPart", ""));
    assert!(slide_inks(&p14.deck(), 0).is_empty());
}

/// Ink in a group and ink turned are drawn and are not placed: the places a press may pick
/// are the strokes of parts standing straight in the slide's shape tree.
#[test]
fn ink_in_a_group_or_turned_is_drawn_and_never_placed() {
    let grouped = ink_fixture(format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="Group 1"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2857500" cy="1428750"/><a:chOff x="0" y="0"/><a:chExt cx="2857500" cy="1428750"/></a:xfrm></p:grpSpPr>{}</p:grpSp>"#,
        content_part("p:contentPart", "")
    ));
    let deck = grouped.deck();
    assert!(slide_inks(&deck, 0).is_empty(), "no place in a group");
    let drawn = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
    assert!(drawn.list.items.len() > 1, "the grouped ink is drawn");
    let turned = ink_fixture(content_part("p:contentPart", r#" rot="5400000""#));
    let deck = turned.deck();
    assert!(slide_inks(&deck, 0).is_empty(), "no place on a turned part");
    let drawn = render_slide(&deck, 0, &RenderOptions::default()).expect("a slide");
    assert!(drawn.list.items.len() > 1, "the turned ink is drawn");
    // The same part standing straight in the tree is placed.
    let plain = ink_fixture(content_part("p:contentPart", ""));
    assert_eq!(slide_inks(&plain.deck(), 0).len(), 1);
}

#[test]
fn a_placed_stroke_keeps_the_time_it_was_drawn_at() {
    let mut f = ink_fixture(content_part("p:contentPart", ""));
    let timed = INKML
        .replace(
            "<inkml:definitions>",
            r#"<inkml:definitions><inkml:context xml:id="c"><inkml:timestamp xml:id="ts" timeString="2026-10-31T01:17:11.413"/></inkml:context>"#,
        )
        .replace(
            "<inkml:trace brushRef=\"#br0\">",
            "<inkml:trace contextRef=\"#c\" brushRef=\"#br0\" timeOffset=\"1834\">",
        );
    f.assets = vec![("ink/ink1.xml".into(), timed.into_bytes())];
    let inks = slide_inks(&f.deck(), 0);
    assert_eq!(inks[0].traces[0].at, Some(1_793_409_431_413.0 + 1834.0));
}

#[test]
fn a_pencil_stroke_draws_at_the_coverage_of_its_texture() {
    let line = [(0.0, 0.0, None), (1.0, 1.0, None)];
    let pencil = InkBrush {
        effect: Some(InkEffect::Pencil),
        ..pen(4.0)
    };
    let galaxy = InkBrush {
        effect: Some(InkEffect::Galaxy),
        ..pen(4.0)
    };
    let items = drawn(vec![trace(pencil, &line), trace(galaxy, &line)], 1.0);
    assert!((alpha(&items[0]) - PENCIL_COVERAGE).abs() < 1e-9);
    assert!((alpha(&items[1]) - 1.0).abs() < 1e-9, "galaxy draws plain");
}

fn zigzag_points() -> Vec<(f64, f64, Option<f64>)> {
    // Seven points 2000 apart, 1200 up and down: the fit probe's zigzag, in the points' own units.
    (0..7)
        .map(|i| {
            (
                2000.0 * i as f64,
                if i % 2 == 1 { 1200.0 } else { 0.0 },
                None,
            )
        })
        .collect()
}

#[test]
fn a_fit_to_curve_stroke_follows_the_fitted_curve_not_the_polyline() {
    let mut fitted = pen(4.0);
    fitted.fit_to_curve = true;
    let plain = drawn(vec![trace(pen(4.0), &zigzag_points())], 1.0);
    let curved = drawn(vec![trace(fitted, &zigzag_points())], 1.0);
    let plain = points_of(path_of(&plain[0]));
    let curved = points_of(path_of(&curved[0]));
    assert_eq!(plain.len(), 7);
    assert!(curved.len() > 30, "{} samples", curved.len());
    // The ends stay where the points are; the lower vertices are cut off.
    assert_eq!(curved[0], plain[0]);
    assert_eq!(curved.last(), plain.last());
    let vertex = plain[1];
    let nearest = curved
        .iter()
        .map(|p| {
            let (dx, dy) = (p.0 - vertex.0, p.1 - vertex.1);
            (dx * dx + dy * dy).sqrt()
        })
        .fold(f64::MAX, f64::min);
    assert!(nearest > 5.0, "{nearest}");
}

#[test]
fn a_fit_to_curve_stroke_keeps_the_pressure_along_the_curve() {
    let mut brush = ellipse(4.0, 4.0);
    brush.tip = InkTip::Rectangle;
    brush.fit_to_curve = true;
    let ramp: Vec<_> = (0..7)
        .map(|i| {
            (
                2000.0 * i as f64,
                (i % 2) as f64 * 1200.0,
                Some(i as f64 / 6.0),
            )
        })
        .collect();
    let items = drawn(vec![trace(brush, &ramp)], 1.0);
    let p = path_of(&items[0]);
    // A filled sweep: the tip at the first sample is the thinnest, at the last the widest.
    let pts = points_of(p);
    let first_width = pts[2].0 - pts[0].0;
    let last = pts.len();
    assert!(first_width > 0.0 && first_width < 4.0, "{first_width}");
    assert!(last > 40);
}

fn fitted_pen() -> InkBrush {
    InkBrush {
        fit_to_curve: true,
        ..pen(2.0)
    }
}

fn wave(count: usize, y: f64) -> Vec<(f64, f64, Option<f64>)> {
    (0..count)
        .map(|i| {
            (
                i as f64,
                y + ((i % 126) as f64 - 63.0).abs() * 0.6 + (i % 3) as f64,
                Some(0.5),
            )
        })
        .collect()
}

fn drawn_points(items: &[Item]) -> usize {
    items
        .iter()
        .map(|i| match i {
            Item::Path(p) => p.path.elements().len(),
            _ => 0,
        })
        .sum()
}

#[test]
fn a_fitted_trace_of_millions_of_points_is_drawn_from_a_bounded_number() {
    // The fit works on the points the part's stride keeps, and its samples stay within the
    // part's budget: what is drawn is bounded by the budget, not by the points in the file.
    let started = Instant::now();
    let items = drawn(vec![trace(fitted_pen(), &wave(5_000_000, 50.0))], 1.0);
    assert!(started.elapsed() < Duration::from_secs(30));
    let drawn = drawn_points(&items);
    assert!(drawn <= 2 * MAX_RENDERED_POINTS, "{drawn} elements");
}

#[test]
fn many_fitted_traces_share_the_part_s_samples() {
    // Ten thousand traces each far under the cap, two million points between them.
    let traces: Vec<InkTrace> = (0..10_000)
        .map(|i| trace(fitted_pen(), &wave(200, (i % 90) as f64)))
        .collect();
    let items = drawn(traces, 1.0);
    let drawn = drawn_points(&items);
    assert!(drawn <= 3 * MAX_RENDERED_POINTS, "{drawn} elements");
}

#[test]
fn the_samples_a_part_draws_are_taken_from_the_slide_s_budget() {
    let traces = vec![trace(fitted_pen(), &wave(400, 50.0))];
    let mut left = 10_000;
    let first = strokes_within(&traces, 200.0, 100.0, 1.0, &mut left)
        .expect("valid")
        .expect("strokes");
    let used = 10_000 - left;
    assert!(used > 100 && used <= 10_000, "{used}");
    // With nothing left the trace is drawn from the points it has, unfitted.
    let mut none = 0;
    let plain = strokes_within(&traces, 200.0, 100.0, 1.0, &mut none)
        .expect("valid")
        .expect("strokes");
    assert_eq!(none, 0);
    assert_eq!(drawn_points(&plain), 400);
    assert_ne!(drawn_points(&first), drawn_points(&plain));
}

#[test]
fn a_slide_s_fitted_samples_are_bounded_whatever_its_parts() {
    // Parts draw from what the parts before them left; once it is spent a part is drawn from
    // the points it has, unfitted.
    let traces = vec![trace(fitted_pen(), &wave(2_000, 50.0))];
    let mut left = 6_000;
    let mut unfitted = 0;
    let mut spent = 0;
    for _ in 0..40 {
        let before = left;
        let items = strokes_within(&traces, 200.0, 100.0, 1.0, &mut left)
            .expect("valid")
            .expect("strokes");
        assert!(left <= before);
        spent += before - left;
        if drawn_points(&items) == 2_000 {
            unfitted += 1;
        }
    }
    assert!(unfitted >= 30, "{unfitted} parts drawn unfitted");
    assert!(spent <= 6_000 + 2_100, "{spent} samples spent");
}

#[test]
fn the_curve_is_fitted_at_four_device_pixels_to_a_frame_pixel() {
    // A frame pixel is 96 dpi; the fit runs at four device pixels to it: 384 dpi.
    assert_eq!(curve::FIT_DENSITY * 96.0, 384.0);
    let mut fitted = pen(4.0);
    fitted.fit_to_curve = true;
    let plain = drawn(vec![trace(pen(4.0), &zigzag_points())], 1.0);
    let raw: Vec<(f64, f64, Option<f64>)> = points_of(path_of(&plain[0]))
        .into_iter()
        .map(|(x, y)| (x, y, None))
        .collect();
    let curved = drawn(vec![trace(fitted, &zigzag_points())], 1.0);
    let curved = points_of(path_of(&curved[0]));
    let at = |density: f64| -> Vec<(f64, f64)> {
        curve::fit(&raw, density, SLIDE_INK_SAMPLES)
            .expect("the zigzag fits")
            .samples
            .iter()
            .map(|s| (s.x, s.y))
            .collect()
    };
    let samples = at(curve::FIT_DENSITY);
    assert_eq!(curved.len(), samples.len());
    assert!(
        curved
            .iter()
            .zip(&samples)
            .all(|(a, b)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9),
        "the stroke is drawn along the curve fitted at 384 dpi"
    );
    assert_ne!(
        at(1.0),
        samples,
        "a fit at another density is another curve"
    );
}

#[test]
fn every_effect_pen_other_than_the_pencil_draws_a_plain_stroke_of_its_colour() {
    let line = [(0.0, 700.0, None), (3000.0, 900.0, None)];
    let plain = drawn(vec![trace(pen(4.0), &line)], 1.0);
    for effect in InkEffect::ALL {
        if effect == InkEffect::Pencil {
            continue;
        }
        let mut brush = pen(4.0);
        brush.effect = Some(effect);
        let items = drawn(vec![trace(brush, &line)], 1.0);
        assert_eq!(
            format!("{items:?}"),
            format!("{plain:?}"),
            "{effect:?} is drawn flat"
        );
    }
}

/// Hidden ink draws nothing, in the slide's tree and inside a group, while every other element
/// of the slide draws and is recorded as before.
#[test]
fn hidden_ink_draws_nothing_and_records_no_element() {
    let grouped = ink_fixture(format!(
        r#"{}<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="Group 1"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2857500" cy="1428750"/><a:chOff x="0" y="0"/><a:chExt cx="2857500" cy="1428750"/></a:xfrm></p:grpSpPr>{}</p:grpSp>"#,
        content_part("p:contentPart", ""),
        content_part("p:contentPart", "")
    ));
    let deck = grouped.deck();
    let edit = RenderOptions {
        edit_geometry: true,
        ..RenderOptions::default()
    };
    let shown = render_slide(&deck, 0, &edit).expect("a slide");
    let hidden = render_slide(
        &deck,
        0,
        &RenderOptions {
            hide_ink: true,
            ..edit
        },
    )
    .expect("a slide");
    let paths = |r: &Rendered| {
        fn count(items: &[Item]) -> usize {
            items
                .iter()
                .map(|i| match i {
                    Item::Path(_) => 1,
                    Item::Group(g) => count(&g.items),
                    _ => 0,
                })
                .sum()
        }
        count(&r.list.items)
    };
    assert!(
        paths(&shown) > paths(&hidden),
        "the strokes are drawn when shown"
    );
    let keys = |r: &Rendered| r.elements.iter().map(|e| e.key.clone()).collect::<Vec<_>>();
    assert_eq!(keys(&hidden), ["slide/1"], "only the group is recorded");
    assert_eq!(
        keys(&hidden),
        keys(&shown),
        "ink records no element either way"
    );
}

/// A slide's ink files are every content part's, inside groups and turned ones too, in tree
/// order and each once; a `p14:contentPart` and a part naming no ink file are left out.
#[test]
fn a_slide_s_ink_assets_are_every_content_part_s() {
    let mut f = ink_fixture(format!(
        r#"{}<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="Group 1"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}</p:grpSp>{}{}"#,
        content_part("p:contentPart", r#" rot="5400000""#),
        content_part("p:contentPart", "").replace("rIdI", "rIdJ"),
        content_part("p:contentPart", ""),
        content_part("p14:contentPart", "").replace("rIdI", "rIdK"),
    ));
    f.slide_rels.push(Relationship {
        id: "rIdJ".into(),
        kind: RelKind::Ink,
        target: RelTarget::Asset("ink/ink2.xml".into()),
    });
    f.slide_rels.push(Relationship {
        id: "rIdK".into(),
        kind: RelKind::Ink,
        target: RelTarget::Asset("ink/ink3.xml".into()),
    });
    f.assets
        .push(("ink/ink2.xml".into(), INKML.as_bytes().to_vec()));
    let deck = f.deck();
    assert_eq!(slide_ink_assets(&deck, 0), ["ink/ink1.xml", "ink/ink2.xml"]);
    assert!(slide_ink_assets(&deck, 1).is_empty(), "no slide");
    let plain = Fixture::default();
    assert!(slide_ink_assets(&plain.deck(), 0).is_empty());
}
