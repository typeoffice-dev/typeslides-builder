//! The subset a deck module is written in, checked against the presentation's packages.

use typecore_registry::Code;
use typeslides_author::{import_in_scope, lint};

fn codes(path: &str, source: &str) -> Vec<(Code, u32)> {
    lint(path, source)
        .into_iter()
        .map(|d| (d.code, d.source.map_or(0, |s| s.line)))
        .collect()
}

#[test]
fn imports_stay_in_the_components_and_the_deck() {
    assert!(import_in_scope("slides/a.tsx", "@typeslides/components"));
    assert!(import_in_scope("slides/a.tsx", "../theme"));
    assert!(import_in_scope("slides/a.tsx", "./b"));
    assert!(!import_in_scope("slides/a.tsx", "../../outside"));
    assert!(!import_in_scope("deck.tsx", "../outside"));
    assert!(!import_in_scope(
        "deck.tsx",
        "@typeslides/components/preserved"
    ));
    assert!(!import_in_scope(
        "deck.tsx",
        "@typeslides/components/primitives/shape"
    ));
    assert!(!import_in_scope("deck.tsx", "react"));
    // The library's contracts and designs are a package an authored module imports.
    assert!(import_in_scope("slides/a.tsx", "@typeslides/library"));
    assert!(!import_in_scope(
        "slides/a.tsx",
        "@typeslides/library/catalog/x"
    ));
    let found = codes(
        "slides/a.tsx",
        "import { LegacyComment } from \"@typeslides/components/preserved\";\nimport x from \"./x\";\nexport default 1;\n",
    );
    assert_eq!(found, [(Code::LintImportScope, 1)]);
}

#[test]
fn a_module_of_literals_and_components_is_clean() {
    let source = r##"import { Slide, Shape } from "@typeslides/components";
import { styles } from "../styles";
const items = ["a", "b"];
const dark = true;
type Props = { y: string };
function Card({ y }: Props) {
  const frame = { x: "1cm", y, width: "2cm", height: `${"1"}cm` };
  return <Shape frame={frame} fill={dark ? "#000000" : styles.light} />;
}
const Row = (props: Props) => <Card {...props} />;
export default (
  <Slide layout="blank">
    {items.map((item, i) => <Card key={item} y={item} />)}
    <Row y="1cm" />
    <Shape frame={{ x: -1, y: "1cm", width: "2cm", height: "1cm" }} />
  </Slide>
);
"##;
    assert_eq!(codes("slides/a.tsx", source), []);
}

#[test]
fn statements_beyond_the_subset_are_reported() {
    let source = r##"let n = 1;
console.log(n);
function helper() { return 1; }
function Card() {
  if (n) { n = 2; }
  return <Shape />;
}
export default <Card />;
"##;
    assert_eq!(
        codes("deck.tsx", source),
        [
            (Code::LintStatementSubset, 1),
            (Code::LintStatementSubset, 2),
            (Code::LintStatementSubset, 3),
            (Code::LintStatementSubset, 5),
        ]
    );
}

#[test]
fn computed_values_are_reported_once_at_their_outermost_part() {
    let source = r##"const w = 2;
const h = w * 2;
export default <Shape frame={{ x: Math.round(1.5), y: unknown, width: `${w + 1}cm` }} />;
"##;
    assert_eq!(
        codes("deck.tsx", source),
        [
            (Code::LintExpressionSubset, 2),
            (Code::LintExpressionSubset, 3),
            (Code::LintExpressionSubset, 3),
            (Code::LintExpressionSubset, 3),
        ]
    );
}

/// `NaN` and `Infinity` are written by their names, for JavaScript has no literal for them; a
/// module that binds such a name gives it another meaning, and a number made of it is computed.
#[test]
fn a_number_without_a_literal_is_written_by_its_name() {
    let named = "const rule = { fact: NaN, max: Infinity, min: -Infinity };\nexport default <Shape rule={rule} />;\n";
    assert_eq!(codes("deck.tsx", named), []);
    let bound =
        "const Infinity = 2;\nexport default <Shape most={Infinity} least={-Infinity} />;\n";
    assert_eq!(codes("deck.tsx", bound), [(Code::LintExpressionSubset, 2)]);
}

#[test]
fn an_element_a_map_makes_takes_a_key() {
    let source = r##"const items = ["a", "b"];
export default (
  <Slide>
    {items.map((item) => <Shape name={item} />)}
    {items.map((item) => { return <Shape key={item} name={item} />; })}
    {items.map((item) => <><Shape key={item} /></>)}
  </Slide>
);
"##;
    assert_eq!(
        codes("deck.tsx", source),
        [(Code::LintMapKey, 4), (Code::LintMapKey, 6)]
    );
}

#[test]
fn a_source_that_does_not_parse_answers_nothing() {
    assert!(lint("deck.tsx", "export default <Shape").is_empty());
}

#[test]
fn data_handles_and_their_reads_with_literal_arguments_are_in_the_subset() {
    let source = r##"import { data, KpiTile, Slide, BarChart } from "@typeslides/components";
import { metrics } from "../data";
const sales = data("data/매출.xlsx");
const regions = data("data/지역.csv", { encoding: "euc-kr" });
export default (
  <Slide>
    <KpiTile label="매출" value={sales.cell("실적!B3", { format: "#,##0억", divide: 100000000 })} />
    <BarChart {...sales.table("실적!A1:D5", { header: "row" })} />
    {regions.rows("A1:C5", { key: "지역" }).map((r) => (
      <KpiTile key={r.key} label={r.text("지역")} value={r.value("비중")} />
    ))}
    <KpiTile label="x" value={metrics.cell("revenue.q3")} />
  </Slide>
);
"##;
    assert_eq!(codes("slides/a.tsx", source), []);
}

#[test]
fn a_data_read_with_a_computed_argument_or_outside_the_top_level_is_outside_the_subset() {
    let source = r##"import { data, KpiTile } from "@typeslides/components";
const sales = data("data/매출.xlsx");
const sheet = "실적";
let path = "data/x.csv";
const other = data(path);
function Card() {
  const inner = data("data/y.csv");
  return <KpiTile value={sales.cell(`${sheet}!B3`)} />;
}
export default <KpiTile value={sales.cell("B3", { format: sheet })} />;
"##;
    let found = codes("slides/a.tsx", source);
    assert!(
        found.contains(&(Code::LintExpressionSubset, 5)),
        "{found:?}"
    );
    assert!(
        found.contains(&(Code::LintExpressionSubset, 7)),
        "{found:?}"
    );
    assert!(
        found.contains(&(Code::LintExpressionSubset, 8)),
        "{found:?}"
    );
    assert!(
        found.contains(&(Code::LintExpressionSubset, 10)),
        "{found:?}"
    );
}

#[test]
fn an_import_of_an_earlier_package_name_is_a_warning_whose_fix_names_the_package() {
    let source = "import { Slide } from \"@slideglance/components\";\nimport { KpiTile } from \"@slideglance/library\";\nexport default <Slide />;\n";
    let found = lint("slides/a.tsx", source);
    let renamed: Vec<_> = found
        .iter()
        .filter(|d| d.code == Code::ImportRenamed)
        .collect();
    assert_eq!(renamed.len(), 2, "{found:?}");
    assert!(
        found.iter().all(|d| d.code != Code::LintImportScope),
        "{found:?}"
    );
    let edits: Vec<(u32, u32, u32, &str)> = renamed
        .iter()
        .flat_map(|d| &d.fixes[0].edits)
        .map(|e| (e.line, e.column, e.end_column, e.text.as_str()))
        .collect();
    assert_eq!(
        edits,
        [
            (1, 24, 47, "@typeslides/components"),
            (2, 26, 46, "@typeslides/library")
        ]
    );
    assert!(
        lint(
            "slides/b.tsx",
            &source.replace("@slideglance/", "@typeslides/")
        )
        .iter()
        .all(|d| d.code != Code::ImportRenamed)
    );
}
