"""Reads the stroke widths of the PDF PowerPoint saved from lines.pptx into readings.json.

Usage: python3 -I read.py <cases.json> <lines.pdf> <readings.json>
For each page (one case): the widths, in points of the page, of the black paths PowerPoint
stroked and of the words it stroked, as PyMuPDF reads them (`get_drawings`, `get_texttrace`).
"""

import json
import sys

import pymupdf

cases = json.load(open(sys.argv[1]))
doc = pymupdf.open(sys.argv[2])
out = []
for case, page in zip(cases, doc):
    paths = sorted({round(d["width"], 4) for d in page.get_drawings()
                    if d.get("color") is not None and max(d["color"]) < 0.05 and d.get("width") is not None})
    text = sorted({round(s["linewidth"], 4) for s in page.get_texttrace() if s.get("type") in (1, 2)})
    out.append({"case": case, "stroke_pt": paths, "words_stroke_pt": text})
json.dump({"pages": len(doc), "readings": out}, open(sys.argv[3], "w"), indent=1, ensure_ascii=False)
for r in out:
    print(r["case"], r["stroke_pt"], r["words_stroke_pt"])
