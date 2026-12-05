"""Reads what PowerPoint drew for the deck of make_decks.py.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
Needs pdftocairo (poppler) on PATH. Each page of the PDF PowerPoint saved is written as SVG, whose
glyphs stand at their origins; each box's line baselines are read below the box's top, in points
(on the PDF's grid of 0.24 pt), the glyph origins grouped by baseline.
"""

import json
import os
import re
import subprocess
import sys
import tempfile

DECKS, OUT, DEST = sys.argv[1:4]
BOXES = json.load(open(os.path.join(DECKS, "boxes.json")))
USE = re.compile(r'<use[^>]*?xlink:href="#glyph[^"]*"[^>]*?x="([-\d.]+)"[^>]*?y="([-\d.]+)"')


def origins(slide):
    pages = json.load(open(os.path.join(OUT, "spacing", "reference.json")))["pages"]
    number = pages.index(slide) + 1
    with tempfile.TemporaryDirectory() as tmp:
        svg = os.path.join(tmp, "page.svg")
        subprocess.run(["pdftocairo", "-svg", "-f", str(number), "-l", str(number),
                        os.path.join(OUT, "spacing", "deck.pdf"), svg], check=True)
        text = open(svg).read()
    return [(float(x), float(y)) for x, y in USE.findall(text)]


cache = {}
rows = []
for bx in BOXES["spacing"]:
    if bx["slide"] not in cache:
        cache[bx["slide"]] = origins(bx["slide"])
    inside = sorted(y for x, y in cache[bx["slide"]]
                    if bx["x"] <= x <= bx["x"] + bx["w"] and 0 <= y <= 540)
    lines = []
    for y in inside:
        if lines and abs(lines[-1][-1] - y) < 0.2:
            lines[-1].append(y)
        else:
            lines.append([y])
    assert len(lines) == len(bx["lines"]), (bx["label"], lines)
    rows.append({"label": bx["label"], "baselines": [round(ln[0] - bx["y"], 3) for ln in lines]})
json.dump({"spacing": rows}, open(DEST, "w"), indent=1)
print("spacing:", len(rows), "boxes")
