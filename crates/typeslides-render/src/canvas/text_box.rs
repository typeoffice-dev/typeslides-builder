//! The picture of a canvas holding a text in its shape's rectangle, compared with what
//! PowerPoint 16.114 drew (`testing/powerpoint-probes/canvas-text-box`, `readings.json`): the
//! text's region passes the box of the elements, and the picture is as large as both.
//!
//! The faces are the app font set's Carlito for Calibri and Liberation Sans for Arial
//! (`$TYPECORE_FONTS`), whose metrics are theirs; the readings are in PowerPoint's own faces,
//! so a size agrees within the tolerance below and not to the pixel.

use typecore_draw::Item;
use typecore_font::{BufferFontResolver, CjkPlatform, FontFace, FontMapping};

use crate::test_support::Fixture;
use crate::{RenderOptions, Rendered, TextFonts, render_slide};
use typecore_render::test_support::drawn::filled;

/// 12700 EMU a point.
const E: i64 = 12_700;

/// How far a size may be from PowerPoint's reading, in px at 300 dpi.
const TOLERANCE: f64 = 5.0;

fn face(name: &str) -> FontFace {
    let dir = typecore_font::env::FONTS.get().map_or_else(
        || std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/fonts")),
        std::path::PathBuf::from,
    );
    let bytes = std::fs::read(dir.join(name))
        .unwrap_or_else(|e| panic!("{name}: {e}; run TypeCORE's scripts/fetch-fonts.py"));
    FontFace::from_bytes(bytes, 0).expect("the face parses")
}

/// What one probe slide's text shape states.
#[derive(Clone)]
struct Text {
    text: &'static str,
    /// `sz`, hundredths of a point.
    size: u32,
    /// The attributes of `a:bodyPr`.
    body: String,
    /// The attributes of `a:pPr`.
    para: &'static str,
    /// The face (`a:latin`); empty for words that state none, which are Arial's.
    face: &'static str,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            text: "Ag",
            size: 2400,
            body: r#"anchor="t""#.to_owned(),
            para: "",
            face: "",
        }
    }
}

impl Text {
    fn insets(mut self, l: f64, t: f64, r: f64, b: f64) -> Self {
        let pt = |v: f64| (v * E as f64).round() as i64;
        self.body += &format!(
            r#" lIns="{}" tIns="{}" rIns="{}" bIns="{}""#,
            pt(l),
            pt(t),
            pt(r),
            pt(b)
        );
        self
    }

    fn xml(&self) -> String {
        let latin = if self.face.is_empty() {
            String::new()
        } else {
            format!(r#"<a:latin typeface="{}"/>"#, self.face)
        };
        format!(
            concat!(
                r#"<a:txSp><a:txBody><a:bodyPr {}/><a:lstStyle/><a:p><a:pPr {}/>"#,
                r#"<a:r><a:rPr lang="en-US" sz="{}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>{}</a:rPr>"#,
                r#"<a:t>{}</a:t></a:r></a:p></a:txBody><a:useSpRect/></a:txSp>"#
            ),
            self.body, self.para, self.size, latin, self.text
        )
    }
}

/// A rectangle of the canvas, `box_pt` as x, y, width and height in points, holding `text`.
fn shape(id: u32, box_pt: (i64, i64, i64, i64), fill: &str, text: Option<&Text>) -> String {
    let (x, y, w, h) = box_pt;
    format!(
        concat!(
            r#"<a:sp><a:nvSpPr><a:cNvPr id="{}" name="R{}"/><a:cNvSpPr/></a:nvSpPr><a:spPr>"#,
            r#"<a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{}"/></a:solidFill>"#,
            r#"<a:ln><a:noFill/></a:ln></a:spPr>{}</a:sp>"#
        ),
        id,
        id,
        x * E,
        y * E,
        w * E,
        h * E,
        fill,
        text.map(Text::xml).unwrap_or_default()
    )
}

/// A frame, 288 by 144 pt at 100, 100 pt, showing a canvas holding `shapes`.
fn frame_xml(shapes: &str) -> String {
    format!(
        concat!(
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
            r#"<p:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></p:xfrm>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas">"#,
            r#"<lc:lockedCanvas xmlns:lc="http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas">"#,
            r#"<a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr/></a:nvGrpSpPr>"#,
            r#"<a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/><a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/></a:xfrm></a:grpSpPr>"#,
            r#"{}</lc:lockedCanvas></a:graphicData></a:graphic></p:graphicFrame>"#,
        ),
        100 * E,
        100 * E,
        288 * E,
        144 * E,
        288 * E,
        144 * E,
        288 * E,
        144 * E,
        shapes
    )
}

/// A slide whose one frame shows a canvas holding `shapes`.
fn render_canvas(shapes: &str) -> Rendered {
    let frame = frame_xml(shapes);
    let mut resolver = BufferFontResolver::new();
    resolver.insert("Calibri", face("Carlito-Regular.ttf"));
    resolver.insert("Arial", face("LiberationSans-Regular.ttf"));
    let mapping = FontMapping::new();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: &resolver,
            mapping: &mapping,
            platform: CjkPlatform::Other,
        }),
        ..RenderOptions::default()
    };
    let fixture = Fixture {
        slide: frame,
        ..Fixture::default()
    };
    render_slide(&fixture.deck(), 0, &options).expect("a slide")
}

/// The size in px at 300 dpi of the picture of a canvas holding `shapes`: the group's scale
/// onto a 288 by 144 pt frame says it.
fn picture(shapes: &str) -> (f64, f64) {
    let drawn = render_canvas(shapes);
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
    // The frame is 288 by 144 pt, 384 by 192 px at 96 dpi.
    (384.0 / m[0] * 300.0 / 96.0, 192.0 / m[3] * 300.0 / 96.0)
}

/// The sizes PowerPoint made of the probe's pictures, by set and case.
fn reading(set: &str, case: &str) -> (f64, f64) {
    let readings: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../testing/powerpoint-probes/canvas-text-box/readings.json"
    ))
    .expect("the readings");
    let px = readings[set]
        .as_array()
        .and_then(|cases| cases.iter().find(|c| c["case"] == case))
        .unwrap_or_else(|| panic!("no case {case} in {set}"))["px"]
        .clone();
    (px[0].as_f64().unwrap(), px[1].as_f64().unwrap())
}

const AT0: (i64, i64, i64, i64) = (0, 0, 144, 72);
const AT1: (i64, i64, i64, i64) = (72, 36, 144, 72);

fn check(set: &str, case: &str, shapes: &str) {
    check_within(set, case, shapes, TOLERANCE);
}

fn check_within(set: &str, case: &str, shapes: &str, tolerance: f64) {
    let (w, h) = picture(shapes);
    let (rw, rh) = reading(set, case);
    assert!(
        (w - rw).abs() <= tolerance && (h - rh).abs() <= tolerance,
        "{set} / {case}: {w:.1} x {h:.1} against PowerPoint's {rw} x {rh}"
    );
}

fn zero() -> Text {
    Text::default().insets(0.0, 0.0, 0.0, 0.0)
}

/// The text's region passes the shape's rectangle on the left and above by the text's size
/// less the insets, and never when an inset is as large.
#[test]
fn a_texts_region_passes_the_box_by_its_size_less_the_insets() {
    let at = |text: &Text| shape(3, AT1, "4472C4", Some(text));
    let base = Text::default();
    check(
        "first",
        "origin, no text shape",
        &shape(3, AT0, "4472C4", None),
    );
    check(
        "first",
        "origin, 24 pt Ag, default insets",
        &shape(3, AT0, "4472C4", Some(&base)),
    );
    check(
        "first",
        "offset 72/36, 24 pt Ag, default insets",
        &at(&base),
    );
    check("first", "offset 72/36, all insets 0", &at(&zero()));
    check(
        "first",
        "offset 72/36, lIns 14.4",
        &at(&Text {
            body: r#"anchor="t" lIns="182880""#.into(),
            ..base.clone()
        }),
    );
    check(
        "first",
        "offset 72/36, lIns 28.8",
        &at(&Text {
            body: r#"anchor="t" lIns="365760""#.into(),
            ..base.clone()
        }),
    );
    check(
        "first",
        "offset 72/36, tIns 14.4",
        &at(&Text {
            body: r#"anchor="t" tIns="182880""#.into(),
            ..base.clone()
        }),
    );
    check(
        "first",
        "offset 72/36, rIns 14.4",
        &at(&Text {
            body: r#"anchor="t" rIns="182880""#.into(),
            ..base.clone()
        }),
    );
    check(
        "first",
        "offset 72/36, bIns 14.4",
        &at(&Text {
            body: r#"anchor="t" bIns="182880""#.into(),
            ..base.clone()
        }),
    );
    check(
        "first",
        "offset 72/36, no text shape",
        &shape(3, AT1, "4472C4", None),
    );
}

/// The region grows with the text's size. A text taller than its shape (48 and 72 pt in a 72 pt
/// shape) is read to within a larger tolerance: PowerPoint's region there is 2.10 to 2.13 times
/// the text's size tall, against 2.07 here.
#[test]
fn a_texts_region_grows_with_its_size() {
    for (size, case) in [
        (800, "8 pt Ag, insets 0"),
        (1200, "12 pt Ag, insets 0"),
        (1800, "18 pt Ag, insets 0"),
        (3200, "32 pt Ag, insets 0"),
        (4000, "40 pt Ag, insets 0"),
        (4800, "48 pt Ag, insets 0"),
        (7200, "72 pt Ag, insets 0"),
    ] {
        let tolerance = if size >= 4800 {
            3.0 * TOLERANCE
        } else {
            TOLERANCE
        };
        check_within(
            "size",
            case,
            &shape(3, AT1, "4472C4", Some(&Text { size, ..zero() })),
            tolerance,
        );
    }
}

/// Alignment and anchor say which sides the region passes: a centred text passes none
/// across, a bottom-anchored one passes below.
#[test]
fn alignment_and_anchor_say_which_sides_the_region_passes() {
    let at = |text: Text| shape(3, AT1, "4472C4", Some(&text));
    let anchored = |anchor: &str| Text {
        body: format!(r#"anchor="{anchor}" lIns="0" tIns="0" rIns="0" bIns="0""#),
        ..Text::default()
    };
    check(
        "size",
        "24 pt Ag, anchor ctr, insets 0",
        &at(anchored("ctr")),
    );
    check("size", "24 pt Ag, anchor b, insets 0", &at(anchored("b")));
    check(
        "size",
        "24 pt Ag, algn r, insets 0",
        &at(Text {
            para: r#"algn="r""#,
            ..zero()
        }),
    );
    check(
        "size",
        "24 pt Ag, algn ctr, insets 0",
        &at(Text {
            para: r#"algn="ctr""#,
            ..zero()
        }),
    );
    check(
        "size",
        "24 pt W, insets 0",
        &at(Text {
            text: "W",
            ..zero()
        }),
    );
    check(
        "size",
        "24 pt AgAgAg, insets 0",
        &at(Text {
            text: "AgAgAg",
            ..zero()
        }),
    );
}

/// The region passes the box of other elements too: a text at a corner of a larger shape
/// passes the larger box on the sides it reaches.
#[test]
fn a_region_passes_the_box_of_the_other_elements_where_it_reaches_out() {
    let back = shape(4, (0, 0, 288, 144), "ED7D31", None);
    let small = |x: i64, y: i64, algn: &'static str, anchor: &str| {
        let text = Text {
            body: format!(r#"anchor="{anchor}" lIns="0" tIns="0" rIns="0" bIns="0""#),
            para: algn,
            ..Text::default()
        };
        format!("{back}{}", shape(3, (x, y, 72, 36), "4472C4", Some(&text)))
    };
    let l = r#"algn="l""#;
    let r = r#"algn="r""#;
    check(
        "corner",
        "72x36 shape at top left, l aligned, anchor t",
        &small(0, 0, l, "t"),
    );
    check(
        "corner",
        "72x36 shape at top right, l aligned, anchor t",
        &small(216, 0, l, "t"),
    );
    check(
        "corner",
        "72x36 shape at bottom left, l aligned, anchor t",
        &small(0, 108, l, "t"),
    );
    check(
        "corner",
        "72x36 shape at bottom right, l aligned, anchor t",
        &small(216, 108, l, "t"),
    );
    check(
        "corner",
        "72x36 shape at top right, r aligned, anchor t",
        &small(216, 0, r, "t"),
    );
    check(
        "corner",
        "72x36 shape at bottom left, l aligned, anchor b",
        &small(0, 108, l, "b"),
    );
    check(
        "corner",
        "72x36 shape at bottom right, r aligned, anchor b",
        &small(216, 108, r, "b"),
    );
}

/// The elements stand where the grown picture puts them: the box of the picture starts where the
/// region does, so an element is moved in by the part of the region that passes its own left
/// and top, and everything is scaled onto the frame by the picture's size.
#[test]
fn the_elements_stand_where_the_grown_picture_puts_them() {
    let shapes = shape(3, AT1, "4472C4", Some(&zero()));
    let drawn = render_canvas(&shapes);
    let (w, h) = picture(&shapes);
    // px at 96 dpi: the picture, the frame (288 by 144 pt at 100, 100 pt) and the margin.
    let (w, h) = (w * 96.0 / 300.0, h * 96.0 / 300.0);
    let margin = 4.0 * 96.0 / 300.0;
    let (frame_x, frame_y, frame_w, frame_h) = (100.0 * 4.0 / 3.0, 100.0 * 4.0 / 3.0, 384.0, 192.0);
    // The shape is 144 by 72 pt (192 by 96 px); the region passes its left and top by what the
    // picture holds beyond it.
    let (past_left, past_top) = (w - margin - 192.0, h - margin - 96.0);
    assert!(past_left > 10.0 && past_top > 5.0, "{past_left} {past_top}");
    let found = filled(&drawn.list.items, "4472C4");
    assert_eq!(found.len(), 1);
    let b = found[0].bounds;
    let (sx, sy) = (frame_w / w, frame_h / h);
    assert!(
        (b.x - (frame_x + past_left * sx)).abs() < 0.05,
        "{} against {}",
        b.x,
        frame_x + past_left * sx
    );
    assert!(
        (b.y - (frame_y + past_top * sy)).abs() < 0.05,
        "{} against {}",
        b.y,
        frame_y + past_top * sy
    );
    assert!((b.width - 192.0 * sx).abs() < 0.05 && (b.height - 96.0 * sy).abs() < 0.05);
}

/// The shapes whose text lies in their rectangle are found among the converted elements by their
/// place: after a shape whose text has a rectangle of its own gains a shape for that text, and
/// beside a text shape standing alone, which draws nothing.
#[test]
fn the_shapes_with_their_text_in_the_rectangle_are_found_by_place() {
    use typeslides_model::canvas::{elements, rect_text_indices};
    use typeslides_model::schema::p;

    let own = concat!(
        r#"<a:txSp><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>own</a:t></a:r></a:p></a:txBody>"#,
        r#"<a:xfrm><a:off x="0" y="0"/><a:ext cx="952500" cy="476250"/></a:xfrm></a:txSp>"#
    );
    let shapes = format!(
        "{}{}{}{}",
        shape(3, AT0, "4472C4", None).replace("</a:sp>", &format!("{own}</a:sp>")),
        shape(4, AT1, "ED7D31", Some(&Text::default())),
        Text::default().xml(),
        shape(5, AT0, "FFFFFF", None),
    );
    let frame: p::GraphicalObjectFrame = crate::test_support::xml(&frame_xml(&shapes));
    let canvas = super::canvas(&frame).expect("a canvas");
    let converted = elements(canvas);
    let found = rect_text_indices(canvas);
    assert_eq!(found.len(), 1, "{found:?}");
    let Some(p::GroupShapeChoiceChoice::Sp(s)) = converted.get(found[0]) else {
        panic!("a shape at {found:?}");
    };
    let name = s
        .nv_sp_pr
        .as_deref()
        .and_then(|n| n.c_nv_pr.as_ref())
        .and_then(|c| c.name.clone());
    assert!(s.tx_body.is_some(), "{name:?}");
    assert_eq!(name.as_deref(), Some("R4"));
}
