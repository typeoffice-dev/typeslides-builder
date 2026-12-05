//! The data reads of a deck module, read against the presentation's packages.

use typecore_author::{DataMethod, Receiver};
use typeslides_author::data_sites;

const SOURCE: &str = r##"import { data, KpiTile, Slide, BarChart } from "@typeslides/components";
import { metrics } from "../data";

const sales = data("data/매출.xlsx");
const regions = data("data/지역.csv", { encoding: "euc-kr" });
export const shared = data("data/공유.json");

export default (
  <Slide>
<KpiTile label="매출" value={sales.cell("실적!B3", { format: "#,##0억", divide: 100000000 })} />
<BarChart {...sales.table("실적!A1:D5", { header: "row" })} />
{regions.rows("A1:C5", { key: "지역" }).map((r) => (
  <KpiTile key={r.key} label={r.text("지역")} value={r.text("비중", { format: "0%" })} />
))}
<KpiTile label="x" value={metrics.cell("revenue.q3")} />
  </Slide>
);
"##;

#[test]
fn handles_reads_and_row_reads_are_found_with_their_literal_arguments() {
    let sites = data_sites("slides/a.tsx", SOURCE);
    let names: Vec<&str> = sites.handles.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names, ["sales", "regions", "shared"]);
    assert_eq!(
        sites
            .handle("regions")
            .unwrap()
            .encoding
            .as_ref()
            .unwrap()
            .value,
        "euc-kr"
    );
    assert_eq!(
        sites.exports.get("shared").map(String::as_str),
        Some("shared")
    );
    assert_eq!(
        sites.paths,
        [
            ("data/매출.xlsx".to_string(), None),
            ("data/지역.csv".to_string(), Some("euc-kr".to_string())),
            ("data/공유.json".to_string(), None)
        ]
    );
    assert_eq!(sites.calls.len(), 4);
    let cell = &sites.calls[0];
    assert_eq!(cell.receiver, Receiver::Local("sales".into()));
    assert_eq!(cell.method, DataMethod::Cell);
    assert_eq!(cell.reference.as_ref().unwrap().value, "실적!B3");
    assert_eq!(
        &SOURCE[cell.reference.as_ref().unwrap().range.clone()],
        "\"실적!B3\""
    );
    assert_eq!(cell.format.as_ref().unwrap().value, "#,##0억");
    assert_eq!(cell.divide, Some(100000000.0));
    assert_eq!(sites.calls[1].header.as_ref().unwrap().value, "row");
    assert_eq!(sites.calls[2].key.as_ref().unwrap().value, "지역");
    assert_eq!(
        sites.calls[3].receiver,
        Receiver::Imported {
            specifier: "../data".into(),
            name: "metrics".into()
        }
    );
    assert_eq!(sites.rows.len(), 2);
    assert_eq!(sites.rows[0].rows, sites.calls[2].call);
    assert_eq!(sites.rows[1].column.as_ref().unwrap().value, "비중");
    assert_eq!(sites.rows[1].format.as_ref().unwrap().value, "0%");
}

#[test]
fn a_module_without_data_has_no_sites() {
    let sites = data_sites(
        "slides/b.tsx",
        "import { Slide } from \"@typeslides/components\";\nexport default <Slide />;\n",
    );
    assert!(sites.is_empty());
}
