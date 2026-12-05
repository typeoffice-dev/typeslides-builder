"""Reads the spacing set's PDF: for each slide, the top of each word box of its lines in points
from `pdftotext -bbox`, and the steps between them.

Usage: python3 -I read_spacing.py <dir>   (writes <dir>/spacing.tsv and prints it)
"""

import json
import os
import re
import subprocess
import sys

DIR = sys.argv[1]
CASES = json.load(open(os.path.join(DIR, "cases.json")))
html = subprocess.run(["pdftotext", "-bbox", os.path.join(DIR, "fit.pdf"), "-"],
                      check=True, capture_output=True, text=True).stdout
lines = ["case\tline tops (pt)\tsteps (pt)"]
for i, page in enumerate(re.findall(r"<page[^>]*>(.*?)</page>", html, re.S)):
    tops = []
    for m in re.finditer(r'<word xMin="[\d.]+" yMin="([\d.]+)" xMax="[\d.]+" yMax="[\d.]+">Autofit</word>', page):
        tops.append(float(m.group(1)))
    steps = [round(b - a, 3) for a, b in zip(tops, tops[1:])]
    lines.append(f"{CASES[i]}\t{' '.join(f'{t:.3f}' for t in tops)}\t{' '.join(map(str, steps))}")
text = "\n".join(lines) + "\n"
open(os.path.join(DIR, "spacing.tsv"), "w").write(text)
print(text)
