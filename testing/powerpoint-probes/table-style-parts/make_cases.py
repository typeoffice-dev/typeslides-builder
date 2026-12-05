"""Write the table-style precedence probe decks into a directory.

    python3 -I make_cases.py <out-dir>

Each deck holds one 4 by 4 table whose style gives every part it states a fill of its
own colour, so the colour PowerPoint reports for a cell names the part that won there.
"""
import os
import sys

from lxml import etree
from pptx import Presentation
from pptx.oxml.ns import qn
from pptx.util import Cm

STYLE_ID = "{5A4C2B9D-0000-4000-8000-0000000000AA}"
# Every part of a:CT_TableStyle in schema order, each with a colour of its own.
PARTS = [
    ("wholeTbl", "101010"), ("band1H", "202020"), ("band2H", "303030"),
    ("band1V", "404040"), ("band2V", "505050"), ("lastCol", "606060"),
    ("firstCol", "707070"), ("lastRow", "808080"), ("seCell", "909090"),
    ("swCell", "A0A0A0"), ("firstRow", "B0B0B0"), ("neCell", "C0C0C0"),
    ("nwCell", "D0D0D0"),
]
CASES = {
    "A_all_parts": [p for p, _ in PARTS],
    "B_no_corners": [p for p, _ in PARTS if not p.endswith("Cell")],
    "C_bands_only": ["wholeTbl", "band1H", "band2H", "band1V", "band2V"],
    "D_row_bands_only": ["wholeTbl", "band1H", "band2H"],
    "E_row_bands_and_edges": ["wholeTbl", "band1H", "band2H", "firstRow", "lastRow"],
    "F_column_bands_and_first_column": ["wholeTbl", "band1V", "band2V", "firstCol"],
}
A = "http://schemas.openxmlformats.org/drawingml/2006/main"


def style_xml(parts):
    body = "".join(
        f'<a:{name}><a:tcStyle><a:fill><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill></a:fill></a:tcStyle></a:{name}>'
        for name, colour in PARTS
        if name in parts
    )
    return (
        f'<a:tblStyleLst xmlns:a="{A}" def="{STYLE_ID}">'
        f'<a:tblStyle styleId="{STYLE_ID}" styleName="Probe">{body}</a:tblStyle></a:tblStyleLst>'
    ).encode()


def deck(parts, path):
    prs = Presentation()
    slide = prs.slides.add_slide(prs.slide_layouts[6])
    frame = slide.shapes.add_table(4, 4, Cm(2), Cm(2), Cm(16), Cm(8))
    frame.name = "Probe table"
    tbl = frame.table._tbl
    tbl_pr = tbl.tblPr
    for flag in ("firstRow", "lastRow", "firstCol", "lastCol", "bandRow", "bandCol"):
        tbl_pr.set(flag, "1")
    style_id = tbl_pr.find(qn("a:tableStyleId"))
    if style_id is None:
        style_id = etree.SubElement(tbl_pr, qn("a:tableStyleId"))
    style_id.text = STYLE_ID
    # Each cell states no fill of its own, so the style decides.
    for tc in tbl.iter(qn("a:tc")):
        tc_pr = tc.find(qn("a:tcPr"))
        if tc_pr is not None:
            for child in list(tc_pr):
                tc_pr.remove(child)
    table_styles = next(
        p for p in prs.part.package.iter_parts() if str(p.partname) == "/ppt/tableStyles.xml"
    )
    table_styles._blob = style_xml(parts)
    prs.save(path)


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, parts in CASES.items():
        deck(parts, os.path.join(out, f"{name}.pptx"))


if __name__ == "__main__":
    main()
