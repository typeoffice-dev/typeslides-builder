//! The diagnostic codes TypeCORE's registry builds, held against the table of
//! `docs/design/agent-authoring.md` that names them: each code's text, severity, family and
//! whether a type can express it, in the table's order.

use typecore_registry::{Code, Family, Severity};

const DESIGN: &str = include_str!("../../../docs/design/agent-authoring.md");

/// The cell's severity: the first of 오류, 경고 and 정보 it names.
fn severity_of(code: &str, cell: &str) -> Severity {
    [
        ("오류", Severity::Error),
        ("경고", Severity::Warning),
        ("정보", Severity::Info),
    ]
    .into_iter()
    .filter_map(|(word, s)| cell.find(word).map(|at| (at, s)))
    .min_by_key(|(at, _)| *at)
    .map(|(_, s)| s)
    .unwrap_or_else(|| panic!("{code}: no severity in {cell:?}"))
}

/// The cells of a section's table rows that start with a code in backticks.
fn rows(heading: &str, next: &str) -> Vec<Vec<&'static str>> {
    let section = DESIGN
        .split(heading)
        .nth(1)
        .and_then(|s| s.split(next).next())
        .unwrap_or_else(|| panic!("the design has {heading}"));
    section
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| l.trim_matches('|').split(" | ").map(str::trim).collect())
        .collect()
}

/// The family a cell of the family column names, as it travels.
fn family_of(code: &str, cell: &str) -> Family {
    serde_json::from_value(serde_json::Value::String(cell.trim_matches('`').into()))
        .unwrap_or_else(|_| panic!("{code}: no family is named {cell:?}"))
}

/// One code as the design's tables give it: its text, severity, family and
/// `type_expressible`.
type Row = (String, Severity, Family, bool);

/// Every row of the design's 「코드 목록」 table, in order, its `lint-<규칙>` row replaced by
/// the codes of the 「린트 프로파일」 rules that report a `lint-` code, in that table's order,
/// with that table's severity and the `lint-<규칙>` row's family and `type_expressible`.
fn design_rows() -> Vec<Row> {
    let expressible = |code: &str, cell: &str| match cell {
        "예" => true,
        "아니요" => false,
        other => panic!("{code}: type_expressible is {other:?}"),
    };
    let mut out = Vec::new();
    let mut lint = None;
    for cells in rows("### 코드 목록", "\n### ") {
        let code = cells[0].trim_matches('`');
        let flag = expressible(code, cells.last().expect("a row has cells"));
        let family = family_of(code, cells[2]);
        if code == "lint-<규칙>" {
            lint = Some((family, flag));
            continue;
        }
        out.push((code.to_string(), severity_of(code, cells[1]), family, flag));
    }
    let (lint_family, lint_expressible) = lint.expect("the code list has a lint-<규칙> row");
    for cells in rows("## 린트 프로파일", "\n| 프로파일 |") {
        let code = cells[2].trim_matches('`');
        if code.starts_with("lint-") {
            out.push((
                code.to_string(),
                severity_of(code, cells[3]),
                lint_family,
                lint_expressible,
            ));
        }
    }
    out
}

/// Codes the design's table names whose feature is not built yet. A code enters [`Code`] with
/// the work that reports it, together with its entry in the eval mistakes corpus, and leaves
/// this list in the same change.
const NOT_BUILT: &[&str] = &[];

#[test]
fn the_codes_are_the_design_table_in_order_with_its_severity_family_and_type_flag() {
    let ours: Vec<Row> = Code::ALL
        .iter()
        .map(|c| {
            (
                c.as_str().to_string(),
                c.severity(),
                c.family(),
                c.type_expressible(),
            )
        })
        .collect();
    let built: Vec<Row> = design_rows()
        .into_iter()
        .filter(|(code, _, _, _)| !NOT_BUILT.contains(&code.as_str()))
        .collect();
    assert_eq!(ours, built);
}

#[test]
fn every_code_not_built_is_in_the_design_table_and_not_in_the_code_list() {
    let design: Vec<String> = design_rows().into_iter().map(|(c, _, _, _)| c).collect();
    for code in NOT_BUILT {
        assert!(
            design.iter().any(|c| c == code),
            "{code} is not in the design table"
        );
        assert!(
            code.parse::<Code>().is_err(),
            "{code} is built: remove it from NOT_BUILT"
        );
    }
}
