"""Writes the decks of the fallback probe (README.md, "Fallbacks"): one slide per case of
fallback_cases.py over latin-bullets.pptx's masters, each slide's transition bare.

Usage: python3 -I make_fallback_decks.py <work-dir>; writes <work-dir>/fallback-<deck>.pptx and
fallback-cases.json.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, ".."))

from fallback_cases import cases  # noqa: E402
from probe_deck import Slide, relationships, write_deck, LAYOUT_REL  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")

SLIDE = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">'
    '<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
    "<p:grpSpPr/>"
    '<p:sp><p:nvSpPr><p:cNvPr id="2" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
    '<p:spPr><a:xfrm><a:off x="609600" y="609600"/><a:ext cx="10972800" cy="1143000"/></a:xfrm>'
    '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
    "<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-GB\" sz=\"2400\"/><a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>"
    "</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}</p:sld>"
)


def main(work):
    os.makedirs(work, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    index = {}
    for deck, items in cases().items():
        slides = [Slide(SLIDE.format(name=name, transition=xml), rels) for name, _, xml in items]
        write_deck(BASE, os.path.join(work, f"fallback-{deck}.pptx"), slides)
        index[deck] = [[name, requires, xml] for name, requires, xml in items]
    with open(os.path.join(work, "fallback-cases.json"), "w") as f:
        json.dump(index, f)


if __name__ == "__main__":
    main(sys.argv[1])
