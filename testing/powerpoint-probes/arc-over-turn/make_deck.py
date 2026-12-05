"""Writes arc-over-turn.pptx into <out dir>: one slide per case, each a 4 by 4 in shape at
(3, 1.75) in whose custom geometry is an arcTo from the circle's rightmost point (start angle 0)
swinging `swAng`, then a line to the centre. The line shows where PowerPoint ends the arc; no fill,
a 3 pt black line on white.

Usage: python3 -I make_deck.py <out dir>
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/vector-metafile.pptx"
EMU_PER_IN = 914400
# swAng in 60,000ths of a degree.
CASES = [10800000, 21600000, 25200000, -25200000, 27000000, -27000000, 43200000 + 5400000]


def shape(sw):
    s = 4 * EMU_PER_IN
    geom = (
        '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/>'
        '<a:pathLst><a:path w="400" h="400" fill="none">'
        '<a:moveTo><a:pt x="400" y="200"/></a:moveTo>'
        f'<a:arcTo wR="200" hR="200" stAng="0" swAng="{sw}"/>'
        '<a:lnTo><a:pt x="200" y="200"/></a:lnTo>'
        "</a:path></a:pathLst></a:custGeom>"
    )
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Arc"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{3 * EMU_PER_IN}" y="{int(1.75 * EMU_PER_IN)}"/><a:ext cx="{s}" cy="{s}"/></a:xfrm>'
        f'{geom}<a:noFill/><a:ln w="38100"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>'
        "</p:spPr></p:sp>"
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"))
    slides = [Slide(slide_xml(shape(sw)), rels) for sw in CASES]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "arc-over-turn.pptx"), slides)
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(CASES, f)


if __name__ == "__main__":
    main()
