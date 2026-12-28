"""Writes the probe deck for what PowerPoint draws of an `a:buChar` whose `char` holds more than one
character, or none.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/bullets.pptx and <out dir>/cases.json. Every slide holds one text box, 600 pt wide
at x = 40 pt with insets of 0, whose one paragraph (Arial 24 pt, marL 200 pt, indent -200 pt) has the
bullet the case names. run.sh saves the deck as PDF and reads the word boxes with `pdftotext -bbox`;
the bullet is what stands before the text at x = 240 pt.

PowerPoint 16.114 draws every character of the bullet, forty of them too, in the face the bullet
names; a bullet longer than the indent is followed by the text at once, which goes on at x = 240 pt
in the next line. A bullet of no character is drawn as U+2981, taken from Cambria Math.
"""

import json
import os
import sys
from xml.sax.saxutils import quoteattr

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
E = 12700


def box(char, face="Arial"):
    bullet = f'<a:buFont typeface="{face}"/><a:buChar char={quoteattr(char)}/>'
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="T"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(40, 60, 600, 200)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        '<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"/><a:lstStyle/>'
        f'<a:p><a:pPr marL="{200 * E}" indent="{-200 * E}">{bullet}</a:pPr><a:r><a:rPr lang="en-US" sz="2400">'
        '<a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Arial"/></a:rPr>'
        '<a:t>Text</a:t></a:r></a:p></p:txBody></p:sp>'
    )


CASES = [
    ("one character", box("A")),
    ("two characters", box("AB")),
    ("three characters, the first a space", box(" AB")),
    ("forty characters", box("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmn")),
    ("two Hangul syllables", box("가나", "Malgun Gothic")),
    ("a letter past the basic plane", box("\U0001d400", "Cambria Math")),
    ("a letter and a combining mark", box("A\u0301")),
    ("no character", box("")),
    ("two characters of Wingdings", box("\u00a7\u00d8", "Wingdings")),
]
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "bullets.pptx"),
           [Slide(slide_xml(c), rels) for _, c in CASES])
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1)
