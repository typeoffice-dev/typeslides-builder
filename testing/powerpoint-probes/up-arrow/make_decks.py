"""Writes up-arrow.pptx and manifest.json into <out-dir>.

One shape per slide, filled 4472C4 with no outline, no text and no shape style, so each
PDF page holds one filled path: upArrow at several frames and adjust values, then a
downArrow and an upDownArrow at the default frame, whose vertex order the standard states
and which show whether PowerPoint's PDF keeps a preset's vertex order.

A shape that states any adjust value states both: PowerPoint 16.113 asks to repair a deck
whose upArrow or downArrow holds an `a:avLst` with `adj1` alone or `adj2` alone.

Usage: python3 -I make_decks.py <out-dir>
"""

import json
import sys

from lxml import etree
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE
from pptx.oxml.ns import qn
from pptx.util import Emu

DEFAULTS = {"adj1": 50000, "adj2": 50000}
# (case, preset, x, y, cx, cy, adjust values); offsets and sizes in EMU.
CASES = [
    ("default", "upArrow", 914400, 457200, 1828800, 2743200, {}),
    ("adj-25000-75000", "upArrow", 914400, 457200, 1828800, 2743200, {"adj1": 25000, "adj2": 75000}),
    ("adj-100000-100000", "upArrow", 914400, 457200, 1828800, 2743200, {"adj1": 100000, "adj2": 100000}),
    ("adj1-0", "upArrow", 914400, 457200, 1828800, 2743200, {"adj1": 0, "adj2": 50000}),
    ("wide-default", "upArrow", 914400, 1828800, 5486400, 914400, {}),
    ("wide-adj2-150000", "upArrow", 914400, 1828800, 5486400, 914400, {"adj2": 150000}),
    ("tall-adj2-300000", "upArrow", 914400, 457200, 914400, 5029200, {"adj2": 300000}),
    ("tall-adj2-700000", "upArrow", 914400, 457200, 914400, 5029200, {"adj2": 700000}),
    ("odd-frame", "upArrow", 1000001, 600007, 1234567, 2345678, {"adj1": 33333, "adj2": 66667}),
    ("control-downArrow", "downArrow", 914400, 457200, 1828800, 2743200, {}),
    ("control-upDownArrow", "upDownArrow", 914400, 457200, 1828800, 2743200, {}),
]
SHAPES = {
    "upArrow": MSO_SHAPE.UP_ARROW,
    "downArrow": MSO_SHAPE.DOWN_ARROW,
    "upDownArrow": MSO_SHAPE.UP_DOWN_ARROW,
}


def main():
    out = sys.argv[1]
    prs = Presentation()
    prs.slide_width = Emu(9144000)
    prs.slide_height = Emu(6858000)
    manifest = []
    for case, prst, x, y, cx, cy, adjust in CASES:
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        sh = slide.shapes.add_shape(SHAPES[prst], Emu(x), Emu(y), Emu(cx), Emu(cy))
        sh.name = case
        sp = sh._element
        style = sp.find(qn("p:style"))
        if style is not None:
            sp.remove(style)
        geom = sp.spPr.find(qn("a:prstGeom"))
        if geom.get("prst") != prst:
            sys.exit(f"{case}: python-pptx wrote prst={geom.get('prst')}")
        av = geom.find(qn("a:avLst"))
        for gd in list(av):
            av.remove(gd)
        if adjust:
            adjust = {**DEFAULTS, **adjust}
        for name, value in adjust.items():
            etree.SubElement(av, qn("a:gd"), name=name, fmla=f"val {value}")
        fill = etree.SubElement(sp.spPr, qn("a:solidFill"))
        etree.SubElement(fill, qn("a:srgbClr"), val="4472C4")
        ln = etree.SubElement(sp.spPr, qn("a:ln"))
        etree.SubElement(ln, qn("a:noFill"))
        manifest.append({"case": case, "preset": prst, "x": x, "y": y, "cx": cx, "cy": cy,
                         "adjust": adjust})
    prs.save(f"{out}/up-arrow.pptx")
    with open(f"{out}/manifest.json", "w") as f:
        json.dump(manifest, f, indent=1)


if __name__ == "__main__":
    main()
