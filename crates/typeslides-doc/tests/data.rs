//! Data files read into a deck (`docs/design/deck-inputs.md`, 「데이터 원본」): the values
//! the evaluation reads, the files and uses the build records, every data code reported where
//! the reference is written with what it could have meant, and an edit to a data file through
//! the memo, which writes again only the slide that reads it and equals the full build.

use crate::common;

use std::borrow::Borrow;
use std::collections::BTreeSet;
use std::io::{Cursor, Write};
use std::path::Path;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{
    Code, DataStatus, DeckModel, Diagnostic, ENTRY, Memo, build, evaluate, read_folder,
};

const SUMMARY: &str = "slides/summary.tsx";
const CSV: &str = "data/summary.csv";

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// A workbook as Excel writes one with an error value: the sheet `summary` holding
/// 구분/값, 매출 with `#DIV/0!` and 고객 with 40, its text in shared strings.
fn error_workbook() -> Vec<u8> {
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const DOC: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
    const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let sheet = format!(
        r#"{HEAD}<worksheet xmlns="{MAIN}"><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2"><c r="A2" t="s"><v>2</v></c><c r="B2" t="e"><v>#DIV/0!</v></c></row><row r="3"><c r="A3" t="s"><v>3</v></c><c r="B3"><v>40</v></c></row></sheetData></worksheet>"#
    );
    let parts = [
        (
            "[Content_Types].xml",
            format!(
                r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/></Types>"#
            ),
        ),
        (
            "_rels/.rels",
            format!(
                r#"{HEAD}<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{DOC}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/workbook.xml",
            format!(
                r#"{HEAD}<workbook xmlns="{MAIN}" xmlns:r="{DOC}"><workbookPr/><sheets><sheet name="summary" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            format!(
                r#"{HEAD}<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{DOC}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{DOC}/sharedStrings" Target="sharedStrings.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/sharedStrings.xml",
            format!(
                r#"{HEAD}<sst xmlns="{MAIN}" count="4" uniqueCount="4"><si><t>구분</t></si><si><t>값</t></si><si><t>매출</t></si><si><t>고객</t></si></sst>"#
            ),
        ),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    for (name, text) in parts {
        zip.start_file(name, options).expect("a part starts");
        zip.write_all(text.as_bytes()).expect("a part writes");
    }
    zip.finish().expect("the package closes").into_inner()
}

/// `path` with `from` replaced by `to`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// The quarterly deck whose summary slide reads `data/summary.csv`: one cell into its list,
/// and a tile per row.
fn deck() -> Files {
    let mut files = quarterly();
    files.insert(
        CSV.into(),
        "구분,값\n매출,12\n고객,40\n".as_bytes().to_vec(),
    );
    edit(
        &mut files,
        SUMMARY,
        "import { BulletList, DataTable,",
        "import { Box, KpiTile, data } from \"@typeslides/components\";\nimport { BulletList, DataTable,",
    );
    edit(
        &mut files,
        SUMMARY,
        "export default function Summary() {",
        "const figures = data(\"data/summary.csv\");\n\nexport default function Summary() {",
    );
    edit(
        &mut files,
        SUMMARY,
        "items={[\"매출 12% 증가\",",
        "items={[figures.cell(\"summary!B2\", { format: \"#,##0\\\"% 증가\\\"\" }),",
    );
    edit(
        &mut files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <Box key=\"figures\" position=\"absolute\" inset=\"13cm auto auto 1.27cm\" width=\"20cm\" flexDirection=\"row\" gap=\"1cm\">\n        {figures.rows(\"A1:B3\", { key: \"구분\" }).map((r) => (\n          <KpiTile key={r.key} flexGrow={1} flexBasis=\"0cm\" label={r.text(\"구분\")} value={r.text(\"값\")} />\n        ))}\n      </Box>\n      <DateTime key=\"date\" />",
    );
    // A slide laid out by a box that reads no data, whose layout an edit to the file keeps.
    edit(
        &mut files,
        "slides/cover.tsx",
        "import { Slide, Title }",
        "import { Box, KpiTile, Slide, Title }",
    );
    edit(
        &mut files,
        "slides/cover.tsx",
        "    </Slide>",
        "      <Box key=\"badge\" position=\"absolute\" inset=\"13cm auto auto 1.27cm\" width=\"8cm\" flexDirection=\"row\">\n        <KpiTile key=\"year\" flexGrow={1} flexBasis=\"0cm\" label=\"연도\" value=\"2026\" />\n      </Box>\n    </Slide>",
    );
    files
}

fn find<'n>(node: &'n Node, key: &str) -> Option<&'n Node> {
    if node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, key),
        _ => None,
    })
}

/// Every diagnostic of a build, whether it built or not.
fn diagnostics(files: &Files) -> Vec<Diagnostic> {
    match build(files, ENTRY, None) {
        Ok(built) => built.into_diagnostics(),
        Err(DocError::Model(found)) => found,
        Err(e) => panic!("the deck does not evaluate: {e}"),
    }
}

/// The line of `files`' `path` that holds `needle`, from 1.
fn line_of(files: &Files, path: &str, needle: &str) -> u32 {
    let text = String::from_utf8(files[path].clone()).unwrap();
    text.lines()
        .position(|l| l.contains(needle))
        .map(|i| i as u32 + 1)
        .unwrap_or_else(|| panic!("{path} has no {needle:?}"))
}

fn of<D: Borrow<Diagnostic>>(found: &[D], code: Code) -> Vec<&Diagnostic> {
    let found = found.iter().map(Borrow::borrow);
    found.filter(|d: &&Diagnostic| d.code == code).collect()
}

#[test]
fn the_evaluation_reads_the_values_and_the_build_records_files_and_uses() {
    let files = deck();
    let root = evaluate(&files, ENTRY).unwrap().root;
    let points = find(&root, "points").expect("the list");
    let Some(Prop::List(items)) = points.props.get("items") else {
        panic!("{:?}", points.props)
    };
    assert_eq!(items[0], Prop::String("12% 증가".into()));
    let tile = find(&root, "고객").expect("a tile keyed by its row");
    assert_eq!(tile.props.get("value"), Some(&Prop::String("40".into())));
    assert_eq!(tile.props.get("label"), Some(&Prop::String("고객".into())));

    let built = build(&files, ENTRY, None).unwrap();
    assert!(
        built
            .diagnostics
            .iter()
            .all(|d| !d.code.as_str().starts_with("data-")),
        "{:?}",
        built.diagnostics
    );
    assert_eq!(built.data_files.len(), 1);
    assert_eq!(built.data_files[0].path, CSV);
    assert_eq!(built.data_files[0].status, DataStatus::Read);
    assert_eq!(built.data_files[0].sheets, ["summary"]);
    let cell = built
        .data_uses
        .iter()
        .find(|u| u.method == "cell")
        .expect("the cell read");
    assert_eq!(cell.at.as_deref(), Some("summary!B2"));
    assert_eq!(cell.value, serde_json::json!("12% 증가"));
    assert_eq!(cell.site.file, SUMMARY);
    let texts: Vec<_> = built
        .data_uses
        .iter()
        .filter(|u| u.method == "text" && u.column.as_deref() == Some("값"))
        .map(|u| (u.row, u.at.clone(), u.value.clone()))
        .collect();
    assert_eq!(
        texts,
        [
            (Some(0), Some("summary!B2".into()), serde_json::json!("12")),
            (Some(1), Some("summary!B3".into()), serde_json::json!("40")),
        ]
    );
}

#[test]
fn a_file_the_folder_lacks_is_data_missing_with_the_nearest_data_files() {
    let mut files = deck();
    edit(
        &mut files,
        SUMMARY,
        "data(\"data/summary.csv\")",
        "data(\"data/sumary.csv\")",
    );
    let found = diagnostics(&files);
    let missing = of(&found, Code::DataMissing);
    assert_eq!(missing.len(), 1, "{found:?}");
    let d = missing[0];
    assert_eq!(d.expected, [CSV]);
    assert_eq!(
        d.source.as_ref().map(|s| (s.file.as_str(), s.line)),
        Some((SUMMARY, line_of(&files, SUMMARY, "data/sumary.csv")))
    );
    assert_eq!(d.fixes[0].edits[0].text, "\"data/summary.csv\"");
    // The reads of a missing file evaluate to #REF! and report nothing more.
    assert!(of(&found, Code::DataRefInvalid).is_empty());
}

#[test]
fn a_spreadsheet_format_the_deck_does_not_read_is_data_format() {
    let mut files = deck();
    files.insert("data/old.xls".into(), b"\xD0\xCF\x11\xE0".to_vec());
    edit(
        &mut files,
        SUMMARY,
        "data(\"data/summary.csv\")",
        "data(\"data/old.xls\")",
    );
    let found = diagnostics(&files);
    let format = of(&found, Code::DataFormat);
    assert_eq!(format.len(), 1, "{found:?}");
    assert_eq!(format[0].expected, ["save as .xlsx"]);
}

#[test]
fn a_csv_that_does_not_decode_is_data_encoding_with_the_encodings_that_do() {
    let mut files = deck();
    let (euc, _, _) = encoding_rs::EUC_KR.encode("구분,값\n매출,12\n고객,40\n");
    files.insert(CSV.into(), euc.into_owned());
    let found = diagnostics(&files);
    let encoding = of(&found, Code::DataEncoding);
    assert_eq!(encoding.len(), 1, "{found:?}");
    assert!(
        encoding[0].expected.contains(&"euc-kr".to_string()),
        "{:?}",
        encoding[0].expected
    );
    let fix = encoding[0]
        .fixes
        .iter()
        .find(|f| f.args.get("encoding").is_some_and(|e| e == "euc-kr"))
        .expect("a fix naming euc-kr");
    assert_eq!(fix.edits[0].text, ", { encoding: \"euc-kr\" }");
    // With the option the deck reads the file.
    edit(
        &mut files,
        SUMMARY,
        "data(\"data/summary.csv\")",
        "data(\"data/summary.csv\", { encoding: \"euc-kr\" })",
    );
    assert!(of(&diagnostics(&files), Code::DataEncoding).is_empty());
}

#[test]
fn a_sheet_that_is_not_there_is_data_ref_invalid_with_the_nearest_sheet() {
    let mut files = deck();
    edit(
        &mut files,
        SUMMARY,
        "figures.cell(\"summary!B2\"",
        "figures.cell(\"sumary!B2\"",
    );
    let found = diagnostics(&files);
    let invalid = of(&found, Code::DataRefInvalid);
    assert_eq!(invalid.len(), 1, "{found:?}");
    assert_eq!(invalid[0].expected, ["summary"]);
    assert_eq!(invalid[0].fixes[0].edits[0].text, "\"summary!B2\"");
}

#[test]
fn a_column_the_header_lacks_is_data_column_missing_with_the_header_names() {
    let mut files = deck();
    edit(
        &mut files,
        SUMMARY,
        "value={r.text(\"값\")}",
        "value={r.text(\"갑\")}",
    );
    let found = diagnostics(&files);
    let missing = of(&found, Code::DataColumnMissing);
    assert_eq!(missing.len(), 1, "{found:?}");
    assert_eq!(missing[0].expected[0], "값");
    assert_eq!(missing[0].fixes[0].edits[0].text, "\"값\"");
    assert_eq!(
        missing[0].source.as_ref().map(|s| s.line),
        Some(line_of(&files, SUMMARY, "r.text(\"갑\")"))
    );
}

#[test]
fn an_empty_cell_is_data_value_missing_and_the_deck_still_builds() {
    let mut files = deck();
    files.insert(CSV.into(), "구분,값\n매출,\n고객,40\n".as_bytes().to_vec());
    let built = build(&files, ENTRY, None).expect("a warning does not stop the build");
    assert_eq!(
        of(&built.diagnostics, Code::DataValueMissing).len(),
        2,
        "the cell and the row read"
    );
}

#[test]
fn an_excel_error_value_is_data_value_error() {
    let mut files = deck();
    files.insert("data/summary.xlsx".into(), error_workbook());
    edit(
        &mut files,
        SUMMARY,
        "data(\"data/summary.csv\")",
        "data(\"data/summary.xlsx\")",
    );
    let built = build(&files, ENTRY, None).expect("a warning does not stop the build");
    let errors = of(&built.diagnostics, Code::DataValueError);
    assert_eq!(errors.len(), 2, "{:?}", built.diagnostics);
    assert!(errors[0].message.contains("#DIV/0!"));
}

#[test]
fn text_among_a_charts_values_is_data_type() {
    let mut files = deck();
    files.insert(
        CSV.into(),
        "구분,값\n매출,많음\n고객,40\n".as_bytes().to_vec(),
    );
    edit(
        &mut files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <BarChart key=\"chart\" frame={{ x: \"20cm\", y: \"10cm\", width: \"10cm\", height: \"6cm\" }} {...figures.table(\"A1:B3\")} />\n      <DateTime key=\"date\" />",
    );
    edit(
        &mut files,
        SUMMARY,
        "import { Box, KpiTile, data }",
        "import { BarChart, Box, KpiTile, data }",
    );
    let built = build(&files, ENTRY, None).expect("a warning does not stop the build");
    let typed = of(&built.diagnostics, Code::DataType);
    assert_eq!(typed.len(), 1, "{:?}", built.diagnostics);
    assert!(typed[0].message.contains("B2"), "{}", typed[0].message);
}

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

fn assert_same(a: &Built, b: &Built) {
    assert!(a == b, "the builds differ");
}

#[test]
fn a_data_file_edit_writes_again_only_the_slide_that_reads_it() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    assert_same(&first, &build(&files, ENTRY, Some(&fonts)).unwrap());
    let first_model = DeckModel::of(&first);
    let slides = first_model.deck.slides.len() as u64;
    let before = memo.work();
    let slides_before = common::slides_work(&memo);
    assert_eq!(before.data_reads, 1);

    files.insert(
        CSV.into(),
        "구분,값\n매출,13\n고객,40\n".as_bytes().to_vec(),
    );
    let second = memo
        .build(&files, ENTRY, Some(&fonts), &changed(&[CSV]))
        .unwrap();
    assert_same(&second, &build(&files, ENTRY, Some(&fonts)).unwrap());
    let work = memo.work();
    let slides_after = common::slides_work(&memo);
    assert_eq!(
        work.data_reads - before.data_reads,
        1,
        "the edited file is read again"
    );
    assert_eq!(
        (
            work.parts.parts_built - before.parts.parts_built,
            work.parts.parts_reused - before.parts.parts_reused
        ),
        (1, slides - 1),
        "only the slide that reads the file is written again"
    );
    assert_eq!(
        (
            work.parts.parts_laid_out - before.parts.parts_laid_out,
            slides_after.slides_layout_reused - slides_before.slides_layout_reused
        ),
        (1, 1),
        "only that slide is laid out again; the cover's layout is kept"
    );
    assert_eq!(
        work.full_evaluations, before.full_evaluations,
        "the engine is kept"
    );
    // The module declaring the handle and the entry importing it.
    assert_eq!(work.modules_rerun - before.modules_rerun, 2);

    // An edit elsewhere takes the file as read.
    let reads = work.data_reads;
    edit(
        &mut files,
        "slides/cover.tsx",
        "분기 보고</Title>",
        "분기 보고서</Title>",
    );
    memo.build(&files, ENTRY, Some(&fonts), &changed(&["slides/cover.tsx"]))
        .unwrap();
    assert_eq!(memo.work().data_reads, reads);
}

#[test]
fn a_data_file_edited_while_a_module_is_broken_is_read_once_the_module_is_repaired() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let cover = files["slides/cover.tsx"].clone();
    edit(&mut files, "slides/cover.tsx", "</Title>", "</Title");
    files.insert(
        CSV.into(),
        "구분,값\n매출,13\n고객,40\n".as_bytes().to_vec(),
    );
    let broken = memo.build(
        &files,
        ENTRY,
        Some(&fonts),
        &changed(&["slides/cover.tsx", CSV]),
    );
    assert!(broken.is_err());
    files.insert("slides/cover.tsx".into(), cover);
    let repaired = memo
        .build(&files, ENTRY, Some(&fonts), &changed(&["slides/cover.tsx"]))
        .unwrap();
    assert_same(&repaired, &build(&files, ENTRY, Some(&fonts)).unwrap());
}
