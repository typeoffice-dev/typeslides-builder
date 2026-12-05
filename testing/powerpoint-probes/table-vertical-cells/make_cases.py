"""Write the vertical table cell probe deck: how tall PowerPoint makes a row whose
only text is in a cell turned by `a:tcPr@vert`.

    python3 -I make_cases.py <out.pptx>

One slide per case, each holding a one-row, one-column table 3 cm wide whose cell holds
one line of 18 pt Calibri. A table's name is its case: the direction, the margins the
cell states (`tb` puts 1 cm on top and bottom and none on the sides, `lr` the reverse,
`none` none at all), and the height its row states in hundredths of a centimetre.
"""
import sys

from pptx import Presentation
from pptx.oxml.ns import qn
from pptx.util import Cm, Pt

TEXT = "Words turned in a cell"
CASES = [
    (vert, margins, row)
    for vert in ("horz", "vert", "vert270", "eaVert")
    for margins in ("tb", "lr", "none")
    for row in (50, 1)
]


def main():
    prs = Presentation()
    for vert, margins, row in CASES:
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        frame = slide.shapes.add_table(1, 1, Cm(2), Cm(2), Cm(3), Cm(row / 100))
        frame.name = f"{vert}-{margins}-{row}"
        table = frame.table
        table.rows[0].height = Cm(row / 100)
        cell = table.cell(0, 0)
        cell.text = TEXT
        run = cell.text_frame.paragraphs[0].runs[0]
        run.font.size = Pt(18)
        run.font.name = "Calibri"
        tc_pr = cell._tc.get_or_add_tcPr()
        big, none = str(Cm(1)), "0"
        tb, lr = margins == "tb", margins == "lr"
        tc_pr.set("marT", big if tb else none)
        tc_pr.set("marB", big if tb else none)
        tc_pr.set("marL", big if lr else none)
        tc_pr.set("marR", big if lr else none)
        if vert != "horz":
            tc_pr.set("vert", vert)
    prs.save(sys.argv[1])


if __name__ == "__main__":
    main()
