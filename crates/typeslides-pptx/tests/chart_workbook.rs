//! A chart's embedded workbook is written the way Excel reads it: a cell value that is not
//! finite is the error Excel stores for a formula that overflows, never the text of a float
//! (`inf`, `NaN`), which Excel asks to repair the workbook for.
//!
//! The chart is that of the feature deck's `charts/user-shapes` slide.

#[path = "../../../testing/feature-deck/slides.rs"]
mod feature_deck;

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use typecore_model::parts::{CellValue, Sheet, Workbook};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::c;
use typeslides_model::deck::Deck;
use typeslides_pptx::{Content, Package, assemble, disassemble, read, write};

const KEY: &str = "charts/user-shapes";

/// The feature deck's chart slide whose chart holds `cells` in the sheet `Sheet1`, as the
/// registry relates a workbook it makes from a chart's references.
fn deck_with(cells: &[CellValue]) -> Deck {
    let mut deck = feature_deck::chart_slide_deck(env!("CARGO_MANIFEST_DIR"), KEY);
    let chart = &mut deck.charts[0];
    chart.rels.retain(|r| r.kind != RelKind::Package);
    chart.rels.push(Relationship {
        id: "rIdW1".into(),
        kind: RelKind::Package,
        target: RelTarget::Workbook,
    });
    chart.chart.external_data = Some(Box::new(c::ExternalData {
        r_id: Some("rIdW1".into()),
        ..Default::default()
    }));
    chart.workbook = Some(Workbook::Cells(vec![Sheet {
        name: "Sheet1".into(),
        cells: cells
            .iter()
            .enumerate()
            .map(|(col, v)| ((0, col as u32), v.clone()))
            .collect::<BTreeMap<_, _>>(),
    }]));
    deck
}

/// The embedded workbook of a written package.
fn workbook_of(package: &Package) -> Vec<u8> {
    package
        .parts
        .iter()
        .find_map(|p| match &p.content {
            Content::Binary(bytes) if p.name.starts_with("ppt/embeddings/") => Some(bytes.clone()),
            _ => None,
        })
        .expect("the chart's embedded workbook")
}

/// The cells of the first sheet of `xlsx` as `(reference, type, value)`, in file order.
fn cells(xlsx: &[u8]) -> Vec<(String, Option<String>, String)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(xlsx)).unwrap();
    let mut xml = String::new();
    zip.by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let mut out = Vec::new();
    for cell in xml.split("<c ").skip(1) {
        let head = cell.split('>').next().unwrap();
        let attr = |name: &str| {
            head.split(&format!("{name}=\""))
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .map(str::to_owned)
        };
        let value = cell
            .split("<v>")
            .nth(1)
            .and_then(|rest| rest.split("</v>").next())
            .unwrap_or_default();
        out.push((attr("r").unwrap(), attr("t"), value.to_owned()));
    }
    out
}

/// What the cells `deck_with` is given read back as.
fn expected() -> Vec<(String, Option<String>, String)> {
    let error = |at: &str| (at.to_owned(), Some("e".to_owned()), "#NUM!".to_owned());
    vec![
        error("A1"),
        error("B1"),
        error("C1"),
        ("D1".into(), None, "12.5".into()),
    ]
}

fn given() -> Vec<CellValue> {
    vec![
        CellValue::Number(f64::INFINITY),
        CellValue::Number(f64::NEG_INFINITY),
        CellValue::Number(f64::NAN),
        CellValue::Number(12.5),
    ]
}

#[test]
fn a_number_that_is_not_finite_is_written_as_the_error_excel_stores() {
    let written = assemble(&deck_with(&given())).unwrap();
    let xlsx = workbook_of(&written);
    assert_eq!(cells(&xlsx), expected());
}

#[test]
fn the_workbook_comes_back_as_written_and_is_written_again_byte_for_byte() {
    let first = write(&assemble(&deck_with(&given())).unwrap()).unwrap();
    let back = disassemble(&read(&first).unwrap()).unwrap();
    // A workbook read is a file of the deck that the chart's relationships name.
    let chart = &back.deck.charts[0];
    assert_eq!(chart.workbook, None);
    let path = chart
        .rels
        .iter()
        .find_map(|r| match (&r.kind, &r.target) {
            (RelKind::Package, RelTarget::Asset(path)) => Some(path.clone()),
            _ => None,
        })
        .expect("the chart relates its workbook as a file");
    let kept = back.deck.assets.load(&path).unwrap();
    assert_eq!(cells(&kept), expected());
    let second = write(&assemble(&back.deck).unwrap()).unwrap();
    assert_eq!(
        cells(&workbook_of(&read(&second).unwrap())),
        expected(),
        "the workbook after a second round"
    );
    assert_eq!(first, second, "the package after a second round");
}

#[test]
fn a_number_of_extreme_magnitude_is_written_in_exponent_form() {
    let values = [
        CellValue::Number(1e300),
        CellValue::Number(-1e-300),
        CellValue::Number(12.5),
    ];
    let xlsx = workbook_of(&assemble(&deck_with(&values)).unwrap());
    let plain = |at: &str, value: &str| (at.to_owned(), None, value.to_owned());
    assert_eq!(
        cells(&xlsx),
        vec![
            plain("A1", "1e300"),
            plain("B1", "-1e-300"),
            plain("C1", "12.5")
        ]
    );
}
