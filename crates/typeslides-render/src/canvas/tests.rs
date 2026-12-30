//! A locked canvas drawn in its frame: the box around its elements laid on the frame.

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typeslides_model::schema::p;

use super::canvas_of;
use crate::deck_resources::DeckResources;
use crate::ink::CanvasInk;

use crate::slide::drawer_tests::text::Fonts;
use crate::test_support::{Fixture, xml};
use crate::{RenderOptions, Rendered, render_slide};
use typecore_render::test_support::drawn::{filled, near, runs, stroked};

const E: i64 = 9525;

/// A rectangle of the canvas at `x`, `y`, `w` by `h` px filled with `colour`, after `text`.
fn rect(id: u32, (x, y, w, h): (i64, i64, i64, i64), colour: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<a:sp><a:nvSpPr><a:cNvPr id="{}" name="r{}"/><a:cNvSpPr/></a:nvSpPr><a:spPr>"#,
            r#"<a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
            r#"<a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:spPr>{}</a:sp>"#,
        ),
        id,
        id,
        x * E,
        y * E,
        w * E,
        h * E,
        colour,
        text
    )
}

/// A graphic frame at 180, 120 px, 600 by 450 px, showing a canvas whose group is the
/// frame's size, its child extent `child` px, holding `shapes`.
fn frame((cw, ch): (i64, i64), shapes: &str) -> String {
    format!(
        concat!(
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="canvas"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
            r#"<p:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></p:xfrm>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas">"#,
            r#"<lc:lockedCanvas xmlns:lc="http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas">"#,
            r#"<a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr/></a:nvGrpSpPr>"#,
            r#"<a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/><a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/></a:xfrm></a:grpSpPr>"#,
            r#"{}</lc:lockedCanvas></a:graphicData></a:graphic></p:graphicFrame>"#,
        ),
        180 * E,
        120 * E,
        600 * E,
        450 * E,
        600 * E,
        450 * E,
        cw * E,
        ch * E,
        shapes
    )
}

fn two() -> String {
    rect(2, (100, 100, 200, 150), "FF0000", "") + &rect(3, (400, 300, 150, 100), "0070C0", "")
}

fn slide_with(shapes: &str) -> Rendered {
    let f = Fixture {
        slide: shapes.to_owned(),
        ..Fixture::default()
    };
    render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide")
}

/// The box of the one path filled with `hex`, as x, y, width and height.
fn box_of(drawn: &Rendered, hex: &str) -> (f64, f64, f64, f64) {
    let found = filled(&drawn.list.items, hex);
    assert_eq!(found.len(), 1, "{hex}");
    let b = found[0].bounds;
    (b.x, b.y, b.width, b.height)
}

fn assert_box(got: (f64, f64, f64, f64), want: (f64, f64, f64, f64)) {
    let close = near(got.0, want.0, 0.01)
        && near(got.1, want.1, 0.01)
        && near(got.2, want.2, 0.01)
        && near(got.3, want.3, 0.01);
    assert!(close, "{got:?} against {want:?}");
}

/// The margin PowerPoint's picture of a canvas holds past its elements, in px.
const MARGIN_PX: f64 = 4.0 * 96.0 / 300.0;

#[test]
fn a_canvas_lays_the_box_around_its_elements_on_its_frame() {
    // PowerPoint's reading (frame-locked-canvas-two): the box 100..550 by 100..400 px and the
    // picture's margin stretched over the 600 by 450 px frame.
    let drawn = slide_with(&frame((600, 450), &two()));
    let (sx, sy) = (600.0 / (450.0 + MARGIN_PX), 450.0 / (300.0 + MARGIN_PX));
    assert_box(
        box_of(&drawn, "FF0000"),
        (180.0, 120.0, 200.0 * sx, 150.0 * sy),
    );
    assert_box(
        box_of(&drawn, "0070C0"),
        (
            180.0 + 300.0 * sx,
            120.0 + 200.0 * sy,
            150.0 * sx,
            100.0 * sy,
        ),
    );
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
}

/// The canvas is drawn at its own size and stretched over the frame, so everything in it,
/// its text included, scales with the frame: PowerPoint 16.114's PDF held the same
/// 904 by 454 px picture for a 216 by 108 pt canvas in frames of 216 by 108 and 432 by 216 pt
/// (`testing/powerpoint-probes/locked-canvas`, slides 1, 2, 4 and 5).
#[test]
fn a_canvas_is_stretched_over_its_frame_with_its_text() {
    use typecore_draw::Item;
    let text = concat!(
        r#"<a:txSp><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr sz="2400"/><a:t>Ag</a:t></a:r></a:p></a:txBody>"#,
        r#"<a:useSpRect/></a:txSp>"#
    );
    let shapes = rect(2, (100, 100, 200, 150), "FF0000", text)
        + &rect(3, (400, 300, 150, 100), "0070C0", "");
    let drawn = slide_with(&frame((600, 450), &shapes));
    let group = drawn
        .list
        .items
        .iter()
        .find_map(|item| match item {
            Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == "slide/0") => Some(g),
            _ => None,
        })
        .expect("the canvas's group");
    let m = group.transform.matrix();
    let (sx, sy) = (600.0 / (450.0 + MARGIN_PX), 450.0 / (300.0 + MARGIN_PX));
    assert!(near(m[0], sx, 1e-9) && near(m[3], sy, 1e-9), "{m:?}");
}

/// The words of a canvas are drawn alike whatever the presentation's default text style and the
/// master's other style state, a Latin word kept whole where both let it break (PowerPoint
/// 16.114, `testing/powerpoint-probes/text-styles`, `canvas`).
#[test]
fn the_words_of_a_canvas_take_no_text_style_of_the_deck() {
    const WORD: &str = "documentation";
    const LOOK: &str = r#"<a:lvl1pPr marL="300000" algn="r" latinLnBrk="1"><a:defRPr b="1" kern="900"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:defRPr></a:lvl1pPr>"#;
    let text = format!(
        r#"<a:txSp><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>{}</a:t></a:r></a:p></a:txBody><a:useSpRect/></a:txSp>"#,
        [WORD; 6].join(" ")
    );
    let bare = Fixture {
        slide: frame((600, 450), &rect(2, (100, 100, 200, 150), "0070C0", &text)),
        ..Fixture::default()
    }
    .deck();
    let mut styled = bare.clone();
    styled.presentation.default_text_style = Some(Box::new(xml(&format!(
        "<p:defaultTextStyle>{LOOK}</p:defaultTextStyle>"
    ))));
    styled.masters[0].master.tx_styles = Some(Box::new(xml(&format!(
        "<p:txStyles><p:otherStyle>{LOOK}</p:otherStyle></p:txStyles>"
    ))));
    let fonts = Fonts::new();
    let drawn = [bare, styled].map(|deck| {
        let slide = render_slide(&deck, 0, &fonts.options()).expect("a slide");
        runs(&slide.list.items)
    });
    let whole = drawn[0]
        .iter()
        .flat_map(|run| run.text.split_whitespace())
        .inspect(|part| assert_eq!(*part, WORD, "{:?}", drawn[0]))
        .count();
    assert_eq!(whole, 6, "{:?}", drawn[0]);
    assert_eq!(format!("{:?}", drawn[0]), format!("{:?}", drawn[1]));
}

#[test]
fn the_canvas_groups_own_child_extent_changes_nothing() {
    // frame-locked-canvas-scaled: the same drawing with the child extent doubled.
    let plain = slide_with(&frame((600, 450), &two()));
    let doubled = slide_with(&frame((1200, 900), &two()));
    assert_eq!(box_of(&plain, "FF0000"), box_of(&doubled, "FF0000"));
    assert_eq!(box_of(&plain, "0070C0"), box_of(&doubled, "0070C0"));
}

#[test]
fn a_text_shape_on_its_own_rectangle_becomes_a_shape_of_its_own() {
    let text = concat!(
        r#"<a:txSp><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>beside</a:t></a:r></a:p></a:txBody>"#,
        r#"<a:xfrm><a:off x="0" y="0"/><a:ext cx="952500" cy="476250"/></a:xfrm></a:txSp>"#
    );
    let in_rect = concat!(
        r#"<a:txSp><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>inside</a:t></a:r></a:p></a:txBody>"#,
        r#"<a:useSpRect/></a:txSp>"#
    );
    let shapes = rect(2, (100, 100, 200, 150), "FF0000", text)
        + &rect(3, (400, 300, 150, 100), "0070C0", in_rect);
    let frame: p::GraphicalObjectFrame = xml(&frame((600, 450), &shapes));
    let converted = canvas_of(
        &DeckResources::of(&Fixture::default().deck()),
        &[],
        &frame,
        &mut CanvasInk::default(),
    )
    .expect("a canvas");
    let [p::GroupShapeChoiceChoice::GrpSp(group)] = converted.tree.choice.as_slice() else {
        panic!("one group");
    };
    let bodies: Vec<bool> = group
        .choice
        .iter()
        .map(|c| match c {
            p::GroupShapeChoiceChoice::Sp(s) => s.tx_body.is_some(),
            _ => panic!("shapes only"),
        })
        .collect();
    // The first shape without its text, its text on its own, the second with its text.
    assert_eq!(bodies, [false, true, true]);
}

/// A text shape stating a rectangle of its own lays its text unwrapped at the canvas's origin,
/// its insets outside it, whatever the rectangle says, and the canvas box reaches that text:
/// PowerPoint 16.114 drew five rectangles and two places of the shape alike
/// (`testing/powerpoint-probes/text-gaps`, `txsp`).
#[test]
fn a_text_shape_on_its_own_rectangle_lays_its_text_at_the_canvas_origin() {
    let text = concat!(
        r#"<a:txSp><a:txBody><a:bodyPr lIns="12700" tIns="25400"/><a:lstStyle/><a:p><a:r><a:t>beside</a:t></a:r></a:p></a:txBody>"#,
        r#"<a:xfrm><a:off x="2857500" y="1905000"/><a:ext cx="762000" cy="571500"/></a:xfrm></a:txSp>"#
    );
    let shapes = rect(2, (100, 100, 200, 150), "FF0000", text);
    let frame: p::GraphicalObjectFrame = xml(&frame((600, 450), &shapes));
    let converted = canvas_of(
        &DeckResources::of(&Fixture::default().deck()),
        &[],
        &frame,
        &mut CanvasInk::default(),
    )
    .expect("a canvas");
    let [p::GroupShapeChoiceChoice::GrpSp(group)] = converted.tree.choice.as_slice() else {
        panic!("one group");
    };
    let [_, p::GroupShapeChoiceChoice::Sp(words)] = group.choice.as_slice() else {
        panic!("the shape and its text");
    };
    let xfrm = words
        .sp_pr
        .as_deref()
        .and_then(|s| s.xfrm.as_deref())
        .expect("a frame");
    let off = xfrm.off.as_deref().expect("an offset");
    let ext = xfrm.ext.as_deref().expect("an extent");
    assert_eq!(
        (off.x.map(|v| v.0), off.y.map(|v| v.0)),
        (Some(-12_700), Some(-25_400))
    );
    assert_eq!(
        (ext.cx.map(|v| v.0), ext.cy.map(|v| v.0)),
        (Some(12_700 + 91_440), Some(25_400 + 45_720))
    );
    let body = words
        .tx_body
        .as_deref()
        .and_then(|b| b.body_pr.as_deref())
        .expect("a body");
    assert_eq!(
        body.wrap,
        Some(typecore_model::schema::a::TextWrappingType::None)
    );
    let group_xfrm = group
        .grp_sp_pr
        .as_deref()
        .and_then(|g| g.xfrm.as_deref())
        .expect("a frame");
    let ch_off = group_xfrm.ch_off.as_deref().expect("a child offset");
    assert_eq!(
        (ch_off.x.map(|v| v.0), ch_off.y.map(|v| v.0)),
        (Some(-12_700), Some(-25_400))
    );
}

#[test]
fn a_canvas_with_no_element_of_any_size_draws_nothing() {
    let drawn = slide_with(&frame((600, 450), ""));
    assert_eq!(drawn.list.items, slide_with("").list.items);
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
}

/// An InkML file of one red trace `trace` (thousandths of a centimetre) drawn with a round
/// pen `width_cm` wide, as the probe's `inkml` writes it.
fn inkml(trace: &str, width_cm: f64) -> String {
    format!(
        concat!(
            r##"<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions><inkml:context xml:id="ctx0">"##,
            r##"<inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" max="32767" units="cm"/>"##,
            r##"<inkml:channel name="Y" type="integer" max="32767" units="cm"/></inkml:traceFormat><inkml:channelProperties>"##,
            r##"<inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/>"##,
            r##"<inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/></inkml:channelProperties>"##,
            r##"</inkml:inkSource></inkml:context><inkml:brush xml:id="br0">"##,
            r##"<inkml:brushProperty name="width" value="{w}" units="cm"/><inkml:brushProperty name="height" value="{w}" units="cm"/>"##,
            r##"<inkml:brushProperty name="color" value="{c}"/></inkml:brush></inkml:definitions>"##,
            r##"<inkml:trace contextRef="#ctx0" brushRef="#br0">{t}</inkml:trace></inkml:ink>"##,
        ),
        w = width_cm,
        c = "#FF0000",
        t = trace
    )
}

/// The probe's canvas: a frame at 60, 60 pt, 600 by 280 pt, its group the frame's size.
fn probe_frame(children: &str) -> String {
    let e = 12_700;
    format!(
        concat!(
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
            r#"<p:xfrm><a:off x="{x}" y="{x}"/><a:ext cx="{w}" cy="{h}"/></p:xfrm>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas">"#,
            r#"<lc:lockedCanvas xmlns:lc="http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas">"#,
            r#"<a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr/></a:nvGrpSpPr>"#,
            r#"<a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="0" y="0"/><a:chExt cx="{w}" cy="{h}"/></a:xfrm></a:grpSpPr>"#,
            r#"{c}</lc:lockedCanvas></a:graphicData></a:graphic></p:graphicFrame>"#,
        ),
        x = 60 * e,
        w = 600 * e,
        h = 280 * e,
        c = children
    )
}

/// An ink content part related as `rIdI` at `x`, `y`, `w` by `h` pt.
fn ink_pt((x, y, w, h): (i64, i64, i64, i64)) -> String {
    let e = 12_700;
    format!(
        concat!(
            r#"<a14:contentPart xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rIdI">"#,
            r#"<a14:nvContentPartPr><a14:cNvPr id="4" name="Ink 4"/><a14:cNvContentPartPr/></a14:nvContentPartPr>"#,
            r#"<a14:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a14:xfrm></a14:contentPart>"#,
        ),
        x * e,
        y * e,
        w * e,
        h * e
    )
}

/// The ink's strokes drawn on the probe's canvas, as the box their pixels cover: the paths'
/// box grown by half the pen, px.
fn drawn_ink(trace: &str, width_cm: f64, frame: (i64, i64, i64, i64)) -> [f64; 4] {
    let f = Fixture {
        slide: probe_frame(&ink_pt(frame)),
        assets: vec![("ink/ink1.xml".into(), inkml(trace, width_cm).into_bytes())],
        slide_rels: vec![Relationship {
            id: "rIdI".into(),
            kind: RelKind::Ink,
            target: RelTarget::Asset("ink/ink1.xml".into()),
        }],
        ..Fixture::default()
    };
    let drawn = render_slide(&f.deck(), 0, &RenderOptions::default()).expect("a slide");
    let strokes = stroked(&drawn.list.items, "FF0000");
    assert_eq!(strokes.len(), 1, "the ink's one trace");
    let b = strokes[0].bounds;
    let half = width_cm * 72.0 / 2.54 * 4.0 / 3.0 / 2.0;
    [
        b.x - half,
        b.y - half,
        b.x + b.width + half,
        b.y + b.height + half,
    ]
}

/// PowerPoint 16.114 drew a canvas holding one ink alone as though the canvas's box reached
/// 3.3 pt and 0.68 of the pen's width past the ink's strokes on each side
/// (TypeCORE's `testing/powerpoint-probes/undrawn-parts`, `canvas-ink-alone`): the strokes land where
/// its PNGs show them, within 2 px.
#[test]
fn a_canvas_ink_counts_its_strokes_grown_by_its_pen_in_the_box() {
    let readings: serde_json::Value = serde_json::from_slice(&crate::typecore_dir::read(
        "powerpoint-probes/undrawn-parts/readings.json",
    ))
    .expect("the readings parse");
    let boxes = readings["canvas-ink-alone"]["boxes"]
        .as_array()
        .expect("the canvas-ink-alone boxes");
    let cases = [
        ("0 0, 8000 4000", 0.05, (0, 0, 280, 140)),
        ("0 0, 8000 4000", 0.05, (0, 0, 560, 280)),
        ("0 0, 8000 4000", 0.05, (0, 0, 140, 140)),
        ("0 0, 8000 4000", 0.2, (0, 0, 280, 140)),
        ("0 0, 8000 4000", 0.5, (0, 0, 280, 140)),
        ("0 0, 4000 2000", 0.05, (0, 0, 280, 140)),
        ("0 0, 16000 8000", 0.05, (0, 0, 280, 140)),
    ];
    for (i, (trace, width, frame)) in cases.into_iter().enumerate() {
        let ours = drawn_ink(trace, width, frame);
        let theirs: Vec<f64> = boxes[i]["FF0000"]
            .as_array()
            .expect("the ink's box")
            .iter()
            .map(|v| v.as_f64().expect("a pixel"))
            .collect();
        for side in 0..4 {
            assert!(
                (ours[side] - theirs[side]).abs() <= 2.0,
                "slide {}: ours {ours:?}, PowerPoint's {theirs:?}",
                i + 1
            );
        }
    }
}

/// The canvases of one slide read each ink file once, and all of them within one budget: a
/// slide whose canvases name one file many times reads it once and takes each of its traces
/// looked at again off the budget, a file holding more points than the budget is read as far
/// as it goes, and nothing is loaded once it is spent.
#[test]
fn a_slides_canvases_read_each_ink_file_once_within_one_budget() {
    let points: Vec<String> = (0..crate::ink::SLIDE_INK_POINTS + 1000)
        .map(|i| format!("{} {}", i % 8000, i % 4000))
        .collect();
    let frame = (0.0, 0.0, 914_400.0, 457_200.0);
    let small = inkml("0 0, 10 10", 0.05);
    let mut ink = CanvasInk::default();
    let boxes: Vec<_> = (0..20)
        .map(|_| {
            let load = || Some(small.as_bytes());
            ink.part_box("ink/small.xml", load, frame).expect("a box")
        })
        .collect();
    assert!(boxes.iter().all(|b| *b == boxes[0]));
    assert_eq!(ink.parses, 1, "the file is read once");
    // Its two points, and its one trace nineteen times more.
    assert_eq!(ink.budget.points, crate::ink::SLIDE_INK_POINTS - 2 - 19);
    let big = inkml(&points.join(", "), 0.05);
    let load = || Some(big.as_bytes());
    assert!(ink.part_box("ink/big.xml", load, frame).is_some());
    assert_eq!((ink.parses, ink.budget.points), (2, 0));
    let mut loads = 0;
    for path in ["ink/big.xml", "ink/small.xml", "ink/other.xml"] {
        let load = || {
            loads += 1;
            Some(small.as_bytes())
        };
        assert_eq!(ink.part_box(path, load, frame), None, "{path}");
    }
    assert_eq!((loads, ink.parses), (0, 2), "a spent budget loads nothing");
}

/// A slide of twenty canvases naming one ink file larger than the slide's budget reads the
/// file once, its points within the budget, when its frame drawings are collected.
#[test]
fn a_slide_of_canvases_naming_one_large_ink_reads_it_once() {
    let points: Vec<String> = (0..crate::ink::SLIDE_INK_POINTS + 1000)
        .map(|i| format!("{} {}", i % 8000, i % 4000))
        .collect();
    let f = Fixture {
        slide: probe_frame(&ink_pt((0, 0, 280, 140))).repeat(20),
        assets: vec![(
            "ink/ink1.xml".into(),
            inkml(&points.join(", "), 0.05).into_bytes(),
        )],
        slide_rels: vec![Relationship {
            id: "rIdI".into(),
            kind: RelKind::Ink,
            target: RelTarget::Asset("ink/ink1.xml".into()),
        }],
        ..Fixture::default()
    };
    let deck = f.deck();
    let drawings = crate::slide::slide_frame_shapes(&deck, 0).expect("the frames");
    let ink = &drawings.canvas_ink;
    assert_eq!(ink.parses, 1, "the file is read once");
    assert_eq!(ink.budget.points, 0, "within the slide's points");
}
