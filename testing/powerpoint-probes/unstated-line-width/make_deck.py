"""Writes the probe deck for the width PowerPoint draws a line at when `a:ln` states no `w`.

Usage: python3 -I make_deck.py <out dir>
Writes <out dir>/lines.pptx and <out dir>/cases.json. Every slide holds one case: an unfilled
rectangle, a straight connector or a text box whose words carry an outline, each stroked in
black, with the width the case names (none, 0, 0.75 pt, 1 pt). run.sh has PowerPoint save the deck
as PDF and read.py reads the stroke widths the PDF states.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
BLACK = '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>'


def ln(w):
    """A solid black line of width `w` EMU, or one that states no width."""
    attr = "" if w is None else f' w="{w}"'
    return f"<a:ln{attr}>{BLACK}</a:ln>"


def rect(w):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(100, 100, 300, 150)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>{ln(w)}'
        "</p:spPr></p:sp>"
    )


def connector(w):
    return (
        '<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="2" name="Wire"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>'
        f'{xfrm(100, 200, 400, 0)}<a:prstGeom prst="line"><a:avLst/></a:prstGeom>{ln(w)}'
        "</p:spPr></p:cxnSp>"
    )


def words(w):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Words"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(100, 100, 500, 200)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        '<p:txBody><a:bodyPr wrap="none"/><a:lstStyle/><a:p><a:r>'
        f'<a:rPr lang="en-US" sz="9600">{ln(w)}<a:noFill/><a:latin typeface="Arial"/></a:rPr>'
        "<a:t>H</a:t></a:r></a:p></p:txBody></p:sp>"
    )


CASES = [
    (f"{kind}, {label}", make(w))
    for kind, make in (("rectangle", rect), ("connector", connector), ("words", words))
    for label, w in (("no w", None), ("w 0", 0), ("w 9525", 9525), ("w 12700", 12700))
]
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "lines.pptx"),
           [Slide(slide_xml(tree), rels) for _, tree in CASES])
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1)
