"""Writes the probe deck for the width PowerPoint draws a text outline at when its `a:ln` states
no `w`.

Usage: python3 -I make_deck.py <out dir>
Writes <out dir>/outline.pptx and <out dir>/cases.json: one slide of five text boxes, each a 200 pt
Arial `H` with no fill and a solid black outline of the width its case names (none, 0.5 pt,
0.75 pt, 1 pt, 2 pt). run.sh has PowerPoint save each box as a PNG picture and read.py compares the
ink each outline lays down.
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
CASES = [("no w", None), ("w 6350", 6350), ("w 9525", 9525), ("w 12700", 12700), ("w 25400", 25400)]


def words(i, w):
    attr = "" if w is None else f' w="{w}"'
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 2}" name="Words {i + 1}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(10 + i * 140, 60, 130, 260)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        '<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0"/><a:lstStyle/><a:p><a:r>'
        f'<a:rPr lang="en-US" sz="20000"><a:ln{attr}><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>'
        '<a:noFill/><a:latin typeface="Arial"/></a:rPr><a:t>H</a:t></a:r></a:p></p:txBody></p:sp>'
    )


rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
tree = "".join(words(i, w) for i, (_, w) in enumerate(CASES))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "outline.pptx"), [Slide(slide_xml(tree), rels)])
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1)
