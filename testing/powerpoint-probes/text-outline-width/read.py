"""Reads the ink each text outline lays down in the pictures PowerPoint saved into readings.json.

Usage: python3 -I read.py <cases.json> <picture folder> <readings.json>
For each case: the picture's size and its ink (the sum over its pixels of the darkness 1 - L / 255,
alpha weighted); and the stated width whose ink the unstated outline's comes nearest. The ink grows
with the outline's width though not in proportion (the stroke's edges are anti-aliased), so the
unstated width is read as the stated case it matches.
"""

import json
import os
import sys

from PIL import Image

cases = json.load(open(sys.argv[1]))
folder = sys.argv[2]
rows = []
for n, case in enumerate(cases, start=1):
    im = Image.open(os.path.join(folder, f"shape-{n}.png")).convert("RGBA")
    raw = im.tobytes()
    ink = 0.0
    for i in range(0, len(raw), 4):
        r, g, b, a = raw[i : i + 4]
        lum = 0.2126 * r + 0.7152 * g + 0.0722 * b
        ink += (1 - lum / 255) * (a / 255)
    rows.append({"case": case, "size": im.size, "ink": round(ink, 1)})
unstated = next(r for r in rows if r["case"] == "no w")
nearest = min((r for r in rows if r is not unstated), key=lambda r: abs(r["ink"] - unstated["ink"]))
json.dump({"readings": rows, "unstated_matches": nearest["case"]}, open(sys.argv[3], "w"), indent=1)
for r in rows:
    print(r["case"], r["size"], r["ink"])
print("no w matches", nearest["case"])
