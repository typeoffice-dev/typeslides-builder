use typecore_model::parts::{CellValue, Sheet};

use super::*;

/// A workbook whose sheet `Data` holds A1:C4.
fn workbook() -> Vec<u8> {
    let mut cells = BTreeMap::new();
    for row in 0..4 {
        for col in 0..3 {
            cells.insert((row, col), CellValue::Number(f64::from(row * 3 + col)));
        }
    }
    crate::xlsx::write(&[Sheet {
        name: "Data".into(),
        cells,
    }])
    .unwrap()
}

/// What the formulas of `chart_xml` name outside the spreadsheet `xlsx`, read within `limits`.
fn outside(chart_xml: &str, elements: &[&str], xlsx: &[u8], limits: &ReadLimits) -> Vec<String> {
    let sheets = used_ranges(xlsx, limits, &mut 0);
    super::outside(chart_xml, elements, &sheets, LISTED)
}

fn chart(formulas: &[&str]) -> String {
    let refs: String = formulas
        .iter()
        .map(|f| format!("<c:numRef><c:f>{f}</c:f></c:numRef>"))
        .collect();
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart">{refs}</c:chartSpace>"#
    )
}

#[test]
fn ranges_inside_the_workbook_pass() {
    let found = outside(
        &chart(&["Data!$B$2:$B$4", "Data!$A$1", "(Data!$A$1,Data!$C$1:$C$4)"]),
        CHART_FORMULA,
        &workbook(),
        &ReadLimits::default(),
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_missing_sheet_or_a_range_past_the_cells_is_named() {
    let found = outside(
        &chart(&["Other!$A$1", "Data!$B$2:$B$9"]),
        CHART_FORMULA,
        &workbook(),
        &ReadLimits::default(),
    );
    assert_eq!(
        found,
        vec![
            "Other!$A$1: its workbook has no sheet \"Other\"".to_owned(),
            "Data!$B$2:$B$9: it lies outside the cells of sheet \"Data\" (A1:C4)".to_owned(),
        ]
    );
}

#[test]
fn a_check_lists_no_more_than_the_formulas_it_is_asked_for() {
    let sheets = used_ranges(&workbook(), &ReadLimits::default(), &mut 0);
    let formulas = chart(&["Other!$A$1", "Data!$A$1", "Other!$A$2", "Other!$A$3"]);
    let listed = |most| super::outside(&formulas, CHART_FORMULA, &sheets, most);
    assert_eq!(
        [listed(0).len(), listed(2).len(), listed(9).len()],
        [0, 2, 3]
    );
    assert!(listed(2)[1].starts_with("Other!$A$2"));
}

#[test]
fn a_formula_with_references_is_read_whole() {
    let found = outside(
        &chart(&["'R&amp;D'!$A$1"]),
        CHART_FORMULA,
        &workbook(),
        &ReadLimits::default(),
    );
    assert_eq!(
        found,
        vec!["'R&D'!$A$1: its workbook has no sheet \"R&D\"".to_owned()]
    );
}

#[test]
fn names_and_other_workbooks_are_not_read() {
    let found = outside(
        &chart(&["SalesTotal", "[1]Data!$Z$99"]),
        CHART_FORMULA,
        &workbook(),
        &ReadLimits::default(),
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_workbook_that_is_not_a_spreadsheet_is_reported() {
    let found = outside(
        &chart(&["Data!$A$1"]),
        CHART_FORMULA,
        b"not a zip",
        &ReadLimits::default(),
    );
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("its workbook cannot be read"),
        "{found:?}"
    );
}

#[test]
fn a_sheet_with_a_dimension_is_read_by_it() {
    let sheet = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="B2:D9"/><sheetData/></worksheet>"#;
    assert_eq!(used_range(sheet), Ok(Some(((1, 1), (8, 3)))));
    let cells = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="3"><c r="C3"/><c r="E3"/></row><row r="7"><c r="D7"/></row></sheetData></worksheet>"#;
    assert_eq!(used_range(cells), Ok(Some(((2, 2), (6, 4)))));
}

/// The relationships part of a chart part, relating `workbook` as its embedded package.
fn workbook_rels(workbook: &str) -> Vec<u8> {
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/package" Target="../embeddings/{workbook}"/></Relationships>"#
    )
    .into_bytes()
}

/// The parts of a chart part named `name` as read: the part, its relationships and the
/// workbook `bytes` it relates as `file`.
fn chart_parts(name: &str, root: Root, file: &str, bytes: Vec<u8>) -> Vec<Part> {
    let part = |name: String, content| Part { name, content };
    let (dir, leaf) = name.rsplit_once('/').unwrap();
    vec![
        part(
            name.to_owned(),
            Content::Typed {
                prolog: String::new(),
                root,
            },
        ),
        part(
            format!("{dir}/_rels/{leaf}.rels"),
            Content::Xml(workbook_rels(file)),
        ),
        part(format!("ppt/embeddings/{file}"), Content::Binary(bytes)),
    ]
}

fn package_of(parts: Vec<Part>) -> Package {
    Package {
        parts,
        strict: false,
        findings: Vec::new(),
    }
}

/// A package as read holding one chart part with `formulas`, related to `workbook` as its
/// embedded package.
fn package(formulas: &[&str], workbook: Vec<u8>) -> Package {
    let root = Root::read("c:chartSpace", chart(formulas).as_bytes())
        .unwrap()
        .unwrap();
    package_of(chart_parts(
        "ppt/charts/chart3.xml",
        root,
        "Microsoft_Excel_Worksheet1.xlsx",
        workbook,
    ))
}

#[test]
fn a_package_chart_is_checked_against_the_workbook_it_relates() {
    let found = package_findings(
        &package(&["Data!$B$2:$B$4", "Data!$B$2:$B$9"], workbook()),
        &ReadLimits::default(),
    );
    assert_eq!(
        found,
        vec![Finding {
            part: "ppt/charts/chart3.xml".into(),
            message: "Data!$B$2:$B$9: it lies outside the cells of sheet \"Data\" (A1:C4)".into(),
        }]
    );
    // A chart with no embedded workbook part is not read.
    let mut lone = package(&["Data!$B$2:$B$9"], workbook());
    lone.parts.pop();
    assert!(package_findings(&lone, &ReadLimits::default()).is_empty());
}

/// An extended chart part whose categories, values and series name are the cells `categories`,
/// `values` and `name`, as PowerPoint writes a waterfall chart.
fn extended_chart(categories: &str, values: &str, name: &str) -> String {
    format!(
        r#"<cx:chartSpace xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chartData><cx:data id="0"><cx:strDim type="cat"><cx:f>{categories}</cx:f><cx:lvl ptCount="3"><cx:pt idx="0">Q1</cx:pt><cx:pt idx="1">Q2</cx:pt><cx:pt idx="2">Q3</cx:pt></cx:lvl></cx:strDim><cx:numDim type="val"><cx:f dir="row">{values}</cx:f><cx:lvl ptCount="3" formatCode="General"><cx:pt idx="0">1</cx:pt><cx:pt idx="1">2</cx:pt><cx:pt idx="2">3</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart><cx:plotArea><cx:plotAreaRegion><cx:series layoutId="waterfall"><cx:tx><cx:txData><cx:f>{name}</cx:f><cx:v>Value</cx:v></cx:txData></cx:tx><cx:dataId val="0"/></cx:series></cx:plotAreaRegion></cx:plotArea></cx:chart></cx:chartSpace>"#
    )
}

fn extended_root(categories: &str, values: &str, name: &str) -> Root {
    Root::read(
        "cx:chartSpace",
        extended_chart(categories, values, name).as_bytes(),
    )
    .unwrap()
    .unwrap()
}

#[test]
fn an_extended_charts_formulas_inside_its_workbook_pass() {
    let package = package_of(chart_parts(
        "ppt/charts/chartEx1.xml",
        extended_root("Data!$A$2:$A$4", "Data!$B$2:$B$4", "Data!$B$1"),
        "Microsoft_Excel_Sheet1.xlsx",
        workbook(),
    ));
    assert_eq!(
        package_findings(&package, &ReadLimits::default()),
        Vec::new()
    );
}

#[test]
fn an_extended_charts_formula_outside_its_workbook_is_named_under_the_part() {
    let package = package_of(chart_parts(
        "ppt/charts/chartEx1.xml",
        extended_root("Data!$A$2:$A$4", "Data!$B$2:$B$9", "Other!$B$1"),
        "Microsoft_Excel_Sheet1.xlsx",
        workbook(),
    ));
    let part = "ppt/charts/chartEx1.xml";
    assert_eq!(
        package_findings(&package, &ReadLimits::default()),
        vec![
            Finding {
                part: part.into(),
                message: "Data!$B$2:$B$9: it lies outside the cells of sheet \"Data\" (A1:C4)"
                    .into(),
            },
            Finding {
                part: part.into(),
                message: "Other!$B$1: its workbook has no sheet \"Other\"".into(),
            },
        ]
    );
}

#[test]
fn an_extended_charts_defined_names_are_not_read() {
    // A defined name and a range of another workbook are not ranges this check reads.
    let package = package_of(chart_parts(
        "ppt/charts/chartEx1.xml",
        extended_root("SalesCategories", "SalesTotal", "[1]Data!$Z$99"),
        "Microsoft_Excel_Sheet1.xlsx",
        workbook(),
    ));
    assert_eq!(
        package_findings(&package, &ReadLimits::default()),
        Vec::new()
    );
}

#[test]
fn a_chart_and_an_extended_chart_are_each_checked_against_their_own_workbook() {
    let other = crate::xlsx::write(&[Sheet {
        name: "Other".into(),
        cells: BTreeMap::from([((0, 0), CellValue::Number(1.0))]),
    }])
    .unwrap();
    let chart_root = Root::read("c:chartSpace", chart(&["Data!$B$2:$B$4"]).as_bytes())
        .unwrap()
        .unwrap();
    let mut parts = chart_parts(
        "ppt/charts/chart1.xml",
        chart_root,
        "Microsoft_Excel_Worksheet1.xlsx",
        workbook(),
    );
    parts.extend(chart_parts(
        "ppt/charts/chartEx1.xml",
        extended_root("Data!$A$2:$A$4", "Data!$B$2:$B$4", "Data!$B$1"),
        "Microsoft_Excel_Sheet1.xlsx",
        other,
    ));
    let found = package_findings(&package_of(parts), &ReadLimits::default());
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(
        found.iter().all(|f| f.part == "ppt/charts/chartEx1.xml"),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .all(|f| f.message.ends_with("its workbook has no sheet \"Data\"")),
        "{found:?}"
    );
}

#[test]
fn an_extended_charts_name_formula_outside_its_workbook_is_named() {
    let xml = extended_chart("Data!$A$2:$A$4", "Data!$B$2:$B$4", "Data!$B$1").replacen(
        r#"<cx:f dir="row">Data!$B$2:$B$4</cx:f>"#,
        r#"<cx:f dir="row">Data!$B$2:$B$4</cx:f><cx:nf>Data!$D$1</cx:nf>"#,
        1,
    );
    let root = Root::read("cx:chartSpace", xml.as_bytes())
        .unwrap()
        .unwrap();
    let package = package_of(chart_parts(
        "ppt/charts/chartEx1.xml",
        root,
        "Microsoft_Excel_Sheet1.xlsx",
        workbook(),
    ));
    assert_eq!(
        package_findings(&package, &ReadLimits::default()),
        vec![Finding {
            part: "ppt/charts/chartEx1.xml".into(),
            message: "Data!$D$1: it lies outside the cells of sheet \"Data\" (A1:C4)".into(),
        }]
    );
}

/// A workbook of two sheets, `Data` and `More`, whose parts `first` and `second` each hold
/// A1:C4 padded to `size` bytes; the two sheets name one part when `first == second`.
fn padded_workbook(first: &str, second: &str, size: usize) -> Vec<u8> {
    use std::io::Write;
    let book = format!(
        r#"<workbook xmlns="{MAIN}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/><sheet name="More" sheetId="2" r:id="rId2"/></sheets></workbook>"#
    );
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/{first}"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/{second}"/></Relationships>"#
    );
    let mut sheet = format!(r#"<worksheet xmlns="{MAIN}"><dimension ref="A1:C4"/><sheetData/>"#);
    sheet.push_str(&" ".repeat(size.saturating_sub(sheet.len() + 12)));
    sheet.push_str("</worksheet>");
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut parts = vec![
        ("xl/workbook.xml".to_owned(), book),
        ("xl/_rels/workbook.xml.rels".to_owned(), rels),
        (format!("xl/worksheets/{first}"), sheet.clone()),
    ];
    if first != second {
        parts.push((format!("xl/worksheets/{second}"), sheet));
    }
    for (name, text) in parts {
        zip.start_file(name, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Limits under which one padded sheet reads and two do not.
fn one_sheet() -> ReadLimits {
    ReadLimits {
        part_bytes: 1 << 20,
        total_bytes: 1 << 20,
        ..ReadLimits::default()
    }
}

#[test]
fn a_workbook_whose_sheets_inflate_past_the_package_limit_together_is_refused() {
    let xlsx = padded_workbook("sheet1.xml", "sheet2.xml", 600 << 10);
    let formulas = chart(&["Data!$A$1", "More!$A$1"]);
    assert_eq!(
        outside(&formulas, CHART_FORMULA, &xlsx, &ReadLimits::default()),
        Vec::<String>::new()
    );
    let found = outside(&formulas, CHART_FORMULA, &xlsx, &one_sheet());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("package limit of 1048576 bytes at the part xl/worksheets/sheet2.xml"),
        "{found:?}"
    );
}

#[test]
fn a_sheet_part_two_sheets_name_is_inflated_once() {
    let xlsx = padded_workbook("sheet1.xml", "sheet1.xml", 600 << 10);
    let formulas = chart(&["Data!$A$1", "More!$A$1"]);
    assert_eq!(
        outside(&formulas, CHART_FORMULA, &xlsx, &one_sheet()),
        Vec::<String>::new()
    );
}

#[test]
fn a_workbook_many_charts_name_is_read_once() {
    let limits = ReadLimits::default();
    let mut workbooks = Workbooks::new(&limits);
    let mut loads = 0;
    for _ in 0..3 {
        let sheets = workbooks.sheets("book.xlsx", || {
            loads += 1;
            Some(workbook())
        });
        assert!(matches!(sheets, Some(Ok(sheets)) if sheets.contains_key("Data")));
        // Neither is one there are no bytes of asked for again.
        assert!(
            workbooks
                .sheets("none.xlsx", || {
                    loads += 10;
                    None::<Vec<u8>>
                })
                .is_none()
        );
    }
    assert_eq!(loads, 11);
}

#[test]
fn the_workbooks_of_a_deck_are_read_for_a_bounded_number_of_bytes_together() {
    let limits = ReadLimits {
        xml_part_bytes: 700 << 10,
        ..ReadLimits::default()
    };
    let mut workbooks = Workbooks {
        bound: 1 << 20,
        ..Workbooks::new(&limits)
    };
    let mut read = |name: &str, xlsx: Vec<u8>| match workbooks.sheets(name, || Some(xlsx)) {
        Some(Ok(_)) => "read".to_owned(),
        Some(Err(reason)) => reason.clone(),
        None => "none".to_owned(),
    };
    let padded = || padded_workbook("sheet1.xml", "sheet1.xml", 600 << 10);
    assert_eq!(read("a", padded()), "read");
    // One refused for its size counts as much as the largest part may hold.
    let refused = read("b", padded_workbook("sheet1.xml", "sheet1.xml", 800 << 10));
    assert!(refused.contains("716800 bytes"), "{refused}");
    let past = read("c", workbook());
    assert!(past.contains("1048576 bytes of XML together"), "{past}");
    assert_eq!(read("a", padded()), "read", "one read before stays read");
}

#[test]
fn a_package_check_reads_its_workbooks_within_the_limits_it_is_given() {
    let xlsx = padded_workbook("sheet1.xml", "sheet2.xml", 600 << 10);
    let package = package(&["Data!$A$1"], xlsx);
    assert_eq!(
        package_findings(&package, &ReadLimits::default()),
        Vec::new()
    );
    let found = package_findings(&package, &one_sheet());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("read limit"), "{found:?}");
}

#[test]
fn a_workbook_whose_sheets_inflate_past_the_xml_limit_together_is_refused() {
    let xlsx = padded_workbook("sheet1.xml", "sheet2.xml", 600 << 10);
    let formulas = chart(&["Data!$A$1", "More!$A$1"]);
    let limits = ReadLimits {
        total_xml_bytes: 1 << 20,
        ..ReadLimits::default()
    };
    let found = outside(&formulas, CHART_FORMULA, &xlsx, &limits);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("XML limit of 1048576 bytes at the part xl/worksheets/sheet2.xml"),
        "{found:?}"
    );
}
