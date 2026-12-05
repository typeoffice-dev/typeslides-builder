"""Reads what PowerPoint drew for the decks of make_decks.py.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
A deck PowerPoint did not draw (it asked to repair it) reads as `drawn: false`.
Needs PyMuPDF (fitz). For each slide: the series bars (filled rectangles in the bar colour) or the
series line and markers (in the line colour) by their boxes, and the text spans (data labels and
axis labels), in px at 96 dpi from the chart frame's top-left.
"""

import json
import os
import sys

import fitz

DECKS, OUT, DEST = sys.argv[1:4]
SLIDES = json.load(open(os.path.join(DECKS, "slides.json")))
FRAME_PT = 36.0
BAR = (0x44 / 255, 0x72 / 255, 0xC4 / 255)
LINE = (0xED / 255, 0x7D / 255, 0x31 / 255)


def px(v):
    return round((v - FRAME_PT) * 4.0 / 3.0, 2)


def near(colour, want):
    return colour is not None and all(abs(a - b) < 0.01 for a, b in zip(colour, want))


def box(r):
    return {"x": px(r.x0), "y": px(r.y0), "w": round(r.width * 4 / 3, 2), "h": round(r.height * 4 / 3, 2)}


def read(pg, kind):
    """The filled rectangles in the series colour (one per bar or marker, PowerPoint draws all the
    bars of a series as one path of rectangles) and, for a line, its stroked segments."""
    boxes, lines = [], []
    for d in pg.get_drawings():
        colour = BAR if kind == "bar" else LINE
        if near(d.get("fill"), colour):
            boxes += [box(item[1]) for item in d["items"] if item[0] == "re"]
        if kind == "line" and near(d.get("color"), LINE) and d.get("fill") is None:
            pts = []
            for item in d["items"]:
                if item[0] == "l":
                    pts += [(px(item[1].x), px(item[1].y)), (px(item[2].x), px(item[2].y))]
            lines.append(pts)
    spans = []
    for b in pg.get_text("dict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                if s["text"].strip():
                    spans.append({"text": s["text"], "x": px(s["origin"][0]), "y": px(s["origin"][1])})
    return {"shapes": boxes, "lines": lines, "text": spans}


readings = []
for spec in SLIDES:
    pdf_path = os.path.join(OUT, spec["deck"], "deck.pdf")
    if not os.path.exists(pdf_path):
        readings.append({**spec, "drawn": False})
        continue
    pdf = fitz.open(pdf_path)
    readings.append({**spec, "drawn": True, **read(pdf[0], spec["kind"])})
json.dump(readings, open(DEST, "w"), indent=1, ensure_ascii=False)
print(len(readings), "decks read")
