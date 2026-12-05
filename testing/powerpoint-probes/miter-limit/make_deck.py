"""Writes miter-limit.pptx and manifest.json into <out-dir>.

One slide per case. Each slide holds four open chevrons drawn as custom geometry, stroked
12 pt in 4472C4 with a miter join, apex up, with apex angles of 90, 60, 36 and 20 degrees,
whose miter ratios (1 / sin(angle / 2)) are 1.41, 2.00, 3.24 and 5.76. A case states the
join's `lim` (ST_PositivePercentage), or none. Where the limit allows the miter, the
stroke's top reaches half the line width / sin(angle / 2) above the apex; where it cuts the
miter, a bevel reaches half the line width * sin(angle / 2).

Usage: python3 -I make_deck.py <out-dir>
"""

import json
import math
import sys

from lxml import etree
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE
from pptx.oxml.ns import qn
from pptx.util import Emu

EMU_PER_IN = 914400
LINE_EMU = 152400  # 12 pt
HEIGHT_EMU = 1371600  # 1.5 in
APEX_Y_EMU = 2286000  # 2.5 in from the slide's top
ANGLES = [90, 60, 36, 20]
CENTRES_IN = [1.5, 3.9, 6.1, 8.3]
# (case, lim or None)
CASES = [
    ("unstated", None),
    ("lim-0", 0),
    ("lim-100000", 100000),
    ("lim-150000", 150000),
    ("lim-200000", 200000),
    ("lim-300000", 300000),
    ("lim-400000", 400000),
    ("lim-800000", 800000),
]


def chevron(slide, name, centre_emu, angle, lim):
    half = round(HEIGHT_EMU * math.tan(math.radians(angle / 2)))
    width = 2 * half
    sh = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, Emu(centre_emu - half), Emu(APEX_Y_EMU),
                                Emu(width), Emu(HEIGHT_EMU))
    sh.name = name
    sp = sh._element
    style = sp.find(qn("p:style"))
    if style is not None:
        sp.remove(style)
    sp_pr = sp.spPr
    sp_pr.remove(sp_pr.find(qn("a:prstGeom")))
    cust = etree.Element(qn("a:custGeom"))
    for tag in ("a:avLst", "a:gdLst", "a:ahLst", "a:cxnLst"):
        etree.SubElement(cust, qn(tag))
    etree.SubElement(cust, qn("a:rect"), l="0", t="0", r="r", b="b")
    path_lst = etree.SubElement(cust, qn("a:pathLst"))
    path = etree.SubElement(path_lst, qn("a:path"), w=str(width), h=str(HEIGHT_EMU), fill="none")
    for tag, (x, y) in (("a:moveTo", (0, HEIGHT_EMU)), ("a:lnTo", (half, 0)),
                        ("a:lnTo", (width, HEIGHT_EMU))):
        etree.SubElement(etree.SubElement(path, qn(tag)), qn("a:pt"), x=str(x), y=str(y))
    sp_pr.find(qn("a:xfrm")).addnext(cust)
    etree.SubElement(sp_pr, qn("a:noFill"))
    ln = etree.SubElement(sp_pr, qn("a:ln"), w=str(LINE_EMU), cap="flat")
    fill = etree.SubElement(ln, qn("a:solidFill"))
    etree.SubElement(fill, qn("a:srgbClr"), val="4472C4")
    miter = etree.SubElement(ln, qn("a:miter"))
    if lim is not None:
        miter.set("lim", str(lim))
    return {"name": name, "angle": angle, "apex_x_emu": centre_emu, "apex_y_emu": APEX_Y_EMU}


def main():
    out = sys.argv[1]
    prs = Presentation()
    prs.slide_width = Emu(9144000)
    prs.slide_height = Emu(6858000)
    manifest = []
    for case, lim in CASES:
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        shapes = [chevron(slide, f"{case}-{angle}", round(c * EMU_PER_IN), angle, lim)
                  for angle, c in zip(ANGLES, CENTRES_IN)]
        manifest.append({"case": case, "lim": lim, "line_emu": LINE_EMU, "shapes": shapes})
    prs.save(f"{out}/miter-limit.pptx")
    with open(f"{out}/manifest.json", "w") as f:
        json.dump(manifest, f, indent=1)


if __name__ == "__main__":
    main()
