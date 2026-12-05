"""Reads the SmartArt and the text-box baselines of every node.

Usage: python3 -I read.py <work dir> <readings.json>
Needs pdftocairo on PATH. Each node's baselines below its txXfrm top, in points, as PowerPoint drew
the SmartArt (<work dir>/out/<variant>/deck.pdf) and as it drew the same text body in a text box
(<work dir>/out/copies/deck.pdf), and the SmartArt's less the box's.
"""

import json
import os
import re
import subprocess
import sys
import tempfile

WORK, DEST = sys.argv[1], sys.argv[2]
META = json.load(open(os.path.join(WORK, "nodes.json")))
USE = re.compile(r'<use[^>]*?x="([-\d.]+)"[^>]*?y="([-\d.]+)"')


def origins(deck, page):
    with tempfile.TemporaryDirectory() as tmp:
        svg = os.path.join(tmp, "page.svg")
        subprocess.run(["pdftocairo", "-svg", "-f", str(page), "-l", str(page),
                        os.path.join(WORK, "out", deck, "deck.pdf"), svg], check=True)
        return [(float(x), float(y)) for x, y in USE.findall(open(svg).read())]


def baselines(points, node, shift):
    ys = sorted(y + shift for x, y in points if node["x"] - 1 <= x <= node["x"] + node["w"] + 1)
    out = []
    for y in ys:
        if node["top"] <= y <= node["top"] + node["h"] and not (out and abs(out[-1] - y) < 0.2):
            out.append(y)
    return [round(y - node["top"], 2) for y in out]


rows = []
for k, (variant, nodes) in enumerate(META["nodes"].items()):
    drawn, boxed = origins(variant, 1), origins("copies", k + 1)
    for node in nodes:
        smartart = baselines(drawn, node, 0.0)
        box = baselines(boxed, node, META["shift_pt"])
        assert len(smartart) == len(box), (variant, node["texts"], smartart, box)
        rows.append({"variant": variant, "texts": node["texts"], "sizes": node["sizes"], "anchor": node["anchor"],
                     "smartart": smartart, "box": box, "delta": [round(a - b, 2) for a, b in zip(smartart, box)]})
json.dump({"nodes": rows}, open(DEST, "w"), ensure_ascii=False, indent=1)
for r in rows:
    print(r["variant"], "/".join(r["texts"]), r["anchor"], r["delta"])
