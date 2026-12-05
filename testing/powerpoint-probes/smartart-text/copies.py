"""Writes copies.pptx: one slide a saved variant, each node's text body as PowerPoint saved it in a
plain rectangle at the node's txXfrm (moved up by SHIFT to stay on the page), and nodes.json.

Usage: python3 -I copies.py <saved dir> <out dir>
"""

import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

saved, out = sys.argv[1], sys.argv[2]
# The variants' frame sits at (FX, FY); the copies' 4:3 page is shorter, so they stand SHIFT higher.
SHIFT = 2800000
FX, FY = 571500, 3181350
slides, meta = [], {}
for name in ["base", "short", "tall", "full", "wrap", "long"]:
    t = subprocess.run(["unzip", "-p", os.path.join(saved, name + ".pptx"), "ppt/diagrams/drawing1.xml"], capture_output=True, text=True).stdout
    shapes, nodes = [], []
    for sp in re.findall(r"<dsp:sp .*?</dsp:sp>", t, re.S):
        body = re.search(r"<dsp:txBody>(.*?)</dsp:txBody>", sp, re.S).group(1)
        texts = re.findall(r"<a:t>(.*?)</a:t>", body)
        if not texts:
            continue
        tx = re.search(r'<dsp:txXfrm><a:off x="(\d+)" y="(\d+)"/><a:ext cx="(\d+)" cy="(\d+)"/>', sp).groups()
        x, y, cx, cy = map(int, tx)
        sizes = re.findall(r'sz="(\d+)"', body)
        shapes.append(f'<p:sp><p:nvSpPr><p:cNvPr id="{len(shapes)+10}" name="c"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{FX + x}" y="{FY + y - SHIFT}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody>{body}</p:txBody></p:sp>')
        nodes.append({"texts": texts, "x": (FX + x) / 12700, "top": (FY + y) / 12700, "w": cx / 12700, "h": cy / 12700, "sizes": sizes,
                      "anchor": re.search(r'anchor="(\w+)"', body).group(1), "tIns": re.search(r'tIns="(\d+)"', body).group(1)})
    xml = ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>" + "".join(shapes) + "</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>")
    slides.append(Slide(xml, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"))))
    meta[name] = nodes
write_deck(deck_at("fc01edbe7e77534cd50f443825e8e4338483ca3f", "testing/fixtures/kinsoku-strict.pptx"), os.path.join(out, "copies.pptx"), slides)
json.dump({"shift_pt": SHIFT / 12700, "nodes": meta}, open(os.path.join(out, "nodes.json"), "w"), indent=1)
for k, v in meta.items(): print(k, [(n["texts"], n["sizes"], n["anchor"], n["tIns"]) for n in v])
