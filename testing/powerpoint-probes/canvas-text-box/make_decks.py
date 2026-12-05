"""Writes the probe deck for how a text shape in a locked canvas (`a:txSp` with `a:useSpRect`) changes
the box of the picture PowerPoint makes of the canvas.

What readings.json shows (PowerPoint 16.114 for Mac; px at 300 dpi, em = the font size, the largest
of the runs): the picture holds the box of the elements and the text's region, plus a 4 px margin
on the right and at the bottom. The text's region is the text as laid out in the shape's rectangle
(left, centre or right aligned; top, centre or bottom anchored; the insets applied), grown by about
0.62 em on the left, 0.62 em on the right, 0.33 em above and 0.54 to 0.58 em below (the below
depends on the face by 4 px). The growth is the same for any shape position, face and text, and
counts only where the region passes the box: a left aligned 24 pt text with insets 0 passes the
shape's left by 62 px, with lIns 7.2 pt by 33 px, with lIns 14.4 pt by 4 px, and with 28.8 pt by
none. A centred text, or a region inside the box of the other elements, adds nothing. A line
spacing of 150% moves the first line down so that the region no longer passes the top; 80% moves
it up and the region passes by 54 px.

Usage: python3 -I make_decks.py <out dir> [<set>]   (set: first, size, corner, fonts, lines)
Writes <out dir>/box.pptx and <out dir>/cases.json. Every slide holds one canvas whose only element is
a 144 by 72 pt rectangle at the offset the case names, with the text and insets it names. The picture's
pixels come from `pdfimages -list` of the PDF PowerPoint saves (run.sh), at 300 dpi: 600 by 300 px for
the rectangle alone, plus the 4 px margin on the right and at the bottom.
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


def shape(box, text="Ag", size=2400, ins=None, anchor="t", wrap=None, tx=True, algn=None, sid=3, fill="4472C4", paras=None):
    """A rectangle at `box` (pt) whose text shape lies in the shape's rectangle."""
    if not tx:
        body = ""
    else:
        attrs = f'anchor="{anchor}"'
        for name, value in (ins or {}).items():
            attrs += f' {name}="{round(value * E)}"'
        if wrap:
            attrs += f' wrap="{wrap}"'
        run = (f'<a:r><a:rPr lang="en-US" sz="{size}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:rPr>'
               f'<a:t>{text}</a:t></a:r>') if text else f'<a:endParaRPr lang="en-US" sz="{size}"/>'
        ppr = f'<a:pPr algn="{algn}"/>' if algn else ''
        content = paras if paras else f'<a:p>{ppr}{run}</a:p>'
        body = f'<a:txSp><a:txBody><a:bodyPr {attrs}/><a:lstStyle/>{content}</a:txBody><a:useSpRect/></a:txSp>'
    return (f'<a:sp><a:nvSpPr><a:cNvPr id="{sid}" name="R{sid}"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
            f'{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
            f'<a:solidFill><a:srgbClr val="{fill}"/></a:solidFill><a:ln><a:noFill/></a:ln></a:spPr>'
            f'{body}</a:sp>')


def canvas(children):
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(100, 100, 288, 144, "p:xfrm")}<a:graphic><a:graphicData uri="{CANVAS_URI}">'
        f'<lc:lockedCanvas xmlns:lc="{CANVAS_URI}"><a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr/>'
        f'</a:nvGrpSpPr><a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{288 * E}" cy="{144 * E}"/>'
        f'<a:chOff x="0" y="0"/><a:chExt cx="{288 * E}" cy="{144 * E}"/></a:xfrm></a:grpSpPr>{children}'
        '</lc:lockedCanvas></a:graphicData></a:graphic></p:graphicFrame>'
    )


AT0 = (0, 0, 144, 72)
AT1 = (72, 36, 144, 72)
Z = dict(lIns=0, tIns=0, rIns=0, bIns=0)
SETS = {
    # Set 1: the insets, the font size and the anchor one at a time.
    "first": [
        ("origin, no text shape", shape(AT0, tx=False)),
        ("origin, 24 pt Ag, default insets", shape(AT0)),
        ("offset 72/36, no text shape", shape(AT1, tx=False)),
        ("offset 72/36, 24 pt Ag, default insets", shape(AT1)),
        ("offset 72/36, all insets 0", shape(AT1, ins=Z)),
        ("offset 72/36, lIns 14.4", shape(AT1, ins=dict(lIns=14.4))),
        ("offset 72/36, lIns 28.8", shape(AT1, ins=dict(lIns=28.8))),
        ("offset 72/36, tIns 14.4", shape(AT1, ins=dict(tIns=14.4))),
        ("offset 72/36, tIns 28.8", shape(AT1, ins=dict(tIns=28.8))),
        ("offset 72/36, rIns 14.4", shape(AT1, ins=dict(rIns=14.4))),
        ("offset 72/36, bIns 14.4", shape(AT1, ins=dict(bIns=14.4))),
        ("offset 72/36, 12 pt", shape(AT1, size=1200)),
        ("offset 72/36, 48 pt", shape(AT1, size=4800)),
        ("offset 72/36, anchor b", shape(AT1, anchor="b")),
        ("offset 72/36, no wrap, long text", shape(AT1, text="Agxy Agxy Agxy Agxy Agxy Agxy", wrap="none")),
        ("offset 72/36, empty paragraph", shape(AT1, text="")),
    ],
    # Set 2: all insets 0, so the growth is the text's own: size, string, anchor, alignment, shape size.
    "size": [(f"{sz / 100:g} pt Ag, insets 0", shape(AT1, size=sz, ins=Z))
             for sz in (800, 1200, 1800, 2400, 3200, 4000, 4800, 7200)]
    + [
        ("24 pt W, insets 0", shape(AT1, text="W", ins=Z)),
        ("24 pt i, insets 0", shape(AT1, text="i", ins=Z)),
        ("24 pt AgAgAg, insets 0", shape(AT1, text="AgAgAg", ins=Z)),
        ("24 pt Ag, anchor ctr, insets 0", shape(AT1, anchor="ctr", ins=Z)),
        ("24 pt Ag, anchor b, insets 0", shape(AT1, anchor="b", ins=Z)),
        ("48 pt Ag, anchor ctr, insets 0", shape(AT1, size=4800, anchor="ctr", ins=Z)),
        ("48 pt Ag, anchor b, insets 0", shape(AT1, size=4800, anchor="b", ins=Z)),
        ("24 pt Ag, algn r, insets 0", shape(AT1, algn="r", ins=Z)),
        ("24 pt Ag, algn ctr, insets 0", shape(AT1, algn="ctr", ins=Z)),
        ("24 pt Ag, shape 72x36, insets 0", shape((72, 36, 72, 36), ins=Z)),
        ("24 pt Ag, shape 144x144, insets 0", shape((0, 0, 144, 144), ins=Z)),
    ],
}
def para(*runs, algn=None, lnspc=None):
    """A paragraph of runs, each (text, size in 1/100 pt, typeface or None)."""
    ppr = ''
    if algn or lnspc:
        ppr = f'<a:pPr{f" algn={chr(34)}{algn}{chr(34)}" if algn else ""}>'
        if lnspc:
            ppr += f'<a:lnSpc><a:spcPct val="{lnspc}"/></a:lnSpc>'
        ppr += '</a:pPr>'
    out = ''
    for text, size, face in runs:
        latin = f'<a:latin typeface="{face}"/>' if face else ''
        out += (f'<a:r><a:rPr lang="en-US" sz="{size}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>{latin}</a:rPr>'
                f'<a:t>{text}</a:t></a:r>')
    return f'<a:p>{ppr}{out}</a:p>'


BACK = shape((0, 0, 288, 144), tx=False, sid=4, fill="ED7D31")
SETS["corner"] = [
    (f"72x36 shape at {where}, {align} aligned, anchor {anchor}", BACK + shape((x, y, 72, 36), algn=align, anchor=anchor, ins=Z))
    for where, x, y, align, anchor in (
        ("top left", 0, 0, "l", "t"), ("top right", 216, 0, "l", "t"),
        ("bottom left", 0, 108, "l", "t"), ("bottom right", 216, 108, "l", "t"),
        ("top left", 0, 0, "r", "t"), ("top right", 216, 0, "r", "t"),
        ("top left", 0, 0, "l", "b"), ("bottom left", 0, 108, "l", "b"),
        ("bottom right", 216, 108, "r", "b"), ("top left", 0, 0, "ctr", "ctr"),
    )
]

def corners(label, paras_tl, paras_br):
    """A left/top aligned text at the back shape's top left, a right/bottom one at its bottom right."""
    return [
        (f"{label}, top left", BACK + shape((0, 0, 72, 36), paras=paras_tl, ins=Z)),
        (f"{label}, bottom right", BACK + shape((216, 108, 72, 36), paras=paras_br, anchor="b", ins=Z)),
    ]


SETS["fonts"] = sum([corners(f"24 pt Ag {face}", para(("Ag", 2400, face)), para(("Ag", 2400, face), algn="r"))
                     for face in ("Calibri", "Arial", "Times New Roman", "Courier New", "Aptos")], [])
SETS["lines"] = (
    corners("two paragraphs 24 pt", para(("Ag", 2400, None)) + para(("Ag", 2400, None)),
            para(("Ag", 2400, None), algn="r") + para(("Ag", 2400, None), algn="r"))
    + corners("24 and 48 pt in one line", para(("Ag", 2400, None), ("Ag", 4800, None)),
              para(("Ag", 2400, None), ("Ag", 4800, None), algn="r"))
    + corners("24 pt line spacing 150%", para(("Ag", 2400, None), lnspc=150000),
              para(("Ag", 2400, None), algn="r", lnspc=150000))
    + corners("24 pt line spacing 80%", para(("Ag", 2400, None), lnspc=80000),
              para(("Ag", 2400, None), algn="r", lnspc=80000))
)
CASES = SETS[sys.argv[2] if len(sys.argv) > 2 else "first"]
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "box.pptx"),
           [Slide(slide_xml(canvas(c)), rels) for _, c in CASES])
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1)
