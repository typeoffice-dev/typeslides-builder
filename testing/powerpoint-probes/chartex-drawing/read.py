"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

For every slide, from the PDF PowerPoint saved (`deck.pdf`), in pt from the chart frame's
top-left corner (the frame stands at 36 pt, 36 pt on every slide):
- `text`: each line of text, its words, its box, its size, its face and its colour;
- `paths`: each drawn path (fill or stroke), its box, its fill colour, its stroke colour and
  width, and for a path of straight segments its points;
and per deck, which slides PowerPoint drew pixel for pixel alike (`alike`, from the slide PNGs).

Usage: python3 -I read.py <decks dir> <render root> <readings.json>
<render root> is what `testing/reference render` wrote: <deck>/slide-N.png and <deck>/deck.pdf.
"""

import hashlib
import json
import os
import sys

import fitz
from PIL import Image

DECKS, ROOT, OUT = sys.argv[1:4]
CASES = json.load(open(os.path.join(DECKS, "cases.json")))
FRAME = (36.0, 36.0)


def rgb(color):
    if color is None:
        return None
    return "".join(f"{round(c * 255):02X}" for c in color[:3])


def r2(v):
    return round(v, 2)


def box(rect):
    return [r2(rect.x0 - FRAME[0]), r2(rect.y0 - FRAME[1]), r2(rect.x1 - FRAME[0]), r2(rect.y1 - FRAME[1])]


def alike(deck):
    groups = {}
    for i in range(len(CASES[deck])):
        path = os.path.join(ROOT, deck, f"slide-{i + 1}.png")
        if not os.path.exists(path):
            continue
        digest = hashlib.sha256(Image.open(path).convert("RGB").tobytes()).hexdigest()
        groups.setdefault(digest, []).append(i + 1)
    return sorted(groups.values())


def page_reading(page):
    text = []
    for block in page.get_text("dict")["blocks"]:
        for line in block.get("lines", []):
            spans = [s for s in line["spans"] if s["text"].strip()]
            if not spans:
                continue
            text.append({
                "text": "".join(s["text"] for s in line["spans"]).strip(),
                "box": box(fitz.Rect(line["bbox"])),
                "origin": [r2(spans[0]["origin"][0] - FRAME[0]), r2(spans[0]["origin"][1] - FRAME[1])],
                "dir": [r2(d) for d in line["dir"]],
                "size": r2(spans[0]["size"]),
                "font": spans[0]["font"],
                "color": f"{spans[0]['color']:06X}",
            })
    paths = []
    for d in page.get_drawings():
        item = {
            "box": box(d["rect"]),
            "fill": rgb(d.get("fill")) if d.get("fill") is not None else None,
            "stroke": rgb(d.get("color")) if d.get("color") is not None else None,
            "width": r2(d["width"]) if d.get("width") is not None and d.get("color") is not None else None,
        }
        if all(seg[0] == "l" for seg in d["items"]) and len(d["items"]) <= 8:
            item["points"] = [[r2(seg[1].x - FRAME[0]), r2(seg[1].y - FRAME[1]),
                               r2(seg[2].x - FRAME[0]), r2(seg[2].y - FRAME[1])] for seg in d["items"]]
        paths.append(item)
    return {"text": text, "paths": paths}


def main():
    readings = {}
    for deck, slides in CASES.items():
        pdf = os.path.join(ROOT, deck, "deck.pdf")
        if not os.path.exists(pdf):
            readings[deck] = {"missing": True}
            continue
        doc = fitz.open(pdf)
        readings[deck] = {
            "alike": alike(deck),
            "slides": [dict(case=slides[i], **page_reading(doc[i])) for i in range(min(len(slides), doc.page_count))],
        }
    # One deck to a line, compact: every slide's paths indented run to megabytes.
    with open(OUT, "w") as f:
        f.write("{\n")
        f.write(",\n".join(f"{json.dumps(deck)}: {json.dumps(r, separators=(',', ':'))}" for deck, r in readings.items()))
        f.write("\n}\n")


if __name__ == "__main__":
    main()
