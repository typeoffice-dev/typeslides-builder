//! The queries over a committed deck: `check`, `describe_deck`, `layout_report` and
//! `apply_edit` on the quarterly deck.

use crate::common;

use std::path::Path;

use typecore_doc::Files;
use typecore_lang::AuthoringUnit;
use typecore_lang::QueryError;
use typeslides_doc::{Code, ENTRY, Measured, Severity, SourceEdit, read_folder};
use typeslides_lang::{EditRequest, apply_edit, built, check, describe_deck, layout_report, run};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

use common::app_fonts;

const PLAN: &str = "slides/plan.tsx";
const SUMMARY: &str = "slides/summary.tsx";

/// The quarterly deck with one replacement in one file.
fn replaced(file: &str, from: &str, to: &str) -> Files {
    let mut files = quarterly();
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    assert!(text.contains(from), "{from} is not in {file}");
    files.insert(file.into(), text.replacen(from, to, 1).into_bytes());
    files
}

/// The edit that replaces the first `from` in `file` with `to`, as a range.
fn edit(files: &Files, file: &str, from: &str, to: &str) -> SourceEdit {
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    let at = text.find(from).expect("the text is in the file");
    let position = |offset: usize| {
        let before = &text[..offset];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = before[line_start..].encode_utf16().count() + 1;
        (line as u32, column as u32)
    };
    let (line, column) = position(at);
    let (end_line, end_column) = position(at + from.len());
    SourceEdit {
        file: file.into(),
        line,
        column,
        end_line,
        end_column,
        text: to.into(),
        create: false,
        delete: false,
    }
}

#[test]
fn a_deck_that_builds_reports_only_how_it_was_measured() {
    let report = check(&quarterly(), ENTRY, None);
    assert!(report.passes(), "{report:#?}");
    assert_eq!((report.errors, report.warnings, report.infos), (0, 0, 1));
    assert_eq!(report.diagnostics[0].code, Code::LayoutEstimated);
    assert_eq!(report.measured, Measured::Estimate);
    let measured = check(&quarterly(), ENTRY, Some(&app_fonts()));
    assert_eq!(measured.measured, Measured::Faces);
    // Measured in faces, the review names the families the app font set holds no face
    // of, whose metrics break the deck's text the same way.
    assert!(measured.passes(), "{measured:#?}");
    assert!(
        measured
            .diagnostics
            .iter()
            .all(|d| d.code == Code::FontSubstituted && d.severity == Severity::Warning),
        "{measured:#?}"
    );
}

#[test]
fn a_deck_that_does_not_build_reports_every_error_with_its_element() {
    let files = replaced(
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<Title colour=\"red\">다음 분기 계획</Title>",
    );
    let report = check(&files, ENTRY, None);
    assert!(!report.passes());
    assert_eq!(report.errors, 1, "{report:#?}");
    let d = report
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
        .expect("the error");
    assert_eq!(d.code, Code::PropUnknown);
    let json = serde_json::to_value(&report).expect("serializes");
    assert_eq!(
        json["diagnostics"][0]["element"]["path"],
        "Presentation[0]/Section[2]/Slide[\"plan\"]/Title[0]",
        "{json:#}"
    );
    // A query that reads the built deck says why it has nothing to read.
    assert!(matches!(
        built(run(&files, ENTRY, None)),
        Err(QueryError::NotBuilt { .. })
    ));
}

#[test]
fn an_engine_failure_with_no_code_is_reported_as_a_failure() {
    let files = replaced(
        PLAN,
        "export default function Plan() {",
        "export default function Plan() {\n  throw new Error(\"stop\");",
    );
    let report = check(&files, ENTRY, None);
    assert!(!report.passes());
    assert!(
        report
            .failure
            .as_deref()
            .is_some_and(|f| f.contains("stop")),
        "{report:#?}"
    );
}

#[test]
fn the_deck_context_states_the_size_theme_layouts_and_slides() {
    let files = quarterly();
    let (built, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let context = describe_deck(&built, &tree, &files, None);
    assert_eq!(context.unit, AuthoringUnit::Cm);
    let size = context.slide_size.expect("a slide size");
    assert_eq!((size.width, size.height), (33.867, 19.05));
    let master = &context.masters[0];
    assert_eq!(master.id, "corporate");
    let accent1 = master
        .theme
        .colors
        .iter()
        .find(|c| c.slot == "accent1")
        .expect("accent1");
    assert_eq!(accent1.hex.as_deref(), Some("1F4E79"));
    assert_eq!(master.theme.heading_fonts[0].typeface, "Calibri Light");
    let layout = &master.layouts[0];
    assert_eq!(layout.id, "title-content");
    assert_eq!(layout.kind.as_deref(), Some("obj"));
    // A layout placeholder stating no box takes its master's.
    let body = layout
        .placeholders
        .iter()
        .find(|p| p.kind == "body")
        .expect("the body placeholder");
    assert_eq!(body.idx, Some(1));
    let frame = body.frame.expect("the inherited box");
    assert_eq!((frame.x, frame.y, frame.width), (1.27, 4.45, 31.33));
    let plan = context
        .slides
        .iter()
        .find(|s| s.key == "plan")
        .expect("the plan slide");
    assert_eq!(plan.layout, "title-content");
    assert_eq!(plan.title.as_deref(), Some("다음 분기 계획"));
    assert!(plan.placeholders.iter().any(|p| p.kind == "title"));
}

#[test]
fn the_measured_fonts_name_the_face_a_theme_font_was_measured_in() {
    let (files, fonts) = (quarterly(), app_fonts());
    let (built, tree) = built(run(&files, ENTRY, Some(&fonts))).expect("the deck builds");
    let context = describe_deck(&built, &tree, &files, Some(&fonts));
    let body = &context.masters[0].theme.body_fonts[0];
    assert_eq!(body.typeface, "Calibri");
    assert_eq!(body.measured_in.as_deref(), Some("Carlito"), "{context:#?}");
}

#[test]
fn a_slide_counts_the_diagnostics_of_its_elements() {
    // An unpaired placeholder is a warning: the deck still builds.
    let mut files = replaced(
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<Title>다음 분기 계획</Title>\n      <Shape key=\"odd\" placeholder={{ type: \"pic\", idx: 40 }} />",
    );
    let plan = String::from_utf8(files[PLAN].clone()).expect("UTF-8");
    files.insert(
        PLAN.into(),
        plan.replacen("import { SmartArt,", "import { Shape, SmartArt,", 1)
            .into_bytes(),
    );
    let (built, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let context = describe_deck(&built, &tree, &files, None);
    let count = |key: &str| {
        context
            .slides
            .iter()
            .find(|s| s.key == key)
            .map(|s| s.diagnostics)
    };
    assert_eq!(count("plan"), Some(1), "{:#?}", built.diagnostics);
    assert_eq!(count("cover"), Some(0));
}

/// The quarterly deck with a row of two text boxes laid out on the plan slide.
fn with_row() -> Files {
    let mut files = replaced(
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<Title>다음 분기 계획</Title>\n      <Box key=\"row\" position=\"absolute\" inset=\"12cm auto auto 1cm\" width=\"20cm\" flexDirection=\"row\" gap=\"1cm\">\n        <TextBox key=\"left\" flexGrow={1}>왼쪽</TextBox>\n        <TextBox key=\"right\" flexGrow={1}>오른쪽</TextBox>\n      </Box>",
    );
    let plan = String::from_utf8(files[PLAN].clone()).expect("UTF-8");
    files.insert(
        PLAN.into(),
        plan.replacen("import { SmartArt,", "import { Box, TextBox, SmartArt,", 1)
            .into_bytes(),
    );
    files
}

#[test]
fn the_layout_report_gives_frames_in_the_authoring_unit_and_emu() {
    let files = with_row();
    let (built, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let report = layout_report(&built, &tree, &files, None);
    assert_eq!(report.unit, AuthoringUnit::Cm);
    assert_eq!(report.measured, Measured::Estimate);
    let plan = report
        .slides
        .iter()
        .find(|s| s.key == "plan")
        .expect("the plan slide");
    let element = |key: &str| {
        plan.elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} in {plan:#?}"))
    };
    let frame = |key: &str| element(key).frame.expect("a frame");
    let (left, right) = (frame("left"), frame("right"));
    // The row starts 1cm in and 12cm down and its two columns fill its 20cm with the
    // 1cm gap between them.
    assert_eq!((left.x, left.y), (1.0, 12.0));
    assert_eq!(left.emu.x, 360_000);
    assert_eq!(right.emu.x, left.emu.x + left.emu.cx + 360_000);
    assert_eq!(left.emu.cx + right.emu.cx + 360_000, 7_200_000);
    assert_eq!(left.width, AuthoringUnit::Cm.of(left.emu.cx));
    assert_eq!(element("left").placed_by, "layout");
    let text = element("left").text.as_ref().expect("its text");
    assert_eq!((text.lines, text.excerpt.as_str()), (1, "왼쪽"));
    let json = serde_json::to_value(&report).expect("serializes");
    assert!(
        json["slides"][0]["elements"][0].get("frame").is_some(),
        "{json:#}"
    );
}

#[test]
fn an_edit_that_brings_in_an_error_is_refused_and_one_that_does_not_is_kept() {
    let files = quarterly();
    let bad = edit(&files, PLAN, "<Title>", "<Title colour=\"red\">");
    let (outcome, kept) = apply_edit(&files, ENTRY, None, &EditRequest::source(vec![bad]), None)
        .expect("the edit applies");
    assert!(!outcome.accepted);
    assert_eq!(outcome.changed, [PLAN]);
    assert_eq!(outcome.refused_by.len(), 1, "{outcome:#?}");
    assert_eq!(outcome.refused_by[0].code, Code::PropUnknown);
    assert!(kept.is_none());

    let good = edit(&files, PLAN, "다음 분기 계획", "내년 계획");
    let (outcome, kept) = apply_edit(&files, ENTRY, None, &EditRequest::source(vec![good]), None)
        .expect("the edit applies");
    assert!(outcome.accepted, "{outcome:#?}");
    let kept = kept.expect("the edited files");
    assert!(
        String::from_utf8(kept[PLAN].clone())
            .expect("UTF-8")
            .contains("<Title>내년 계획</Title>")
    );
}

#[test]
fn a_check_reports_the_review_after_the_build() {
    // Dark text on the dark filled box stands under the contrast threshold.
    let files = replaced(
        "slides/motion.tsx",
        r#"<R color={{ scheme: "bg1" }}>채우기 있음</R>"#,
        "채우기 있음",
    );
    let report = check(&files, ENTRY, None);
    let low: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::ContrastLow)
        .collect();
    assert_eq!(low.len(), 1, "{report:#?}");
    assert_eq!(
        low[0].source.as_ref().map(|s| s.file.as_str()),
        Some("slides/motion.tsx")
    );
    assert_eq!(report.warnings, 1);
}

#[test]
fn an_error_the_deck_already_had_does_not_refuse_an_edit() {
    let files = replaced(
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<Title colour=\"red\">다음 분기 계획</Title>",
    );
    // A line added above the mistake moves it down without changing it.
    let above = edit(
        &files,
        PLAN,
        "      <Title colour",
        "      {/* a note */}\n      <Title colour",
    );
    let (outcome, _) = apply_edit(&files, ENTRY, None, &EditRequest::source(vec![above]), None)
        .expect("the edit applies");
    assert!(outcome.accepted, "{outcome:#?}");
    assert!(!outcome.check.passes());
}

#[test]
fn a_measured_overflow_refuses_an_edit_in_an_authored_module_only() {
    let fonts = app_fonts();
    let long = format!(
        "items={{[{}]}}",
        (0..30)
            .map(|i| format!("\"항목 {i}: 줄을 채우는 문장\""))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let from = "items={[\"매출 12% 증가\", { text: \"신규 고객\", items: [\"국내 40곳\", \"해외 12곳\"] }, \"재고 회전 개선\"]}";
    let files = quarterly();
    let overflow = edit(&files, SUMMARY, from, &long);
    let (outcome, kept) = apply_edit(
        &files,
        ENTRY,
        Some(&fonts),
        &EditRequest::source(vec![overflow]),
        None,
    )
    .expect("the edit applies");
    assert!(!outcome.accepted, "{outcome:#?}");
    assert!(kept.is_none());
    assert!(
        outcome
            .refused_by
            .iter()
            .all(|d| d.code == Code::LayoutOverflow && d.measured == Some(Measured::Faces)),
        "{:#?}",
        outcome.refused_by
    );
    assert!(!outcome.refused_by.is_empty());

    // The same edit in a module the import marker makes imported is kept, the overflow
    // reported.
    let marked = replaced(SUMMARY, "import {", "// typecore: imported\nimport {");
    let overflow = edit(&marked, SUMMARY, from, &long);
    let (outcome, kept) = apply_edit(
        &marked,
        ENTRY,
        Some(&fonts),
        &EditRequest::source(vec![overflow]),
        None,
    )
    .expect("the edit applies");
    assert!(outcome.accepted, "{:#?}", outcome.refused_by);
    assert!(kept.is_some());
    assert!(
        outcome
            .check
            .diagnostics
            .iter()
            .any(|d| d.code == Code::LayoutOverflow)
    );
}
