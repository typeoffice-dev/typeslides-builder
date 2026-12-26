"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

- every deck: which slides PowerPoint drew pixel for pixel alike (`alike`, lists of slide numbers);
- `flags`: per slide, the words drawn and the title's runs (text, font, size, bbox in pt), the
  title being any run above the value axis's top label (`texts`);
- `g0`, `g0-chartex`: per slide, as `flags`, and every filled path's colour and box (`fills`);
- `dates`: per slide, the x in pt of every vertical stroke, by stroke colour (`verticals`);
- `view`, `light`, `sides`, `rows`, `rooms`, `bars`, `walls`, `kinds`, `pictures`, `labels`, `pie-labels`,
  `pie-fit`, `pie-wide`, `crowded`, `outside`, `axes`, `crossed`: per slide, the place in pt of the picture PowerPoint drew the
  3D plot as, the vector tick marks drawn over it (each stroke a list of segments `[x1, y1, x2, y2]` in
  pt), and the most frequent colours of the picture's opaque pixels counted on a quarter-size copy
  (`solids`);
- `rooms`, `labels`, `pie-labels`, `pie-fit`, `pie-wide`, `crowded`, `outside`, `axes`, `crossed`: also every line of text
  (`names`: the text, where its baseline starts and its box in pt, its size, and the degrees it is turned
  by).

Usage: python3 -I read.py <decks dir> <render root> <readings.json>
<render root> is what `testing/reference render` wrote: <deck>/slide-N.png and <deck>/deck.pdf.
A deck not drawn yet keeps the readings an earlier run wrote for it.
"""

import hashlib
import io
import json
import math
import os
import sys
from collections import Counter

import pymupdf
from PIL import Image

DECKS, ROOT, OUT = sys.argv[1:4]
CASES = json.load(open(os.path.join(DECKS, "cases.json")))
NAMED_DECKS = ("rooms", "labels", "pie-labels", "pie-fit", "pie-wide", "crowded", "outside", "axes", "crossed")
SOLID_DECKS = ("view", "light", "sides", "rows", "bars", "walls", "kinds", "pictures", *NAMED_DECKS)


def alike(deck):
    groups = {}
    for i in range(len(CASES[deck])):
        path = os.path.join(ROOT, deck, f"slide-{i + 1}.png")
        if os.path.exists(path):
            digest = hashlib.sha256(Image.open(path).convert("RGB").tobytes()).hexdigest()
            groups.setdefault(digest, []).append(i + 1)
    return sorted(v for v in groups.values() if len(v) > 1)


def rounded(values):
    return [round(float(v), 2) for v in values]


def texts(page):
    spans = [s for b in page.get_text("dict")["blocks"] for line in b.get("lines", []) for s in line["spans"]]
    numbers = [s for s in spans if s["text"].strip().isdigit()]
    top = min((s["bbox"][1] for s in numbers), default=0.0)
    title = [{"text": s["text"], "font": s["font"], "size": round(s["size"], 2), "bbox": rounded(s["bbox"])}
             for s in spans if s["bbox"][3] < top]
    return {"words": [w[4] for w in page.get_text("words")], "title": title}


def verticals(page):
    out = {}
    for drawing in page.get_drawings():
        colour = drawing.get("color")
        if drawing["type"] != "s" or colour is None:
            continue
        key = "".join(f"{round(c * 255):02X}" for c in colour)
        for item in drawing["items"]:
            if item[0] == "l" and abs(item[1].x - item[2].x) < 0.01:
                out.setdefault(key, set()).add(round(item[1].x, 2))
    return {k: sorted(v) for k, v in out.items()}


def fills(page):
    out = []
    for drawing in page.get_drawings():
        colour = drawing.get("fill")
        if drawing["type"] in ("f", "fs") and colour is not None:
            rect = drawing["rect"]
            out.append(["".join(f"{round(c * 255):02X}" for c in colour), rounded((rect.x0, rect.y0, rect.x1, rect.y1))])
    return out


def solid(doc, page):
    ticks = [[rounded((it[1].x, it[1].y, it[2].x, it[2].y)) for it in d["items"] if it[0] == "l"]
             for d in page.get_drawings() if d["type"] == "s"]
    pictures = []
    for image in page.get_images(full=True):
        xref, smask = image[0], image[1]
        pix = pymupdf.Pixmap(doc, xref)
        if pix.n - pix.alpha != 3:
            pix = pymupdf.Pixmap(pymupdf.csRGB, pix)
        rgb = Image.open(io.BytesIO(pix.tobytes("png"))).convert("RGB")
        mask = Image.open(io.BytesIO(pymupdf.Pixmap(doc, smask).tobytes("png"))).convert("L") if smask else None
        small = (max(1, rgb.width // 4), max(1, rgb.height // 4))
        colours = rgb.resize(small, Image.NEAREST).get_flattened_data()
        alpha = mask.resize(small, Image.NEAREST).get_flattened_data() if mask else [255] * len(colours)
        counts = Counter(c for c, a in zip(colours, alpha) if a == 255)
        pictures.append({
            "rect": rounded(page.get_image_rects(xref)[0]),
            "pixels": [pix.width, pix.height],
            "solids": [["%02X%02X%02X" % c, n] for c, n in counts.most_common(12)],
        })
    return {"pictures": pictures, "ticks": ticks}


def names(page):
    out = []
    for block in page.get_text("dict")["blocks"]:
        for line in block.get("lines", []):
            text = "".join(s["text"] for s in line["spans"]).strip()
            if text:
                turn = round(math.degrees(math.atan2(line["dir"][1], line["dir"][0])))
                span = line["spans"][0]
                out.append([text, rounded(span["origin"]), rounded(line["bbox"]), round(span["size"], 1), turn])
    return out


def deck_lines(deck, entry):
    """A deck's readings, a slide a line."""
    slides = ",\n".join("  " + json.dumps(slide, sort_keys=True) for slide in entry["slides"])
    return f' {json.dumps(deck)}: {{"alike": {json.dumps(entry["alike"])}, "slides": [\n{slides}\n ]}}'


readings = json.load(open(OUT)) if os.path.exists(OUT) else {}
for deck, cases in CASES.items():
    path = os.path.join(ROOT, deck, "deck.pdf")
    if not os.path.exists(path):
        continue
    doc = pymupdf.open(path)
    entry = {"alike": alike(deck)}
    for i, page in enumerate(doc):
        slide = {"case": cases[i]}
        if deck in ("flags", "title-lang"):
            slide.update(texts(page))
        elif deck.startswith("g0"):
            slide.update(texts(page))
            slide["fills"] = fills(page)
        elif deck == "dates":
            slide["verticals"] = verticals(page)
        elif deck in SOLID_DECKS:
            slide.update(solid(doc, page))
            if deck in NAMED_DECKS:
                slide["names"] = names(page)
        entry.setdefault("slides", []).append(slide)
    readings[deck] = entry
with open(OUT, "w") as f:
    f.write("{\n" + ",\n".join(deck_lines(d, readings[d]) for d in sorted(readings)) + "\n}\n")
