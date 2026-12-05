//! A chart's embedded workbook written as a spreadsheet: one worksheet per sheet, numbers
//! as values and text as inline strings, in a ZIP with the package's fixed timestamp so
//! the same cells always give the same bytes.
//!
//! A cell holds a number Excel can read. A cell value that is not finite (an infinity or a
//! NaN) has no spelling a `<v>` can state: Excel asks to repair a workbook that spells one
//! `inf` or `NaN`, and it stores the result of a formula that overflows as the error
//! `#NUM!`, which is what these cells are written as. [MS-OI29500] 18.3.1.96 lists the errors a
//! `t="e"` cell holds (`#NUM!` among them) and 18.10.1.60 says Excel refuses `INF`, `-INF` and
//! `NaN`.

use std::io::{Cursor, Write};

use typecore_model::parts::{CellValue, Sheet};

use crate::PptxError;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_DOCUMENT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
const WORKSHEET: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n";

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `0` → `A`, `25` → `Z`, `26` → `AA`.
pub fn column_name(mut col: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (col % 26) as u8);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// The error a cell holds in place of a number that is not finite: the one Excel stores for a
/// formula whose value overflows (`10^400`, `9E307*10` and `-9E307*10` alike) or is not a number
/// (`SQRT(-1)`).
const NOT_A_NUMBER: &str = "#NUM!";

/// A finite number as the shortest text that reads back as it. Digits stand as they are from
/// 1e-6 up to 1e21, as JavaScript spells a number; beyond that the exponent form is used, since
/// Excel asks to repair a workbook with a `<v>` of 255 or more characters and the plain digits
/// of 1e300 are 301.
fn number(n: f64) -> String {
    if n != 0.0 && !(1e-6..1e21).contains(&n.abs()) {
        format!("{n:e}")
    } else {
        format!("{n}")
    }
}

fn worksheet(sheet: &Sheet) -> String {
    let mut out = format!(r#"{DECLARATION}<worksheet xmlns="{MAIN}"><sheetData>"#);
    let mut row = None;
    for ((r, c), value) in &sheet.cells {
        if row != Some(*r) {
            if row.is_some() {
                out.push_str("</row>");
            }
            out.push_str(&format!(r#"<row r="{}">"#, r + 1));
            row = Some(*r);
        }
        let reference = format!("{}{}", column_name(*c), r + 1);
        match value {
            CellValue::Number(n) if n.is_finite() => {
                out.push_str(&format!(r#"<c r="{reference}"><v>{}</v></c>"#, number(*n)))
            }
            CellValue::Number(_) => out.push_str(&format!(
                r#"<c r="{reference}" t="e"><v>{NOT_A_NUMBER}</v></c>"#
            )),
            CellValue::Text(t) => out.push_str(&format!(
                r#"<c r="{reference}" t="inlineStr"><is><t>{}</t></is></c>"#,
                escape(t)
            )),
        }
    }
    if row.is_some() {
        out.push_str("</row>");
    }
    out.push_str("</sheetData></worksheet>");
    out
}

/// The spreadsheet that holds `sheets`.
pub fn write(sheets: &[Sheet]) -> Result<Vec<u8>, PptxError> {
    let mut types = format!(
        r#"{DECLARATION}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>"#
    );
    let mut workbook = format!(
        r#"{DECLARATION}<workbook xmlns="{MAIN}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>"#
    );
    let mut workbook_rels = format!(r#"{DECLARATION}<Relationships xmlns="{RELS}">"#);
    let mut parts: Vec<(String, String)> = Vec::new();
    for (i, sheet) in sheets.iter().enumerate() {
        let n = i + 1;
        types.push_str(&format!(
            r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        ));
        workbook.push_str(&format!(
            r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
            escape(&sheet.name)
        ));
        workbook_rels.push_str(&format!(
            r#"<Relationship Id="rId{n}" Type="{WORKSHEET}" Target="worksheets/sheet{n}.xml"/>"#
        ));
        parts.push((format!("xl/worksheets/sheet{n}.xml"), worksheet(sheet)));
    }
    types.push_str("</Types>");
    workbook.push_str("</sheets></workbook>");
    workbook_rels.push_str("</Relationships>");
    let root_rels = format!(
        r#"{DECLARATION}<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{OFFICE_DOCUMENT}" Target="xl/workbook.xml"/></Relationships>"#
    );
    let mut all = vec![
        ("[Content_Types].xml".to_string(), types),
        ("_rels/.rels".to_string(), root_rels),
        ("xl/workbook.xml".to_string(), workbook),
        ("xl/_rels/workbook.xml.rels".to_string(), workbook_rels),
    ];
    all.extend(parts);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    for (name, text) in all {
        zip.start_file(name.as_str(), options)
            .map_err(|e| PptxError::Zip(e.to_string()))?;
        zip.write_all(text.as_bytes())?;
    }
    let out = zip.finish().map_err(|e| PptxError::Zip(e.to_string()))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn columns_are_named_like_a_spreadsheet() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(701), "ZZ");
        assert_eq!(column_name(702), "AAA");
    }

    #[test]
    fn cells_become_rows_of_values_and_inline_strings() {
        let mut cells = BTreeMap::new();
        cells.insert((0, 1), CellValue::Text("매출 & 이익".into()));
        cells.insert((1, 0), CellValue::Text("Q1".into()));
        cells.insert((1, 1), CellValue::Number(12.5));
        let sheet = Sheet {
            name: "Sheet1".into(),
            cells,
        };
        let xml = worksheet(&sheet);
        assert!(
            xml.contains(
                r#"<row r="1"><c r="B1" t="inlineStr"><is><t>매출 &amp; 이익</t></is></c></row>"#
            ),
            "{xml}"
        );
        assert!(xml.contains(r#"<row r="2"><c r="A2" t="inlineStr"><is><t>Q1</t></is></c><c r="B2"><v>12.5</v></c></row>"#), "{xml}");
        assert_eq!(
            write(std::slice::from_ref(&sheet)).unwrap(),
            write(&[sheet]).unwrap(),
            "the same cells give the same bytes"
        );
    }

    #[test]
    fn a_number_that_is_not_finite_is_an_error_cell_never_the_text_of_a_float() {
        let mut cells = BTreeMap::new();
        cells.insert((0, 0), CellValue::Number(f64::INFINITY));
        cells.insert((0, 1), CellValue::Number(f64::NEG_INFINITY));
        cells.insert((0, 2), CellValue::Number(f64::NAN));
        cells.insert((0, 3), CellValue::Number(12.5));
        let xml = worksheet(&Sheet {
            name: "Sheet1".into(),
            cells,
        });
        assert!(
            xml.contains(
                r#"<row r="1"><c r="A1" t="e"><v>#NUM!</v></c><c r="B1" t="e"><v>#NUM!</v></c><c r="C1" t="e"><v>#NUM!</v></c><c r="D1"><v>12.5</v></c></row>"#
            ),
            "{xml}"
        );
    }

    #[test]
    fn a_number_of_any_magnitude_is_spelled_in_a_length_excel_reads() {
        for (n, text) in [
            (12.5, "12.5"),
            (-3.0, "-3"),
            (0.0, "0"),
            (0.000001, "0.000001"),
            (1e20, "100000000000000000000"),
            (1e21, "1e21"),
            (1.5e-7, "1.5e-7"),
            (-1e-300, "-1e-300"),
            (1e300, "1e300"),
            (f64::MAX, "1.7976931348623157e308"),
            (5e-324, "5e-324"),
        ] {
            assert_eq!(number(n), text);
            assert_eq!(number(n).parse::<f64>().unwrap(), n, "{text} reads back");
        }
    }
}
