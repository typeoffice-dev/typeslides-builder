"""Reads the word boxes PowerPoint's PDF holds for the probe's slides into readings.json.

Usage: python3 -I read.py <out dir> <readings.json>
<out dir> is what run.sh wrote (cases.json and words.html, `pdftotext -bbox`). The readings hold,
per slide, the case and each word's left and right edge in points; the bullet is the word before
the text, or fused with it ("•Right") when no gap lies between them.
"""

import json
import os
import re
import sys

folder, out = sys.argv[1:3]
cases = json.load(open(os.path.join(folder, "cases.json")))
html = open(os.path.join(folder, "words.html")).read()
pages = re.split(r"<page ", html)[1:]
readings = []
for case, page in zip(cases, pages):
    words = re.findall(r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="([\d.]+)">(.*?)</word>', page)
    readings.append({"case": case, "words": [{"text": w[4], "x": [round(float(w[0]), 2), round(float(w[2]), 2)],
                                              "y": round(float(w[1]), 2)} for w in words]})
with open(out, "w") as f:
    json.dump(readings, f, indent=1, ensure_ascii=False)
