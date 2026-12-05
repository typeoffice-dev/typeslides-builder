//! A package as read gets the facet checks an authored deck gets from the registry: a value
//! outside its simple type is a `value-range` diagnostic of the import, naming the part and
//! the element that holds it. A chart or extended chart formula outside the workbook the part
//! embeds is a `chart-range-outside` diagnostic.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use std::collections::BTreeMap;

use typecore_model::parts::{CellValue, Sheet};
use typeslides_doc::{Code, import_pptx};

/// `testing/fixtures/content-parts.pptx` with `edit` applied to its slide part.
fn patched(edit: impl Fn(&str) -> String) -> Vec<u8> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/content-parts.pptx");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name == "ppt/slides/slide1.xml" {
            data = edit(&String::from_utf8(data).unwrap()).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn a_package_value_outside_its_simple_type_is_a_value_range_diagnostic_of_the_import() {
    // An offset beyond ST_Coordinate's range, in a picture an `mc:Fallback` holds and in one
    // a control holds; both fit the model's `i64`.
    let bytes = patched(|xml| {
        xml.replacen(
            r#"<a:off x="571500" y="762000"/>"#,
            r#"<a:off x="99999999999999" y="762000"/>"#,
            1,
        )
        .replacen(r#"<a:off x="2857500""#, r#"<a:off x="-99999999999999""#, 1)
    });
    let imported = import_pptx(&bytes).unwrap();
    let found: Vec<(Code, Option<&str>, Option<&str>, &str)> = imported
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.code,
                d.prop.as_deref(),
                d.actual.as_deref(),
                d.message.as_str(),
            )
        })
        .collect();
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!(found[0].0, Code::ValueRange);
    assert_eq!(found[0].1, Some("x"));
    assert_eq!(found[0].2, Some("99999999999999"));
    assert!(
        found[0].3.starts_with(
            "ppt/slides/slide1.xml p:sld/p:cSld/p:spTree/mc:AlternateContent/mc:Fallback/p:pic/\
             p:spPr/a:xfrm/a:off: a:CT_Point2D@x=\"99999999999999\" is outside its simple type"
        ),
        "{found:#?}"
    );
    assert_eq!(found[1].2, Some("-99999999999999"));
    assert!(
        found[1]
            .3
            .contains("p:controls/p:control/p:pic/p:spPr/a:xfrm/a:off"),
        "{found:#?}"
    );
}

#[test]
fn a_package_within_its_simple_types_imports_without_diagnostics() {
    let imported = import_pptx(&patched(str::to_owned)).unwrap();
    assert!(
        imported.diagnostics.is_empty(),
        "{:#?}",
        imported.diagnostics
    );
}

/// The extended chart part of `chartex-waterfall.pptx` the workbook below is related to.
const WATERFALL_CHART: &str = "ppt/charts/chartEx-waterfall-plain.xml";

/// `testing/corpus/decks/first-product/chartex-waterfall.pptx` with the formula `values` on the
/// values of its plain chart and a workbook whose sheet `Data` holds A1:C4 related to that
/// chart as its embedded package.
fn waterfall_with_workbook(values: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/first-product/chartex-waterfall.pptx");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let workbook = typeslides_pptx::xlsx::write(&[Sheet {
        name: "Data".into(),
        cells: (0..4)
            .flat_map(|row| (0..3).map(move |col| ((row, col), CellValue::Number(1.0))))
            .collect::<BTreeMap<_, _>>(),
    }])
    .unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        let edit = |data: &[u8], from: &str, to: String| {
            let text = String::from_utf8(data.to_vec()).unwrap();
            assert!(text.contains(from), "{name} lacks {from}");
            text.replacen(from, &to, 1).into_bytes()
        };
        if name == WATERFALL_CHART {
            data = edit(
                &data,
                r#"<cx:numDim type="val"><cx:lvl"#,
                format!(r#"<cx:numDim type="val"><cx:f>{values}</cx:f><cx:lvl"#),
            );
        } else if name == "ppt/charts/_rels/chartEx-waterfall-plain.xml.rels" {
            data = edit(
                &data,
                "</Relationships>",
                r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/package" Target="../embeddings/Microsoft_Excel_Sheet1.xlsx"/></Relationships>"#.into(),
            );
        } else if name == "[Content_Types].xml" {
            data = edit(
                &data,
                r#"<Default Extension="xml""#,
                r#"<Default Extension="xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"/><Default Extension="xml""#.into(),
            );
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.start_file(
        "ppt/embeddings/Microsoft_Excel_Sheet1.xlsx",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    out.write_all(&workbook).unwrap();
    out.finish().unwrap().into_inner()
}

#[test]
fn an_extended_chart_formula_outside_its_workbook_is_a_chart_range_outside_diagnostic() {
    let imported = import_pptx(&waterfall_with_workbook("Data!$B$2:$B$9")).unwrap();
    assert_eq!(imported.diagnostics.len(), 1, "{:#?}", imported.diagnostics);
    let found = &imported.diagnostics[0];
    assert_eq!(found.code, Code::ChartRangeOutside);
    assert_eq!(
        found.message,
        format!(
            "{WATERFALL_CHART}: Data!$B$2:$B$9: it lies outside the cells of sheet \"Data\" (A1:C4)"
        )
    );
}

#[test]
fn an_extended_chart_formula_inside_its_workbook_imports_without_diagnostics() {
    let imported = import_pptx(&waterfall_with_workbook("Data!$B$2:$B$4")).unwrap();
    assert!(
        imported.diagnostics.is_empty(),
        "{:#?}",
        imported.diagnostics
    );
}
