//! `typeslides batch` (`docs/design/deck-inputs.md`, 「일괄 생성」): one file for each row of a data
//! file, each checked first by one incremental build of the row's variables.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::DocumentFaces;
use typecore_doc::{Files, is_module};
use typecore_lang::AuthoringUnit;
use typecore_lang::batch::{
    BatchOptions, BatchReport, BatchSink, Cell, FileOutcome, OutputFormat, RangeKind, Ranges,
    RowDiagnostic, RowReport, RowStatus, SheetProblem, holds_rows, prepare, range_kind,
    read_ranges, read_table, sheet_range,
};
use typecore_registry::batch::BatchExisting;
use typeslides_doc::{
    CONFIG, Code, ENTRY, Severity, VariantSelection, export_pptx, export_variant, read_folder,
    write_pptx,
};
use typeslides_lang::{SLIDES_LANG, batch, batch_format, batch_run};
use typeslides_registry::batch::{BATCH, BatchFormat};

use common::app_fonts;

/// Files in memory: what the output folder holds.
#[derive(Default)]
struct Memory {
    files: BTreeMap<String, Vec<u8>>,
}

impl BatchSink for Memory {
    fn exists(&mut self, file: &str) -> bool {
        self.files.contains_key(file)
    }

    fn write(
        &mut self,
        file: &str,
        format: OutputFormat,
        built: &Built,
        _: &Files,
        _: &mut DocumentFaces,
    ) -> Result<(), String> {
        assert_eq!(
            batch_format(format),
            Some(BatchFormat::Pptx),
            "the test writes PPTX"
        );
        let bytes = write_pptx(built).map_err(|e| e.to_string())?.bytes;
        self.files.insert(file.to_string(), bytes);
        Ok(())
    }
}

const VARIABLES: &str = "variables.ts";
const DATA: &str = "data/고객.csv";

/// The `new` deck with a cover that reads two variables and a second slide that reads none.
fn deck() -> Files {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/eval/decks/new");
    let mut files = read_folder(&dir).expect("the new deck reads");
    files.insert(
        CONFIG.into(),
        br#"{ "variables": "variables.ts" }"#.to_vec(),
    );
    files.insert(
        VARIABLES.into(),
        concat!(
            "/** @variable {\"label\":\"Client\",\"kind\":\"text\"} */\n",
            "export const client = \"Default Co\";\n",
            "/** @variable {\"label\":\"Date\",\"kind\":\"date\",\"format\":\"yyyy-M-d\",\"date\":\"2026-10-17\"} */\n",
            "export const when = \"2026-10-17\";\n",
            "/** @variable {\"label\":\"Amount\",\"kind\":\"number\"} */\n",
            "export const amount = 1;\n",
        )
        .as_bytes()
        .to_vec(),
    );
    files.insert(
        "slides/cover.tsx".into(),
        concat!(
            "import { CenteredTitle, Slide, Subtitle } from \"@typeslides/components\";\n",
            "import { client, when } from \"../variables\";\n\n",
            "export default function Cover() {\n",
            "  return (\n",
            "    <Slide layout=\"title\" key=\"cover\">\n",
            "      <CenteredTitle>{client}</CenteredTitle>\n",
            "      <Subtitle>{when}</Subtitle>\n",
            "    </Slide>\n",
            "  );\n",
            "}\n",
        )
        .as_bytes()
        .to_vec(),
    );
    files.insert(
        "slides/body.tsx".into(),
        concat!(
            "import { CenteredTitle, Slide } from \"@typeslides/components\";\n\n",
            "export default function Body() {\n",
            "  return (\n",
            "    <Slide layout=\"title\" key=\"body\">\n",
            "      <CenteredTitle>Static</CenteredTitle>\n",
            "    </Slide>\n",
            "  );\n",
            "}\n",
        )
        .as_bytes()
        .to_vec(),
    );
    let entry = String::from_utf8(files[ENTRY].clone()).expect("UTF-8");
    let entry = entry
        .replace(
            "import Cover from \"./slides/cover\";",
            "import Cover from \"./slides/cover\";\nimport Body from \"./slides/body\";",
        )
        .replace("<Cover />", "<Cover />\n      <Body />");
    files.insert(ENTRY.into(), entry.into_bytes());
    files
}

const SETTINGS: &str = r#"{
  "rows": { "file": "data/고객.csv", "key": "회사명" },
  "variables": { "client": "회사명", "when": { "column": "일자", "format": "yyyy-mm-dd" } },
  "name": "{회사명} 제안서",
  "out": "../분기 파일"
}"#;

const CUSTOMERS: &str = "회사명,일자,매출\n한빛상사,2026-10-01,1200\n미래물산,2026/11/15,980\n\"새, 별\",2026. 12. 3.,40\n";

/// The deck with the batch settings and the data.
fn with_settings(settings: &str, data: &str) -> Files {
    let mut files = deck();
    files.insert(BATCH.into(), settings.as_bytes().to_vec());
    files.insert(DATA.into(), data.as_bytes().to_vec());
    files
}

fn run_with(files: &Files, options: &BatchOptions) -> (BatchReport, Memory) {
    let fonts = app_fonts();
    let mut sink = Memory::default();
    let report = batch(files, Some(&fonts), options, &mut sink);
    (report, sink)
}

fn run(files: &Files) -> (BatchReport, Memory) {
    run_with(files, &BatchOptions::default())
}

/// The run that checks every row and writes nothing.
fn check(files: &Files) -> BatchReport {
    let options = BatchOptions {
        check: true,
        ..BatchOptions::default()
    };
    let (report, sink) = run_with(files, &options);
    assert!(sink.files.is_empty(), "a check writes nothing");
    report
}

/// The finding of `code` among a row's.
fn found(row: &RowReport, code: Code) -> &Arc<RowDiagnostic> {
    row.diagnostics
        .iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("no {code} in {row:#?}"))
}

/// The codes the settings problems carry.
fn problem_codes(report: &BatchReport) -> Vec<Code> {
    report.problems.iter().map(|d| d.code).collect()
}

#[test]
fn each_row_makes_the_file_a_full_build_of_its_values_makes() {
    let files = with_settings(SETTINGS, CUSTOMERS);
    let (report, sink) = run(&files);
    assert!(report.complete(), "{report:#?}");
    let names: Vec<&str> = sink.files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "미래물산 제안서.pptx",
            "새, 별 제안서.pptx",
            "한빛상사 제안서.pptx"
        ]
    );
    let fonts = app_fonts();
    for (file, client, date) in [
        ("한빛상사 제안서.pptx", "한빛상사", "2026-10-01"),
        ("미래물산 제안서.pptx", "미래물산", "2026-11-15"),
        ("새, 별 제안서.pptx", "새, 별", "2026-12-03"),
    ] {
        let mut full = deck();
        let module = String::from_utf8(full[VARIABLES].clone()).expect("UTF-8");
        let module = module
            .replace("\"Default Co\"", &format!("\"{client}\""))
            .replace("\"2026-10-17\";", &format!("\"{date}\";"));
        full.insert(VARIABLES.into(), module.into_bytes());
        let expected = export_pptx(&full, ENTRY, Some(&fonts)).expect("the row's deck builds");
        assert!(
            sink.files[file] == expected,
            "{file} differs from a full build of its row"
        );
    }
    let (again, second) = run(&files);
    assert_eq!(again, report, "the same input gives the same report");
    assert!(second.files == sink.files, "and the same files");
}

/// A run stepped one row at a time counts its rows as it goes and ends with the report and the
/// files of the run made in one call: what a window showing the run's progress steps through.
#[test]
fn a_run_stepped_row_by_row_reports_its_progress_and_ends_as_one_call_does() {
    let files = with_settings(SETTINGS, CUSTOMERS);
    let (whole, made) = run(&files);
    let fonts = app_fonts();
    let mut run = batch_run(&files, Some(&fonts), &BatchOptions::default())
        .unwrap_or_else(|report| panic!("the run starts: {report:#?}"));
    let mut sink = Memory::default();
    assert_eq!(run.progress(), (0, 3));
    let mut rows = Vec::new();
    while let Some(row) = run.step(&mut sink) {
        rows.push(row);
        assert_eq!(run.progress(), (rows.len(), 3));
        assert_eq!(sink.files.len(), rows.len(), "a step writes its row's file");
    }
    assert_eq!(run.finish(rows), whole);
    assert!(sink.files == made.files);
}

/// A run stopped between two rows leaves the files of the rows done and reports those alone.
#[test]
fn a_run_stopped_between_rows_reports_the_rows_done() {
    let files = with_settings(SETTINGS, CUSTOMERS);
    let (whole, _) = run(&files);
    let fonts = app_fonts();
    let mut run = batch_run(&files, Some(&fonts), &BatchOptions::default())
        .unwrap_or_else(|report| panic!("the run starts: {report:#?}"));
    let mut sink = Memory::default();
    let first = run.step(&mut sink).expect("a row");
    let report = run.finish(vec![first]);
    assert_eq!(report.rows[..], whole.rows[..1]);
    assert_eq!((report.written, sink.files.len()), (1, 1));
}

/// What a screen previewing a row builds: the variables module with the row's values, a value
/// that does not go in left as the document has it and named.
#[test]
fn a_rows_module_holds_its_values_and_names_the_ones_that_do_not_go_in() {
    let settings = SETTINGS.replace(
        "\"client\": \"회사명\"",
        "\"client\": \"회사명\", \"amount\": \"매출\"",
    );
    let data = "회사명,일자,매출\n한빛상사,2026-10-01,1200\n미래물산,2026-11-15,많음\n";
    let prepared = prepare(
        &SLIDES_LANG,
        &with_settings(&settings, data),
        &BatchOptions::default(),
    )
    .expect("the settings read");
    let module = |row: usize| {
        prepared
            .row_module(&prepared.table.rows[row])
            .expect("the settings map variables")
    };
    let good = module(0);
    assert_eq!(good.path, VARIABLES);
    assert!(good.problems.is_empty(), "{:?}", good.problems);
    assert!(good.text.contains("export const client = \"한빛상사\";"));
    assert!(good.text.contains("export const amount = 1200;"));
    let bad = module(1);
    assert!(bad.text.contains("export const client = \"미래물산\";"));
    assert!(bad.text.contains("export const amount = 1;"));
    let named: Vec<_> = bad.problems.iter().map(|d| d.code).collect();
    assert_eq!(named, [Code::BatchValueType]);
}

#[test]
fn a_row_writes_only_the_slides_its_values_reach() {
    let (report, _) = run(&with_settings(SETTINGS, CUSTOMERS));
    // The first row builds both slides; each later row builds the cover and takes the
    // second slide, which reads no variable, from the row before.
    assert_eq!(
        (report.work.parts_built, report.work.parts_reused),
        (4, 2),
        "{:?}",
        report.work
    );
    // And the memo is told the one file that changed, so it transforms that module alone:
    // every module once for the first row, the variables module for each row after it.
    let modules = deck().keys().filter(|path| is_module(path)).count() as u64;
    assert_eq!(report.work.transforms, modules + 2, "{:?}", report.work);
    // The review measures the texts of both slides for the first row and those of the cover
    // alone for each row after it.
    assert_eq!(report.work.parts_measured, 4, "{:?}", report.work);
}

#[test]
fn a_value_the_variable_cannot_hold_is_a_row_error_and_the_other_rows_are_made() {
    let settings = r#"{
  "rows": { "file": "data/고객.csv", "key": "회사명" },
  "variables": { "amount": "매출", "client": "회사명" },
  "name": "{회사명} 제안서",
  "out": "../분기 파일"
}"#;
    let data = "회사명,일자,매출\n한빛상사,2026-10-01,1200\n미래물산,2026-11-15,많음\n";
    let (report, sink) = run(&with_settings(settings, data));
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let statuses: Vec<RowStatus> = report.rows.iter().map(|r| r.status).collect();
    assert_eq!(statuses, [RowStatus::Ok, RowStatus::Error]);
    let bad = &report.rows[1].diagnostics;
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert_eq!(bad[0].code, Code::BatchValueType);
    assert_eq!(bad[0].severity, Severity::Error);
    assert_eq!(bad[0].actual.as_deref(), Some("많음"));
    assert_eq!(bad[0].variables, ["amount"]);
    assert_eq!(report.not_made, 1);
    assert!(!report.complete());
    assert_eq!(
        sink.files.keys().collect::<Vec<_>>(),
        ["한빛상사 제안서.pptx"]
    );
}

#[test]
fn a_settings_file_that_does_not_fit_the_deck_is_batch_invalid_at_the_place_it_names() {
    let cases = [
        (SETTINGS.replace("\"client\"", "\"clientele\""), "clientele"),
        (SETTINGS.replace("\"일자\"", "\"날짜\""), "날짜"),
        (SETTINGS.replace("../분기 파일", "export"), "out"),
        (
            SETTINGS.replace(
                "\"out\": \"../분기 파일\"",
                "\"out\": \"../분기 파일\",\n  \"only\": [\"없는상사\"]",
            ),
            "없는상사",
        ),
        (SETTINGS.replace("{회사명}", "{고객}"), "name"),
        (
            SETTINGS.replace(
                "\"client\": \"회사명\"",
                "\"amount\": { \"column\": \"매출\", \"format\": \"#,##0\" }",
            ),
            "amount",
        ),
        (SETTINGS.replace("\"name\"", "\"title\""), "title"),
    ];
    for (settings, at) in cases {
        let (report, sink) = run(&with_settings(&settings, CUSTOMERS));
        assert_eq!(
            problem_codes(&report),
            [Code::BatchInvalid],
            "{at}: {report:#?}"
        );
        assert!(report.rows.is_empty() && sink.files.is_empty());
        let source = report.problems[0].source.as_ref().expect("placed");
        assert_eq!(source.file, BATCH);
        let line = settings
            .lines()
            .nth(source.line as usize - 1)
            .unwrap_or_default();
        assert!(
            line.contains(at),
            "{at} is not on line {}: {line}",
            source.line
        );
    }
}

#[test]
fn a_deck_without_the_settings_file_or_the_data_is_batch_invalid() {
    let (report, _) = run(&deck());
    assert_eq!(problem_codes(&report), [Code::BatchInvalid]);
    let mut files = with_settings(SETTINGS, CUSTOMERS);
    files.remove(DATA);
    let (report, _) = run(&files);
    assert_eq!(problem_codes(&report), [Code::BatchInvalid]);
}

#[test]
fn two_rows_that_make_one_file_name_are_both_errors_and_no_file_is_numbered() {
    let data =
        "회사명,일자,매출\n한빛상사,2026-10-01,1\n미래물산,2026-10-02,2\n한빛상사,2026-10-03,3\n";
    let (report, sink) = run(&with_settings(SETTINGS, data));
    let by_row: Vec<(usize, RowStatus)> = report.rows.iter().map(|r| (r.row, r.status)).collect();
    assert_eq!(
        by_row,
        [
            (2, RowStatus::Error),
            (3, RowStatus::Ok),
            (4, RowStatus::Error)
        ]
    );
    let first = &report.rows[0].diagnostics;
    assert_eq!(first[0].code, Code::BatchNameDuplicate);
    assert_eq!(first[0].expected, ["4"]);
    assert_eq!(report.rows[2].diagnostics[0].expected, ["2"]);
    assert_eq!(
        sink.files.keys().collect::<Vec<_>>(),
        ["미래물산 제안서.pptx"]
    );
}

#[test]
fn a_value_directly_under_the_range_is_a_warning_and_the_range_is_kept() {
    let settings = SETTINGS.replace(
        "\"key\": \"회사명\"",
        "\"range\": \"A1:C2\", \"key\": \"회사명\"",
    );
    let (report, sink) = run(&with_settings(&settings, CUSTOMERS));
    assert_eq!(problem_codes(&report), [Code::BatchRangeBelow]);
    assert_eq!(report.problems[0].severity, Severity::Warning);
    assert!(report.complete());
    assert_eq!(
        sink.files.keys().collect::<Vec<_>>(),
        ["한빛상사 제안서.pptx"]
    );
}

#[test]
fn check_writes_nothing_and_skip_leaves_a_file_in_place() {
    let files = with_settings(SETTINGS, CUSTOMERS);
    let checking = BatchOptions {
        check: true,
        ..BatchOptions::default()
    };
    let (report, sink) = run_with(&files, &checking);
    assert!(report.complete() && sink.files.is_empty());
    assert!(report.rows.iter().all(|r| r.files.is_empty()));

    let fonts = app_fonts();
    let mut sink = Memory::default();
    sink.files
        .insert("한빛상사 제안서.pptx".into(), b"old".to_vec());
    let skipping = BatchOptions {
        existing: Some(BatchExisting::Skip),
        ..BatchOptions::default()
    };
    let report = batch(&files, Some(&fonts), &skipping, &mut sink);
    assert_eq!((report.written, report.skipped), (2, 1), "{report:#?}");
    assert_eq!(sink.files["한빛상사 제안서.pptx"], b"old");
    assert_eq!(report.rows[0].files[0].outcome, FileOutcome::Skipped);

    let report = batch(&files, Some(&fonts), &BatchOptions::default(), &mut sink);
    assert_eq!((report.written, report.skipped), (3, 0));
    assert_ne!(sink.files["한빛상사 제안서.pptx"], b"old");
}

#[test]
fn a_row_whose_text_overflows_is_held_until_the_run_includes_it() {
    let long = "긴 이름 ".repeat(120);
    let data = format!("회사명,일자,매출\n한빛상사,2026-10-01,1\n{long},2026-10-02,2\n");
    let files = with_settings(SETTINGS, &data);
    let (report, sink) = run(&files);
    let statuses: Vec<RowStatus> = report.rows.iter().map(|r| r.status).collect();
    assert_eq!(statuses, [RowStatus::Ok, RowStatus::Held], "{report:#?}");
    assert!(
        report.rows[1]
            .diagnostics
            .iter()
            .any(|d| d.code == Code::LayoutOverflow && d.page.as_deref() == Some("cover"))
    );
    assert_eq!((report.not_made, sink.files.len()), (1, 1));

    let options = BatchOptions {
        include_held: vec![long.clone()],
        ..BatchOptions::default()
    };
    let (report, sink) = run_with(&files, &options);
    assert!(report.complete(), "{report:#?}");
    assert_eq!(sink.files.len(), 2);
}

/// A held row's finding says what a screen tells a person: the slide by its number, the
/// element by its words, how far the text runs past its box and the variable whose value it is.
#[test]
fn a_held_row_says_where_it_overflows_how_far_and_for_which_variable() {
    let long = "긴 이름 ".repeat(120);
    let data = format!("회사명,일자,매출\n한빛상사,2026-10-01,1\n{long},2026-10-02,2\n");
    let report = check(&with_settings(SETTINGS, &data));
    let over = found(&report.rows[1], Code::LayoutOverflow);
    let place = over.place.as_ref().expect("the text stands on a slide");
    assert_eq!(
        (place.page, place.page_key.as_deref()),
        (Some(1), Some("cover"))
    );
    let element = place.element.as_ref().expect("an element of the slide");
    assert_eq!(element.component, "CenteredTitle");
    assert!(
        element
            .words
            .as_deref()
            .is_some_and(|w| w.starts_with("긴 이름")),
        "{element:?}"
    );
    assert_eq!(
        over.variables,
        ["client"],
        "the date's box is the other one"
    );
    let past = over.overflow.expect("how far it runs past its box");
    assert!(past.emu > 0 && past.value > 0.0, "{past:?}");
    assert_eq!(past.unit, AuthoringUnit::Cm);
    // What holds the row back, and nothing for a row that passes.
    let reasons: Vec<Code> = report.rows[1].reasons().map(|d| d.code).collect();
    assert_eq!(reasons, [Code::LayoutOverflow]);
    assert_eq!(report.rows[0].reasons().count(), 0);
}

/// What the document itself has wrong is one record however many rows a run does: the check
/// hands the findings of a slide the values do not reach on from row to row.
#[test]
fn the_rows_share_the_record_of_what_the_document_itself_has_wrong() {
    let mut files = with_settings(SETTINGS, CUSTOMERS);
    let body = String::from_utf8(files["slides/body.tsx"].clone()).expect("UTF-8");
    files.insert(
        "slides/body.tsx".into(),
        body.replace("Static", &"줄이 넘는 제목 ".repeat(120))
            .into_bytes(),
    );
    let report = check(&files);
    let first = found(&report.rows[0], Code::LayoutOverflow);
    assert_eq!(first.page.as_deref(), Some("body"));
    assert!(
        first.variables.is_empty(),
        "the words are the document's own"
    );
    for row in &report.rows[1..] {
        assert!(
            Arc::ptr_eq(first, found(row, Code::LayoutOverflow)),
            "row {} holds a record of its own",
            row.row
        );
    }
}

/// A screen makes the files chosen of the rows it checked: the run does those alone, a held one
/// among them, and its report over the check is the report of the run made in one call.
#[test]
fn the_files_chosen_of_a_check_are_made_and_reported_as_the_whole_run_reports_them() {
    let long = "긴 이름 ".repeat(120);
    let data = format!(
        "회사명,일자,매출\n한빛상사,2026-10-01,1\n{long},2026-10-02,2\n미래물산,언젠가,3\n새별,2026-10-04,4\n"
    );
    let files = with_settings(SETTINGS, &data);
    let check = check(&files);
    let statuses: Vec<RowStatus> = check.rows.iter().map(|r| r.status).collect();
    assert_eq!(
        statuses,
        [
            RowStatus::Ok,
            RowStatus::Held,
            RowStatus::Error,
            RowStatus::Ok
        ]
    );
    let choosing = |rows: &[&RowReport]| BatchOptions {
        chosen: Some(
            rows.iter()
                .map(|r| (r.row, r.variant.clone()))
                .collect::<BTreeSet<_>>(),
        ),
        ..BatchOptions::default()
    };
    let writable: Vec<&RowReport> = check
        .rows
        .iter()
        .filter(|r| r.status != RowStatus::Error)
        .collect();
    let (made, sink) = run_with(&files, &choosing(&writable));
    assert_eq!(
        made.rows.iter().map(|r| r.row).collect::<Vec<_>>(),
        [2, 3, 5]
    );
    assert!(made.complete() && made.rows.iter().all(RowReport::is_made));
    let including = BatchOptions {
        include_held: vec![long],
        ..BatchOptions::default()
    };
    let (whole, all) = run_with(&files, &including);
    let report = made.over(&check.rows);
    assert_eq!(report.rows, whole.rows);
    assert_eq!(
        (report.written, report.skipped, report.not_made),
        (whole.written, whole.skipped, whole.not_made)
    );
    assert!(sink.files == all.files);

    // A row left out is done by no run, and the report still counts it as not made.
    let (one, sink) = run_with(&files, &choosing(&writable[..1]));
    assert_eq!((one.rows.len(), sink.files.len()), (1, 1));
    assert_eq!(one.over(&check.rows).not_made, 3);
}

#[test]
fn only_and_rows_choose_the_rows() {
    let files = with_settings(SETTINGS, CUSTOMERS);
    let only = BatchOptions {
        only: vec!["미래물산".into()],
        check: true,
        ..BatchOptions::default()
    };
    let (report, _) = run_with(&files, &only);
    assert_eq!(report.rows.iter().map(|r| r.row).collect::<Vec<_>>(), [3]);
    let rows = BatchOptions {
        rows: Some((3, 4)),
        check: true,
        ..BatchOptions::default()
    };
    let (report, _) = run_with(&files, &rows);
    assert_eq!(
        report.rows.iter().map(|r| r.row).collect::<Vec<_>>(),
        [3, 4]
    );
    let unknown = BatchOptions {
        only: vec!["없는상사".into()],
        ..BatchOptions::default()
    };
    assert_eq!(
        problem_codes(&run_with(&files, &unknown).0),
        [Code::BatchInvalid]
    );
}

/// A workbook holding `sheet1` (and a table, a date cell and defined names, of which one is a
/// range, one a number and one the workbook's own print area).
fn workbook() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
        let options = zip::write::SimpleFileOptions::default();
        let parts: [(&str, &str); 8] = [
            (
                "xl/workbook.xml",
                r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="기타" sheetId="2" r:id="rId2"/><sheet name="고객" sheetId="1" r:id="rId1"/></sheets><definedNames><definedName name="_xlnm.Print_Area" localSheetId="1">고객!$A$1:$C$3</definedName><definedName name="대상">고객!$A$1:$C$3</definedName><definedName name="세율">0.1</definedName></definedNames></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="x/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="x/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#,
            ),
            (
                "xl/sharedStrings.xml",
                r#"<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><si><t>회사명</t></si><si><t>일자</t></si><si><t>매출</t></si><si><t>한빛</t><t>상사</t></si><si><t>미래물산</t></si></sst>"#,
            ),
            (
                "xl/styles.xml",
                r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1" t="s"><v>2</v></c></row><row r="2"><c r="A2" t="s"><v>3</v></c><c r="B2" s="1"><v>46296</v></c><c r="C2"><v>1200.5</v></c></row><row r="3"><c r="A3" t="s"><v>4</v></c><c r="B3" s="1"><v>46327</v></c><c r="C3" t="e"><v>#DIV/0!</v></c></row></sheetData></worksheet>"#,
            ),
            (
                "xl/worksheets/sheet2.xml",
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>다른 시트</t></is></c></row></sheetData></worksheet>"#,
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="x/table" Target="../tables/table1.xml"/></Relationships>"#,
            ),
            (
                "xl/tables/table1.xml",
                r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" name="고객표" displayName="고객표" ref="A1:C2"/>"#,
            ),
        ];
        for (name, body) in parts {
            zip.start_file(name, options).expect("starts");
            zip.write_all(body.as_bytes()).expect("writes");
        }
        zip.finish().expect("finishes");
    }
    out
}

#[test]
fn a_workbook_range_a_name_and_a_table_read_as_their_cells() {
    let book = workbook();
    let table = read_table("data/고객.xlsx", &book, Some("고객!A1:C3")).expect("reads");
    assert_eq!(table.header, ["회사명", "일자", "매출"]);
    assert_eq!(table.rows[0].number, 2);
    assert_eq!(table.rows[0].cells[0], Cell::Text("한빛상사".into()));
    assert_eq!(table.rows[0].cells[1], Cell::Date("2026-10-01".into()));
    assert_eq!(table.rows[0].cells[2], Cell::Number(1200.5));
    assert_eq!(table.rows[1].cells[2], Cell::Error("#DIV/0!".into()));
    let named = read_table("a.xlsx", &book, Some("대상")).expect("a defined name");
    assert_eq!(named.rows.len(), 2);
    let tabled = read_table("a.xlsx", &book, Some("고객표")).expect("a table");
    assert_eq!(tabled.rows.len(), 1);
    assert!(tabled.below.is_empty(), "a table ends where it ends");
    let whole = read_table("a.xlsx", &book, None).expect("the first sheet");
    assert_eq!(
        whole.header,
        ["다른 시트"],
        "the first sheet is the workbook's first"
    );
    let above = read_table("a.xlsx", &book, Some("고객!A1:C2")).expect("a range");
    assert_eq!(above.below, [3]);
}

/// What a data file or a range has wrong is a kind an app names in its own language.
#[test]
fn a_range_that_does_not_read_says_what_is_wrong_with_it() {
    let book = workbook();
    let problem = |path: &str, bytes: &[u8], range: Option<&str>| {
        read_table(path, bytes, range)
            .expect_err("does not read")
            .problem
    };
    let of_book = |range: &str| problem("a.xlsx", &book, Some(range));
    assert_eq!(
        of_book("없는 시트!A1:C2"),
        SheetProblem::NoSheet("없는 시트".into())
    );
    assert_eq!(
        of_book("없는 이름"),
        SheetProblem::NoName("없는 이름".into())
    );
    assert_eq!(of_book("고객!A20:C30"), SheetProblem::NoHeader);
    assert_eq!(problem("a.xls", &book, None), SheetProblem::Kind);
    assert_eq!(problem("a.xlsx", b"a,b\n", None), SheetProblem::Workbook);
    let text = |bytes: &[u8], range: Option<&str>| problem("a.csv", bytes, range);
    assert_eq!(text(b"\xb0\xa1,b\n", None), SheetProblem::Encoding);
    assert_eq!(text(b"\xff\xfea", None), SheetProblem::Encoding);
    assert_eq!(text(b"a,\"b\n1,2\n", None), SheetProblem::Quote);
    assert_eq!(text(b"", None), SheetProblem::Empty);
    assert_eq!(text(b",\n1,2\n", Some("A1:B2")), SheetProblem::NoHeader);
    assert_eq!(
        text(b"a,b\n1,2\n", Some("고객")),
        SheetProblem::NotRange("고객".into())
    );
}

/// What a screen offers a range to be chosen from, each of which reads: the sheets, and the
/// names that stand for a range.
#[test]
fn a_workbook_lists_its_sheets_and_the_names_of_its_ranges() {
    let book = workbook();
    let ranges = read_ranges("a.xlsx", &book).expect("reads");
    assert_eq!(ranges.sheets, ["기타", "고객"]);
    assert_eq!(ranges.names, ["고객표", "대상"]);
    for name in &ranges.names {
        assert_eq!(range_kind(name), RangeKind::Name);
        read_table("a.xlsx", &book, Some(name)).expect("a name listed reads");
    }
    for sheet in &ranges.sheets {
        let range = sheet_range(sheet);
        assert_eq!(range_kind(&range), RangeKind::Sheet(sheet.clone()));
        read_table("a.xlsx", &book, Some(&range)).expect("a sheet listed reads");
    }
    let whole = read_table("a.xlsx", &book, Some("고객!")).expect("a sheet whole");
    assert_eq!(whole.header, ["회사명", "일자", "매출"]);
    assert_eq!((whole.rows.len(), whole.below.len()), (2, 0));
    // A name a reference writes in quotes, and a range of cells.
    assert_eq!(sheet_range("고객 목록"), "'고객 목록'!");
    assert_eq!(
        range_kind("'고객 목록'!"),
        RangeKind::Sheet("고객 목록".into())
    );
    assert_eq!(range_kind("고객!$A$1:$C$3"), RangeKind::Cells);
    assert_eq!(range_kind("A1:C3"), RangeKind::Cells);

    assert_eq!(read_ranges("a.csv", b"a\n1\n"), Ok(Ranges::default()));
    assert!(read_ranges("a.json", b"{}").is_err());
    let read = ["a.CSV", "a.tsv", "a.xlsx", "a.xlsm", "a.xls", "a.json", "a"].map(holds_rows);
    assert_eq!(read, [true, true, true, true, false, false, false]);
}

/// The rows a range leaves out are counted where the row directly under it is one of them.
#[test]
fn the_rows_under_a_range_are_the_ones_with_a_value_in_its_columns() {
    let data = "a,b,c\n1,2,\n3,4,\n,,x\n5,,\n";
    let below = |range: &str| {
        read_table("a.csv", data.as_bytes(), Some(range))
            .expect("reads")
            .below
    };
    assert_eq!(
        below("A1:B2"),
        [3, 5],
        "row 4 holds a value beside the range"
    );
    assert!(
        below("A1:B3").is_empty(),
        "the row directly under it is empty"
    );
    assert_eq!(below("A1:C3"), [4, 5]);
    assert!(below("A1:C5").is_empty());
}

/// The files of a row's combinations are told apart by the combination's name alone.
#[test]
fn combinations_that_would_make_one_file_are_refused() {
    let refused = |name: &str, variants: &str| {
        let settings = SETTINGS
            .replace("{회사명} 제안서", name)
            .replace("\"out\"", &format!("\"variants\": {variants},\n  \"out\""));
        let mut files = with_settings(&settings, CUSTOMERS);
        files.insert(
            CONFIG.into(),
            br#"{ "variables": "variables.ts",
                  "variants": { "language": [{ "id": "en", "label": "English", "lang": "en-US" }] } }"#
                .to_vec(),
        );
        let report = check(&files);
        report
            .problems
            .iter()
            .map(|d| (d.code, d.actual.clone().unwrap_or_default()))
            .collect::<Vec<_>>()
    };
    let two = r#"[{}, { "language": "en" }]"#;
    assert_eq!(
        refused("{회사명} 제안서", two),
        [(Code::BatchInvalid, "{회사명} 제안서".to_string())]
    );
    assert!(refused("{회사명} {변형}", two).is_empty());
    assert!(refused("{회사명} 제안서", r#"[{ "language": "en" }]"#).is_empty());
    assert_eq!(
        refused(
            "{회사명} {변형}",
            r#"[{ "language": "en" }, { "language": "en" }]"#
        ),
        [(Code::BatchInvalid, "en".to_string())]
    );
}

#[test]
fn a_comma_separated_file_reads_quotes_encodings_and_ranges() {
    let table = read_table(
        "a.csv",
        "\u{feff}이름,메모\r\n\"가, 나\",\"한 줄\n두 줄\"\r\n다,\"\"\"인용\"\"\"\r\n".as_bytes(),
        None,
    )
    .expect("reads");
    assert_eq!(table.header, ["이름", "메모"]);
    assert_eq!(table.rows[0].cells[0].text(), "가, 나");
    assert_eq!(table.rows[0].cells[1].text(), "한 줄\n두 줄");
    assert_eq!(table.rows[1].cells[1].text(), "\"인용\"");
    let bad = read_table("a.csv", &[0xb0, 0xa1, b',', b'\n'], None).expect_err("not UTF-8");
    assert!(bad.message.contains("UTF-8"), "{bad:?}");
}

#[test]
fn a_range_as_large_as_a_sheet_reads_only_the_cells_that_exist() {
    let data = "a,b\n1,2\n3,4\n";
    let table = read_table("a.csv", data.as_bytes(), Some("A1:XFD1048576")).expect("reads");
    assert_eq!(table.rows.len(), 2);
    assert_eq!(table.header.len(), 16_384);
    // A reference past the sheet's last row or column is not a range.
    for beyond in ["A1:A1048577", "A1:XFE5", "A0:B2"] {
        assert!(
            read_table("a.csv", data.as_bytes(), Some(beyond)).is_err(),
            "{beyond}"
        );
    }
    // Too many populated rows across too wide a range is refused before any row is built.
    let mut tall = String::from("a\n");
    for n in 0..200 {
        tall.push_str(&format!("{n}\n"));
    }
    let err = read_table("a.csv", tall.as_bytes(), Some("A1:XFD1048576"));
    assert!(err.is_ok(), "200 rows of 16384 columns is within the cap");
    let mut tall = String::from("a\n");
    for n in 0..300 {
        tall.push_str(&format!("{n}\n"));
    }
    assert!(read_table("a.csv", tall.as_bytes(), Some("A1:XFD1048576")).is_err());
}

#[test]
fn a_deck_cannot_send_its_files_beyond_the_folder_beside_it() {
    for out in ["../../elsewhere", "/tmp/elsewhere", "../../../x", "C:/x"] {
        let settings = SETTINGS.replace("../분기 파일", out);
        let (report, sink) = run(&with_settings(&settings, CUSTOMERS));
        assert_eq!(problem_codes(&report), [Code::BatchInvalid], "{out}");
        assert!(sink.files.is_empty() && report.rows.is_empty());
    }
    // The command line chooses any place it likes.
    let options = BatchOptions {
        out: Some("/tmp/anywhere".into()),
        check: true,
        ..BatchOptions::default()
    };
    let (report, _) = run_with(
        &with_settings(&SETTINGS.replace("../분기 파일", "../../x"), CUSTOMERS),
        &options,
    );
    assert!(report.problems.is_empty(), "{:?}", report.problems);
}

#[test]
fn a_combination_naming_a_variant_axis_builds_that_variant() {
    let mut files = with_settings(
        &SETTINGS
            .replace("\"{회사명} 제안서\"", "\"{회사명} {변형}\"")
            .replace(
                "\"out\": \"../분기 파일\"",
                "\"out\": \"../분기 파일\",\n  \"only\": [\"한빛상사\"],\n  \"variants\": [{}, { \"language\": \"en\" }]",
            ),
        CUSTOMERS,
    );
    files.insert(
        CONFIG.into(),
        br#"{ "variables": "variables.ts",
              "variants": { "language": [{ "id": "en", "label": "English", "lang": "en-US" }] } }"#
            .to_vec(),
    );
    files.insert(
        "variants/language/en.json".into(),
        br#"{ "texts": { "slides/body.tsx#default/Slide[\"body\"]/CenteredTitle[0]@$text": { "source": "Static", "text": "Fixed" } } }"#
            .to_vec(),
    );
    let (report, sink) = run(&files);
    assert!(report.problems.is_empty(), "{report:#?}");
    let names: Vec<&str> = sink.files.keys().map(String::as_str).collect();
    assert_eq!(names, ["한빛상사 default.pptx", "한빛상사 en.pptx"]);
    // The en file is the full build of the row's values in the en variant.
    let fonts = app_fonts();
    let mut full = files.clone();
    let module = String::from_utf8(full[VARIABLES].clone()).expect("UTF-8");
    let module = module
        .replace("\"Default Co\"", "\"한빛상사\"")
        .replace("\"2026-10-17\";", "\"2026-10-01\";");
    full.insert(VARIABLES.into(), module.into_bytes());
    let en = VariantSelection::parse("language=en").unwrap();
    let expected = export_variant(&full, ENTRY, Some(&fonts), &en)
        .expect("the row's variant builds")
        .bytes;
    assert!(
        sink.files["한빛상사 en.pptx"] == expected,
        "the en file is the en build"
    );
    assert!(
        sink.files["한빛상사 default.pptx"] != expected,
        "the default file is not"
    );
    // An option the deck config does not name is refused.
    let mut wrong = files.clone();
    let settings = String::from_utf8(wrong[BATCH].clone()).unwrap();
    wrong.insert(
        BATCH.into(),
        settings
            .replace("\"language\": \"en\"", "\"language\": \"fr\"")
            .into_bytes(),
    );
    let (report, _) = run(&wrong);
    assert_eq!(problem_codes(&report), [Code::BatchInvalid], "{report:#?}");
}
