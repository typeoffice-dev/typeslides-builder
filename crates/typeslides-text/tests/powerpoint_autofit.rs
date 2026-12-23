//! PowerPoint's autofit replayed: every free text box of `testing/powerpoint-probes/autofit`
//! fitted here takes the `fontScale` and `lnSpcReduction` (shrink text on overflow) or the
//! frame (resize shape to fit text) PowerPoint 16.114 saved for it after a text change.
//!
//! PowerPoint set the Latin text in Calibri; the app font set holds Carlito with Calibri's
//! advances under Calibri's name. The CJK lines (Hang, Hans, Hant, Jpan) are set in the
//! app set's Noto Sans CJK faces, whose ideographs and syllables take a full em as
//! PowerPoint's faces do.

use crate::common;

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_font::text_model::{
    Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties, TextRun, TextVerticalType,
    WrapMode,
};
use typecore_font::{Kinsoku, SetFont, font_set_measurer};
use typecore_text::autofit::{FitFrame, NormalFit, ShapeFrame, fit_shape, fit_text};
use typecore_text::body::{Insets, MeasureContext, TextFlow, TextRequest};
use typecore_text::text_block::BlockAnchor;
use typecore_units::Pt;

const EMU_PER_PX: f64 = 9525.0;

/// One case of the probe as PowerPoint saved it after the text change.
struct Reading {
    case: String,
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    font_scale: Option<i32>,
    ln_spc_reduction: Option<i32>,
}

/// The cases as written (`fit`) and as PowerPoint saved them after the change (`edited`).
fn readings(file: &str) -> Vec<(Reading, Reading)> {
    let path = common::root()
        .join("testing/powerpoint-probes/autofit")
        .join(file);
    let source = std::fs::read_to_string(&path).expect("the probe's readings are committed");
    let mut written = BTreeMap::new();
    let mut out = Vec::new();
    for line in source.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 9, "a reading has nine fields: {line:?}");
        let number = |s: &str| s.parse::<i64>().expect("a number");
        let percent = |s: &str| (!s.is_empty()).then(|| s.parse::<i32>().expect("a percent"));
        let reading = Reading {
            case: f[0].to_owned(),
            x: number(f[2]),
            y: number(f[3]),
            cx: number(f[4]),
            cy: number(f[5]),
            font_scale: percent(f[7]),
            ln_spc_reduction: percent(f[8]),
        };
        match f[1] {
            "fit" => {
                written.insert(reading.case.clone(), reading);
            }
            "edited" => {
                let before = written.remove(&reading.case).expect("the case as written");
                out.push((before, reading));
            }
            _ => {}
        }
    }
    out
}

fn ctx() -> MeasureContext<'static> {
    let face = |file: &str, family: &str| SetFont {
        bytes: Arc::new(common::font(file)),
        family: Some(family.to_owned()),
    };
    let measurer = font_set_measurer(&[
        face("Carlito-Regular.ttf", "Calibri"),
        face("NotoSansCJKkr-Regular.otf", "Noto Sans CJK KR"),
        face("NotoSansCJKsc-Regular.otf", "Noto Sans CJK SC"),
        face("NotoSansCJKtc-Regular.otf", "Noto Sans CJK TC"),
        face("NotoSansCJKjp-Regular.otf", "Noto Sans CJK JP"),
    ])
    .expect("the faces measure");
    MeasureContext::new(Box::new(measurer), Kinsoku::default())
}

/// The language, face and text of each script's lines, as `make_decks.py` writes them.
fn script(name: &str) -> (&'static str, &'static str, &'static str) {
    match name {
        "Latn" => ("en-US", "Calibri", "Autofit text line"),
        "Hang" => ("ko-KR", "Noto Sans CJK KR", "자동 맞춤 한국어 문장"),
        "Hans" => ("zh-CN", "Noto Sans CJK SC", "自动调整简体中文句子"),
        "Hant" => ("zh-TW", "Noto Sans CJK TC", "自動調整繁體中文句子"),
        "Jpan" => ("ja-JP", "Noto Sans CJK JP", "自動調整の日本語の文章"),
        other => panic!("no script {other}"),
    }
}

/// The frame a case's box is written with, read from its name the way `make_decks.py`
/// builds it.
fn frame_of(case: &str, stated: NormalFit) -> FitFrame {
    let words: Vec<&str> = case.split(' ').collect();
    // `sp nowrap <text>`: one line of that text, unnumbered, that does not wrap.
    let single = (words[1] == "nowrap").then(|| words[2..].join(" "));
    let (lang, face, text) = script(if single.is_some() { "Latn" } else { words[1] });
    let count = words
        .windows(2)
        .find(|w| w[1] == "lines")
        .map_or(2, |w| w[0].parse().expect("a line count"));
    let after = |key: &str| words.windows(2).find(|w| w[0] == key).map(|w| w[1]);
    let alignment = match after("algn") {
        Some("ctr") => Some(ParagraphAlignment::Ctr),
        Some("r") => Some(ParagraphAlignment::R),
        Some("l") => Some(ParagraphAlignment::L),
        _ => None,
    };
    let count = if single.is_some() { 1 } else { count };
    let paragraphs = (1..=count)
        .map(|i| Paragraph {
            runs: vec![TextRun {
                text: single.clone().unwrap_or_else(|| format!("{text} {i}")),
                properties: RunProperties {
                    font_size: Some(Pt::new(18.0)),
                    font_family: Some(face.to_owned()),
                    font_family_ea: Some(face.to_owned()),
                    lang: Some(lang.to_owned()),
                    ..RunProperties::default()
                },
                field_type: None,
            }],
            properties: ParagraphProperties {
                alignment,
                ..ParagraphProperties::default()
            },
            end_para_run_properties: None,
        })
        .collect();
    let vert = if words.contains(&"mongolianVert") {
        TextVerticalType::MongolianVert
    } else if words.contains(&"wordArtVertRtl") {
        TextVerticalType::WordArtVertRtl
    } else if words.contains(&"wordArtVert") {
        TextVerticalType::WordArtVert
    } else if words.contains(&"eaVert") {
        TextVerticalType::EaVert
    } else if words.contains(&"vert270") {
        TextVerticalType::Vert270
    } else if words.contains(&"vert") {
        TextVerticalType::Vert
    } else {
        TextVerticalType::Horz
    };
    let wrap = if case.contains("wrap none") || single.is_some() {
        WrapMode::None
    } else {
        WrapMode::Square
    };
    let mut request = TextRequest::new(paragraphs, Pt::new(18.0));
    request.insets = Insets {
        left: 91_440.0 / EMU_PER_PX,
        right: 91_440.0 / EMU_PER_PX,
        top: 45_720.0 / EMU_PER_PX,
        bottom: 45_720.0 / EMU_PER_PX,
    };
    request.wrap = wrap == WrapMode::Square;
    request.flow = TextFlow::of(vert);
    request.anchor = match after("anchor") {
        Some("ctr") => BlockAnchor::Centre,
        Some("b") => BlockAnchor::Bottom,
        _ => BlockAnchor::Top,
    };
    request.font_scale = stated.scale();
    request.ln_spc_reduction = stated.reduction();
    FitFrame {
        request,
        vert,
        wrap,
        warped: false,
        geometry: None,
    }
}

fn stated(r: &Reading) -> NormalFit {
    NormalFit {
        font_scale: r.font_scale.unwrap_or(100_000),
        ln_spc_reduction: r.ln_spc_reduction.unwrap_or(0),
    }
}

fn every_reading() -> Vec<(Reading, Reading)> {
    let mut all = readings("readings.tsv");
    all.extend(readings("readings-steps.tsv"));
    all.extend(readings("readings-nowrap.tsv"));
    all.extend(readings("readings-verts.tsv"));
    all.extend(readings("readings-lattice.tsv"));
    all
}

/// Whether a case's line length along its lines is set by something besides autofit: the
/// `fi` ligature PowerPoint draws in "Autofit" (`readings-nowrap.tsv`: "11111111", "A",
/// "MMMM" and "iiii" are their advances to the eighth of a point, "Autofit" 0.175 pt
/// short of them), or the system face PowerPoint
/// stood the CJK columns in (the probe's theme names no East Asian face). Such a case is
/// held to PowerPoint across its lines, and along them to the rule that moves its start by
/// none, half or all of the length it took.
fn length_set_elsewhere(case: &str) -> bool {
    case.contains("wrap none") || case.starts_with("sp nowrap Autofit") || stacked(case)
}

/// Whether a case stacks its characters (`wordArtVert`, `wordArtVertRtl`): each character
/// stands in the cell of the face that draws it, and here that is the app font set's Noto
/// Sans CJK KR (30.4 pt at 18 pt) where PowerPoint drew Malgun Gothic (27.94 pt), so the
/// columns a box holds and its extents are not PowerPoint's. Such a case is held to the
/// rules that move its start only; its extents in PowerPoint's own faces are held by
/// `autofit_need_probe`.
fn stacked(case: &str) -> bool {
    case.contains("wordArtVert")
}

/// How far the start of a box that grew by `delta` across its lines moves, per its anchor:
/// none, half or all of it, mirrored for columns standing from the right edge.
fn across_shift(case: &str, delta: i64) -> i64 {
    let right_standing = ["eaVert", "vert ", "wordArtVertRtl"]
        .iter()
        .any(|v| case.contains(v));
    let (top, bottom) = if right_standing {
        (delta, 0)
    } else {
        (0, delta)
    };
    if case.contains("anchor ctr") {
        delta / 2
    } else if case.contains("anchor b") {
        bottom
    } else {
        top
    }
}

/// How far the start of a box that grew by `delta` along its lines moves, per the first
/// paragraph's alignment, mirrored for `vert270`.
fn along_shift(case: &str, delta: i64) -> i64 {
    let (left, right) = if case.contains("vert270") {
        (delta, 0)
    } else {
        (0, delta)
    };
    if case.contains("algn ctr") {
        delta / 2
    } else if case.contains("algn r") {
        right
    } else {
        left
    }
}

/// Every shrinking box takes the settings PowerPoint saved, from the settings it was
/// written with: Latin and the four CJK scripts alike, rotated, bottom anchored, vertical,
/// a stored 55 % on text that fits growing back to full size, and stated settings off
/// PowerPoint's steps.
#[test]
fn every_shrinking_box_takes_the_settings_powerpoint_saved() {
    let mut ctx = ctx();
    let mut differing = Vec::new();
    let mut checked = 0;
    for (written, edited) in every_reading()
        .into_iter()
        .filter(|(w, _)| w.case.starts_with("norm "))
    {
        let frame = frame_of(&written.case, stated(&written));
        let fit = fit_text(
            &mut ctx,
            &frame,
            (written.cx as f64, written.cy as f64),
            stated(&written),
        );
        checked += 1;
        if fit != stated(&edited) {
            differing.push(format!(
                "{}: {fit:?}, PowerPoint {:?}",
                written.case,
                stated(&edited)
            ));
        }
    }
    assert!(
        checked >= 60,
        "the readings hold the shrinking boxes ({checked})"
    );
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}

/// Every box resizing to its text takes the frame PowerPoint saved: the height of wrapping
/// text, both extents of text that does not wrap, the width across vertical columns; left
/// alone within 5 % over the need; moved per anchor and alignment, about the centre when
/// rotated.
#[test]
fn every_resizing_box_takes_the_frame_powerpoint_saved() {
    let mut ctx = ctx();
    let mut differing = Vec::new();
    let mut checked = 0;
    for (written, edited) in every_reading()
        .into_iter()
        .filter(|(w, _)| w.case.starts_with("sp "))
    {
        let frame = frame_of(&written.case, NormalFit::FULL);
        let before = ShapeFrame {
            x: written.x,
            y: written.y,
            cx: written.cx,
            cy: written.cy,
            rotated: written.case.contains("rot 30"),
        };
        let after = fit_shape(&mut ctx, &frame, before);
        checked += 1;
        let saved = (edited.x, edited.y, edited.cx, edited.cy);
        let got = (after.x, after.y, after.cx, after.cy);
        let vertical = frame.request.flow.runs_down();
        // A start moved by the rule for the length it took: here and in PowerPoint's save.
        let by_rule = |rule: fn(&str, i64) -> i64,
                       (start0, length0): (i64, i64),
                       got: (i64, i64),
                       saved: (i64, i64)| {
            start0 - got.0 == rule(&written.case, got.1 - length0)
                && start0 - saved.0 == rule(&written.case, saved.1 - length0)
        };
        let (x_axis, y_axis) = (
            (
                (written.x, written.cx),
                (after.x, after.cx),
                (edited.x, edited.cx),
            ),
            (
                (written.y, written.cy),
                (after.y, after.cy),
                (edited.y, edited.cy),
            ),
        );
        let (across, along) = if vertical {
            (x_axis, y_axis)
        } else {
            (y_axis, x_axis)
        };
        let across_agrees = if stacked(&written.case) {
            by_rule(across_shift, across.0, across.1, across.2)
        } else {
            across.1 == across.2
        };
        let along_agrees = if length_set_elsewhere(&written.case) {
            by_rule(along_shift, along.0, along.1, along.2)
        } else {
            along.1 == along.2
        };
        let agrees = across_agrees && along_agrees;
        if !agrees {
            differing.push(format!("{}: {got:?}, PowerPoint {saved:?}", written.case));
        }
    }
    assert!(
        checked >= 30,
        "the readings hold the resizing boxes ({checked})"
    );
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}

/// The rectangle's text rectangle is the frame, so a resized frame is the need times
/// `1 + 5/512`: two 18 pt lines need 43.2 pt and the 7.2 pt of insets, 640,080 EMU, and
/// are given 646,331.
#[test]
fn a_resized_rectangle_is_the_need_times_one_and_five_five_hundred_twelfths() {
    // Two lines of 21.6 pt and 7.2 pt of insets, in tenths of a point, at 1,270 EMU each.
    let need = (2 * 216 + 72) * 1_270;
    assert_eq!(need, 640_080);
    assert_eq!(
        (f64::from(need) * (1.0 + 5.0 / 512.0)).round() as i64,
        646_331
    );
}
