"""Writes the probe deck for where PowerPoint draws a paragraph's bullet when the paragraph is right
aligned or centred.

What readings.json shows (PowerPoint 16.114 for Mac, Arial 24 pt, a 400 pt column; d = the distance
from the bullet's start to the text's start): d is the larger of the hanging indent (|indent|, whether
`indent` is negative or positive) and the bullet's width, whatever `marL` is and wherever the line
stands. A right-aligned line ends at the margin (less `marR`) and its bullet stands d before its text.
A centred line has its text centred in the column from `marL` plus d (hanging) or from `marL` plus the
bullet's push (a bullet wider than the indent), the bullet d before the text: the bullet and the text
are centred as one when the bullet is the wider. The first line is narrower by the push for every
alignment (a 393 pt word wraps beside an 8.4 pt bullet in a 400 pt column when left aligned, right
aligned and centred).

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/bullets.pptx and <out dir>/cases.json. Every slide holds one text box, 400 pt wide
at x = 40 pt with insets of 0, whose one paragraph has the alignment, margin (`marL`, `marR`),
indent, text size and bullet the case names. run.sh saves the deck as PDF and reads the word boxes
with `pdftotext -bbox`; the bullet is the word before the text.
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
E = 12700
# 393 pt of Arial 24 pt: fits the 400 pt column alone, not beside the 8.4 pt bullet.
TIGHT = "W" * 16 + "Mii"
LONG = "Right aligned text that is long enough to wrap onto a second and a third line in the box"


def box(algn, mar_l=0, indent=0, text="Right", size=2400, mar_r=0, bullet='<a:buFont typeface="Arial"/><a:buChar char="&#8226;"/>'):
    ppr = f'algn="{algn}" marL="{round(mar_l * E)}" indent="{round(indent * E)}"'
    if mar_r:
        ppr += f' marR="{round(mar_r * E)}"'
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="T"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(40, 60, 400, 200)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        '<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"/><a:lstStyle/>'
        f'<a:p><a:pPr {ppr}>{bullet}</a:pPr><a:r><a:rPr lang="en-US" sz="{size}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        f'<a:latin typeface="Arial"/></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>'
    )


PCT200 = '<a:buSzPct val="200000"/><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/>'
NUM = '<a:buFont typeface="+mj-lt"/><a:buAutoNum type="arabicPeriod"/>'
CASES = [
    ("left, marL 0, indent 0", box("l")),
    ("left, marL 36, indent -18", box("l", 36, -18)),
    ("right, marL 0, indent 0", box("r")),
    ("right, marL 36, indent -18", box("r", 36, -18)),
    ("right, marL 36, indent 0", box("r", 36, 0)),
    ("right, marL 0, indent -18", box("r", 0, -18)),
    ("right, marL 0, indent 18", box("r", 0, 18)),
    ("right, marL 72, indent -18", box("r", 72, -18)),
    ("right, marL 36, indent -36", box("r", 36, -36)),
    ("right, marL 36, indent -54", box("r", 36, -54)),
    ("right, marL 36, indent -18, marR 36", box("r", 36, -18, mar_r=36)),
    ("right, marL 36, indent -18, 12 pt", box("r", 36, -18, size=1200)),
    ("right, marL 36, indent -18, 48 pt", box("r", 36, -18, size=4800)),
    ("right, marL 36, indent -18, bullet 200%", box("r", 36, -18, bullet=PCT200)),
    ("right, marL 36, indent -18, numbered", box("r", 36, -18, bullet=NUM)),
    ("right, marL 36, indent -18, three lines", box("r", 36, -18, text=LONG)),
    ("centre, marL 0, indent 0", box("ctr")),
    ("centre, marL 36, indent -18", box("ctr", 36, -18)),
    ("centre, marL 0, indent 18", box("ctr", 0, 18)),
    ("centre, marL 36, indent -18, three lines", box("ctr", 36, -18, text=LONG)),
    ("centre, marL 0, indent -18", box("ctr", 0, -18)),
    ("centre, marL 36, indent -54", box("ctr", 36, -54)),
    ("centre, marL 36, indent 0", box("ctr", 36, 0)),
    ("centre, marL 0, indent 0, numbered", box("ctr", 0, 0, bullet=NUM)),
    ("centre, marL 0, indent 0, 48 pt", box("ctr", 0, 0, size=4800)),
    ("right, marL 0, indent 0, 48 pt", box("r", 0, 0, size=4800)),
    ("right, marL 0, indent 0, numbered", box("r", 0, 0, bullet=NUM)),
    ("left, marL 0, indent 0, one word 393 pt wide", box("l", 0, 0, text=TIGHT)),
    ("right, marL 0, indent 0, one word 393 pt wide", box("r", 0, 0, text=TIGHT)),
    ("centre, marL 0, indent 0, one word 393 pt wide", box("ctr", 0, 0, text=TIGHT)),
]
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "bullets.pptx"),
           [Slide(slide_xml(c), rels) for _, c in CASES])
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1)
