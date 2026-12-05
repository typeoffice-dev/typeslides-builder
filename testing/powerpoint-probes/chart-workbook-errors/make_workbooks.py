"""Writes the workbooks the Excel half of the chart workbook errors probe opens, one case per
workbook, since a cell Excel asks to repair the workbook for would hide the cases beside it.

Usage: python3 -I make_workbooks.py <out dir>
Writes into <out dir>:

- `formula-<n>.xlsx`: one cell `B1` holding a formula that overflows or fails (`FORMULAS`), with no
  cached value and `fullCalcOnLoad`, so Excel computes it on load;
- `number-<n>.xlsx`: one numeric cell `B1` holding a `<v>` text (`NUMBERS`), the spellings
  `typeslides-pptx` wrote for a non-finite number and numbers of extreme magnitude;
- `errors.xlsx`: a row per error kind (`ERRORS`) with numbers either side of an error cell, the
  data of the chart `excel-chart.applescript` adds.
"""

import os
import sys
import zipfile

OUT = sys.argv[1]

MAIN = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
RELS = "http://schemas.openxmlformats.org/package/2006/relationships"
DECL = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\r\n'

# Formulas; the first group loads, the last two state a literal past Excel's range.
FORMULAS = [
    "9E307*10",
    "-9E307*10",
    "9E307+9E307",
    "EXP(1000)",
    "10^400",
    "0/0",
    "1/0",
    "SQRT(-1)",
    "NA()",
    "1E308*10",
    "1.7976931348623157E308",
]
# `<v>` texts of a numeric cell.
NUMBERS = [
    "inf", "-inf", "INF", "Infinity", "NaN", "nan",
    "1E+308", "1.7976931348623157E+308", "1E+400", "5E-324", "2.2250738585072014E-308",
    "1e300", "1e-300", "1.5e-7", "0.0000001",
    "1" + "0" * 20, "1" + "0" * 250, "1" + "0" * 253, "1" + "0" * 254, "1" + "0" * 300, "0." + "0" * 299 + "1",
]
# (label, error text)
ERRORS = [("num", "#NUM!"), ("div0", "#DIV/0!"), ("na", "#N/A"), ("value", "#VALUE!")]


def label(r, text):
    return f'<c r="A{r}" t="inlineStr"><is><t>{text}</t></is></c>'


def sheet(rows, extra=""):
    return f'{DECL}<worksheet xmlns="{MAIN}"><sheetData>{"".join(rows)}</sheetData>{extra}</worksheet>'


def package(path, sheet_xml, calc=""):
    types = (
        f'{DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'
        '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>'
        "</Types>"
    )
    root = (
        f'{DECL}<Relationships xmlns="{RELS}"><Relationship Id="rId1" '
        'Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>'
    )
    workbook = (
        f'{DECL}<workbook xmlns="{MAIN}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
        f'<sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets>{calc}</workbook>'
    )
    workbook_rels = (
        f'{DECL}<Relationships xmlns="{RELS}"><Relationship Id="rId1" '
        'Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>'
    )
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", types)
        z.writestr("_rels/.rels", root)
        z.writestr("xl/workbook.xml", workbook)
        z.writestr("xl/_rels/workbook.xml.rels", workbook_rels)
        z.writestr("xl/worksheets/sheet1.xml", sheet_xml)


os.makedirs(OUT, exist_ok=True)
for n, f in enumerate(FORMULAS, 1):
    package(
        os.path.join(OUT, f"formula-{n}.xlsx"),
        sheet([f'<row r="1">{label(1, f)}<c r="B1"><f>{f}</f></c></row>']),
        '<calcPr calcId="191029" fullCalcOnLoad="1"/>',
    )
for n, v in enumerate(NUMBERS, 1):
    package(
        os.path.join(OUT, f"number-{n}.xlsx"),
        sheet([f'<row r="1">{label(1, v[:20])}<c r="B1"><v>{v}</v></c></row>']),
    )
rows = []
for i, (name, e) in enumerate(ERRORS, 1):
    rows.append(
        f'<row r="{i}">{label(i, name)}<c r="B{i}"><v>10</v></c><c r="C{i}"><v>20</v></c>'
        f'<c r="D{i}" t="e"><v>{e}</v></c><c r="E{i}"><v>30</v></c></row>'
    )
package(os.path.join(OUT, "errors.xlsx"), sheet(rows))
