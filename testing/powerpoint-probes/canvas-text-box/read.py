"""Reads the pictures PowerPoint made of the probe's canvases into readings.json.

Usage: python3 -I read.py <set>=<out dir> ... <readings.json>
Each <out dir> is what run.sh wrote (cases.json and `pdfimages -list` of the PDF). The readings hold,
per set and slide, the case and the pixel size of the canvas's picture (300 dpi; the box of the
elements and, on the right and at the bottom, a 4 px margin).
"""

import json
import os
import sys

readings = {}
for arg in sys.argv[1:-1]:
    name, folder = arg.split("=", 1)
    cases = json.load(open(os.path.join(folder, "cases.json")))
    sizes = {}
    for line in open(os.path.join(folder, "images.txt")).read().splitlines()[2:]:
        row = line.split()
        if row[2] == "image":
            sizes[int(row[0])] = [int(row[3]), int(row[4])]
    readings[name] = [{"case": case, "px": sizes.get(i + 1)} for i, case in enumerate(cases)]
with open(sys.argv[-1], "w") as out:
    json.dump(readings, out, indent=1)
