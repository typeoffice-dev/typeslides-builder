"""Writes the jump-verbs probe deck: one slide holding six buttons, each a show move
(`ppaction://hlinkshowjump?jump=<verb>`) named by its verb, in the order of `VERBS`.

Usage: python3 -I make_deck.py <out dir>
Writes <out dir>/verbs.pptx and <out dir>/verbs.json (button name to verb).
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
VERBS = ["lastslideviewed", "endshow", "firstslide", "nextslide", "lastslide", "previousslide"]


def button(i, verb):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{10 + i}" name="{verb}"><a:hlinkClick r:id="" '
        f'action="ppaction://hlinkshowjump?jump={verb}"/></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(40 + (i % 3) * 220, 60 + (i // 3) * 150, 200, 110)}'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        '<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1800"/>'
        f'<a:t>{verb}</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    tree = "".join(button(i, v) for i, v in enumerate(VERBS))
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "verbs.pptx"),
               [Slide(slide_xml(tree), relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))])
    with open(os.path.join(out, "verbs.json"), "w") as f:
        json.dump(VERBS, f)


main()
