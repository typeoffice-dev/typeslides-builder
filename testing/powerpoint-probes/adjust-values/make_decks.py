"""Writes one deck per case into <out-dir>, and decks.txt listing them.

Each deck holds one slide with one preset shape whose `a:avLst` states the adjust values the
case names, each at the preset's default value (ECMA-376 presetShapeDefinitions.xml), so a
case differs from the preset's own drawing only in which values `a:avLst` states. The decks
go through `testing/powerpoint-open/run.sh`, which records whether PowerPoint opens each one
as written or asks to repair it.

Usage: python3 -I make_decks.py <out-dir>
"""

import sys

from lxml import etree
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE
from pptx.oxml.ns import qn
from pptx.util import Emu

# Each preset's adjust values and their defaults, in the order the standard lists them.
DEFAULTS = {
    "roundRect": [("adj", 16667)],
    "upArrow": [("adj1", 50000), ("adj2", 50000)],
    "rightArrow": [("adj1", 50000), ("adj2", 50000)],
    "leftRightArrow": [("adj1", 50000), ("adj2", 50000)],
    "wedgeRectCallout": [("adj1", -20833), ("adj2", 62500)],
    "star5": [("adj", 19098), ("hf", 105146), ("vf", 110557)],
    "blockArc": [("adj1", 10800000), ("adj2", 0), ("adj3", 25000)],
    "curvedRightArrow": [("adj1", 25000), ("adj2", 50000), ("adj3", 25000)],
    "wedgeRoundRectCallout": [("adj1", -20833), ("adj2", 62500), ("adj3", 16667)],
    "bentArrow": [("adj1", 25000), ("adj2", 25000), ("adj3", 25000), ("adj4", 43750)],
    "borderCallout1": [("adj1", 18750), ("adj2", -8333), ("adj3", 112500), ("adj4", -38333)],
    "uturnArrow": [("adj1", 25000), ("adj2", 25000), ("adj3", 25000), ("adj4", 43750), ("adj5", 75000)],
    "circularArrow": [("adj1", 12500), ("adj2", 1142319), ("adj3", 20457681), ("adj4", 10800000), ("adj5", 12500)],
    "callout3": [("adj1", 18750), ("adj2", -8333), ("adj3", 18750), ("adj4", -16667),
                 ("adj5", 100000), ("adj6", -16667), ("adj7", 112963), ("adj8", -8333)],
}
ALL = None
# (case, preset, the adjust names `a:avLst` states, in the order written; ALL for every one).
CASES = [
    ("upArrow-adj1", "upArrow", ["adj1"]),
    ("rightArrow-adj2", "rightArrow", ["adj2"]),
    ("leftRightArrow-adj1", "leftRightArrow", ["adj1"]),
    ("wedgeRectCallout-adj1", "wedgeRectCallout", ["adj1"]),
    ("wedgeRectCallout-adj2", "wedgeRectCallout", ["adj2"]),
    ("star5-adj", "star5", ["adj"]),
    ("star5-adj-hf", "star5", ["adj", "hf"]),
    ("blockArc-adj3", "blockArc", ["adj3"]),
    ("curvedRightArrow-adj1-adj2", "curvedRightArrow", ["adj1", "adj2"]),
    ("wedgeRoundRectCallout-adj3", "wedgeRoundRectCallout", ["adj3"]),
    ("bentArrow-adj1", "bentArrow", ["adj1"]),
    ("bentArrow-adj1-adj2-adj3", "bentArrow", ["adj1", "adj2", "adj3"]),
    ("borderCallout1-adj4", "borderCallout1", ["adj4"]),
    ("uturnArrow-adj5", "uturnArrow", ["adj5"]),
    ("circularArrow-adj1", "circularArrow", ["adj1"]),
    ("callout3-adj1", "callout3", ["adj1"]),
    ("rightArrow-reversed", "rightArrow", ["adj2", "adj1"]),
    ("rightArrow-extra", "rightArrow", ["adj1", "adj2", "adj3"]),
    ("roundRect-foreign", "roundRect", ["adj1"]),
    ("rightArrow-all", "rightArrow", ALL),
    ("star5-all", "star5", ALL),
    ("bentArrow-all", "bentArrow", ALL),
    ("callout3-all", "callout3", ALL),
    ("roundRect-adj", "roundRect", ALL),
    ("star5-empty", "star5", []),
]


def main():
    out = sys.argv[1]
    paths = []
    for case, prst, names in CASES:
        prs = Presentation()
        prs.slide_width = Emu(9144000)
        prs.slide_height = Emu(6858000)
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        sh = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, Emu(1828800), Emu(1371600),
                                    Emu(3657600), Emu(2743200))
        sh.name = case
        sp = sh._element
        style = sp.find(qn("p:style"))
        if style is not None:
            sp.remove(style)
        geom = sp.spPr.find(qn("a:prstGeom"))
        geom.set("prst", prst)
        av = geom.find(qn("a:avLst"))
        for gd in list(av):
            av.remove(gd)
        defaults = dict(DEFAULTS[prst])
        stated = [n for n, _ in DEFAULTS[prst]] if names is ALL else names
        for name in stated:
            value = defaults.get(name, 50000)
            etree.SubElement(av, qn("a:gd"), name=name, fmla=f"val {value}")
        fill = etree.SubElement(sp.spPr, qn("a:solidFill"))
        etree.SubElement(fill, qn("a:srgbClr"), val="4472C4")
        path = f"{out}/{case}.pptx"
        prs.save(path)
        paths.append(path)
    with open(f"{out}/decks.txt", "w") as f:
        f.write("".join(p + "\n" for p in paths))


if __name__ == "__main__":
    main()
