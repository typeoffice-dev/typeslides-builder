"""Writes the probe deck for how PowerPoint draws a locked canvas (`lc:lockedCanvas`): the size and
placement of the picture it makes of the canvas, and how the canvas's text scales with its frame.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/canvas.pptx and <out dir>/cases.json. Every slide holds one canvas whose content is
a 144 by 72 pt rectangle filled 4472C4 at canvas (0, 0) and a 72 by 36 pt rectangle filled ED7D31 at
(144, 72), touching corner to corner, plus on some slides a 24 pt text in the first rectangle; the
canvas frame is placed at (100, 100) pt with the size the case names.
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
CANVAS_URI = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
E = 12700


def rect(sid, box, colour, text=None):
    body = ""
    if text:
        body = ('<a:txSp><a:txBody><a:bodyPr anchor="t"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="2400">'
                '<a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:rPr>'
                f'<a:t>{text}</a:t></a:r></a:p></a:txBody><a:useSpRect/></a:txSp>')
    return (f'<a:sp><a:nvSpPr><a:cNvPr id="{sid}" name="R{sid}"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
            f'{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
            f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill><a:ln><a:noFill/></a:ln></a:spPr>{body}</a:sp>')


def canvas(size, children, ch=(216, 108)):
    w, h = size
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(100, 100, w, h, "p:xfrm")}<a:graphic><a:graphicData uri="{CANVAS_URI}">'
        f'<lc:lockedCanvas xmlns:lc="{CANVAS_URI}"><a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr/>'
        f'</a:nvGrpSpPr><a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{ch[0] * E}" cy="{ch[1] * E}"/>'
        f'<a:chOff x="0" y="0"/><a:chExt cx="{ch[0] * E}" cy="{ch[1] * E}"/></a:xfrm></a:grpSpPr>{children}'
        '</lc:lockedCanvas></a:graphicData></a:graphic></p:graphicFrame>'
    )


PLAIN = rect(3, (0, 0, 144, 72), "4472C4") + rect(4, (144, 72, 72, 36), "ED7D31")
TEXT = rect(3, (0, 0, 144, 72), "4472C4", "Ag") + rect(4, (144, 72, 72, 36), "ED7D31")
CASES = [
    ("rectangles, frame 216 x 108 (the content's size)", canvas((216, 108), PLAIN)),
    ("rectangles, frame 432 x 216 (twice)", canvas((432, 216), PLAIN)),
    ("rectangles, frame 432 x 108 (twice across)", canvas((432, 108), PLAIN)),
    ("rectangles and text, frame 216 x 108", canvas((216, 108), TEXT)),
    ("rectangles and text, frame 432 x 216", canvas((432, 216), TEXT)),
    ("rectangles, frame 216 x 108, canvas child extent doubled", canvas((216, 108), PLAIN, ch=(432, 216))),
]
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "canvas.pptx"),
           [Slide(slide_xml(c), rels) for _, c in CASES])
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1)
