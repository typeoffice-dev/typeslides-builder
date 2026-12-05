"""Writes the decks of the frame-uris probe: one deck per graphic data URI, its one slide holding
a graphic frame whose `a:graphicData` names the URI and holds nothing, so what PowerPoint makes
of the deck answers for the URI alone and not for content written under it.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<case>.pptx and <out dir>/cases.json (case to URI).
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

# The fixture the decks are written over: a 720 x 405 pt slide, one empty layout, Calibri.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"

DML = "http://schemas.openxmlformats.org/drawingml/2006/"
# The URIs a deck's graphic frame is checked against, and two that no published schema names
# (the controls: a URI PowerPoint does not read must stop it the same way).
CASES = {
    "chart": DML + "chart",
    "chartdr3": DML + "3/chartdr",
    "chartdrawing": DML + "chartDrawing",
    "diagram": DML + "diagram",
    "lockedcanvas": DML + "lockedCanvas",
    "picture": DML + "picture",
    "presentationdrawing": DML + "presentationDrawing",
    "table": DML + "table",
    "compatibility": DML + "compatibility",
    "ole": "http://schemas.openxmlformats.org/presentationml/2006/ole",
    "control-dml": DML + "sgProbeFrame",
    "control-urn": "urn:typeslides:probe:frame",
}


def frame(uri):
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Frame"/><p:cNvGraphicFramePr/>'
        f'<p:nvPr/></p:nvGraphicFramePr>{xfrm(120, 80, 320, 200, "p:xfrm")}'
        f'<a:graphic><a:graphicData uri="{uri}"/></a:graphic></p:graphicFrame>'
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    for name, uri in CASES.items():
        write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"),
                   [Slide(slide_xml(frame(uri)), rels)])
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(CASES, f, indent=1)


main()
