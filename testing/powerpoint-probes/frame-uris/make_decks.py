"""Writes the decks of the frame-uris probe: one deck per graphic data URI, its one slide holding
a graphic frame whose `a:graphicData` names the URI and holds nothing, so what PowerPoint makes
of the deck answers for the URI alone and not for content written under it.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<case>.pptx and <out dir>/cases.json (case to URI). The cases of TABLES hold a 2 x 2
table under a URI that names something else, to ask whether the URI or the content decides.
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

TABLES = {
    "table-as-chart": DML + "chart",
    "table-as-unknown": "urn:typeslides:probe:frame",
}


def table():
    cell = ('<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Cell</a:t></a:r></a:p></a:txBody>'
            '<a:tcPr><a:solidFill><a:srgbClr val="5B9BD5"/></a:solidFill></a:tcPr></a:tc>')
    row = f'<a:tr h="{100 * 12700}">{cell * 2}</a:tr>'
    return f'<a:tbl><a:tblPr/><a:tblGrid>{f"""<a:gridCol w="{160 * 12700}"/>""" * 2}</a:tblGrid>{row * 2}</a:tbl>'


def frame(uri, content=""):
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Frame"/><p:cNvGraphicFramePr/>'
        f'<p:nvPr/></p:nvGraphicFramePr>{xfrm(120, 80, 320, 200, "p:xfrm")}'
        f'<a:graphic><a:graphicData uri="{uri}">{content}</a:graphicData></a:graphic></p:graphicFrame>'
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    decks = {name: frame(uri) for name, uri in CASES.items()} | {name: frame(uri, table()) for name, uri in TABLES.items()}
    for name, xml in decks.items():
        write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"), [Slide(slide_xml(xml), rels)])
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(CASES | TABLES, f, indent=1)


main()
