"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

- every deck: which slides PowerPoint drew pixel for pixel alike (`alike`, lists of slide
  numbers), so a `same-*` deck whose slides fall in one list draws nothing for its row; and for a
  `pair-<name>-a` and `-b` deck, whether each slide of one is the other's (`pairs`).
- `bubble-match`: each dome's 300 ppi picture against the largest 3D bubble of `bubble-3d`
  slide 2, the mean level difference over both soft masks, the five nearest (`bubble-match`).
- `charts`: per slide, where the black category axis line and the green secondary value axis
  line stand, pt (`axes`), and the outer labels' and dividers' places on slides 9 and 10.
- `chartex`: per slide, the outlier dots' fill paths, pt across, and the data labels' texts.
- `effects`: slide 15's checker transitions along a row, px from the slide's left, and slide
  16's Hebrew labels glyph by glyph with their x, pt.

Usage: python3 -I read.py <decks dir> <render root> <readings.json>
<render root> is what `testing/reference render` wrote: <deck>/slide-N.png and <deck>/deck.pdf.
A deck not drawn yet keeps the readings an earlier run wrote for it.
"""

import hashlib
import json
import os
import sys

import fitz
import numpy as np
from PIL import Image

DECKS, ROOT, OUT = sys.argv[1:4]
CASES = json.load(open(os.path.join(DECKS, "cases.json")))


def digests(deck):
    out = []
    for i in range(len(CASES[deck])):
        path = os.path.join(ROOT, deck, f"slide-{i + 1}.png")
        out.append(hashlib.sha256(Image.open(path).convert("RGB").tobytes()).hexdigest() if os.path.exists(path) else None)
    return out


def alike(deck):
    groups = {}
    for i, digest in enumerate(digests(deck)):
        if digest:
            groups.setdefault(digest, []).append(i + 1)
    return sorted(groups.values())


def pdf(deck):
    path = os.path.join(ROOT, deck, "deck.pdf")
    return fitz.open(path) if os.path.exists(path) else None


def picture(doc, xref, smask, size=None):
    pix, mask = fitz.Pixmap(doc, xref), fitz.Pixmap(doc, smask)
    rgb = Image.frombytes("RGB", (pix.width, pix.height), pix.samples)
    alpha = Image.frombytes("L", (mask.width, mask.height), mask.samples)
    if size:
        rgb, alpha = rgb.resize(size, Image.BILINEAR), alpha.resize(size, Image.BILINEAR)
    return np.asarray(rgb, float), np.asarray(alpha, float) / 255


def pictures(doc, page):
    """The pictures of a page with their soft masks, in reading order."""
    p = doc[page]
    masks = {im[0]: im[1] for im in p.get_images(full=True)}
    infos = sorted(p.get_image_info(xrefs=True), key=lambda i: (round(i["bbox"][1]), i["bbox"][0]))
    return [(i["xref"], masks[i["xref"]]) for i in infos]


def bubble_match():
    bubbles, domes = pdf("bubble-3d"), pdf("bubble-match")
    if not bubbles or not domes:
        return None
    xref, smask = max(pictures(bubbles, 1), key=lambda x: fitz.Pixmap(bubbles, x[0]).width)
    ref, ref_mask = picture(bubbles, xref, smask)
    size = (ref.shape[1], ref.shape[0])
    ranked = []
    for page, names in enumerate(CASES["bubble-match"]):
        for (x, m), name in zip(pictures(domes, page), names):
            dome, mask = picture(domes, x, m, size)
            w = np.minimum(mask, ref_mask)
            ranked.append((round(float((np.abs(dome - ref).mean(axis=2) * w).sum() / w.sum()), 2), name))
    return sorted(ranked)[:5]


def lines_of(page, colour, horizontal, shortest=50):
    """The straight strokes of `page` in `colour` running across (or up) at least `shortest`
    pt, as their `(position, start, end)` in pt."""
    out = []
    for d in page.get_drawings():
        if d.get("color") is None or d["type"] != "s":
            continue
        if tuple(round(c, 2) for c in d["color"]) != colour:
            continue
        r = d["rect"]
        if horizontal and r.height < 0.5 and r.width > shortest:
            out.append((round(r.y0, 2), round(r.x0, 2), round(r.x1, 2)))
        if not horizontal and r.width < 0.5 and r.height > shortest:
            out.append((round(r.x0, 2), round(r.y0, 2), round(r.y1, 2)))
    return out


def charts():
    doc = pdf("charts")
    if not doc:
        return None
    black, green = (0.0, 0.0, 0.0), (0.0, 0.63, 0.0)
    axes = {i + 1: {"category axis": lines_of(doc[i], black, True),
                    "secondary value axis": lines_of(doc[i], green, False)} for i in range(5)}
    levels = {}
    for i in (8, 9):
        words = [(w[4], round((w[0] + w[2]) / 2, 2)) for w in doc[i].get_text("words") if w[4] in ("H1", "H2")]
        dividers = sorted({round(item[1].x, 2) for d in doc[i].get_drawings() if d["type"] == "s"
                           for item in d["items"] if item[0] == "l" and abs(item[1].x - item[2].x) < 0.01})
        levels[i + 1] = {"labels": words, "dividers": dividers}
    return {"axes": axes, "levels": levels}


def chartex():
    doc = pdf("chartex")
    if not doc:
        return None
    out = {}
    for i in range(len(doc)):
        page = doc[i]
        dots = sorted({(round(d["rect"].width, 2), round(d["rect"].height, 2)) for d in page.get_drawings()
                       if d["type"] == "f" and 1 < d["rect"].width < 8 and 1 < d["rect"].height < 8})
        labels = sorted(w[4] for w in page.get_text("words") if w[0] > 80 and w[1] < 440 * 72 / 72)
        out[i + 1] = {"dots": dots, "labels": labels}
    return out


def effects():
    doc = pdf("effects")
    if not doc:
        return None
    image = os.path.join(ROOT, "effects", "slide-15.png")
    rows = {}
    if os.path.exists(image):
        im = Image.open(image).convert("L")
        for name, x0, y in (("outline at 36 pt", 48, 102), ("outline at 400.75 pt", 534, 102),
                            ("fill at 76 pt", 101, 360), ("fill at 440.75 pt", 587, 360)):
            row = [im.getpixel((x, y)) < 128 for x in range(x0 + 20, x0 + 100)]
            rows[name] = [x0 + 20 + k for k in range(1, len(row)) if row[k] != row[k - 1]][:6]
    hebrew = []
    for b in doc[15].get_text("rawdict")["blocks"]:
        for line in b.get("lines", []):
            for span in line["spans"]:
                hebrew.append([round(span["origin"][1], 1), span["font"],
                               [[c["c"], round(c["origin"][0], 1)] for c in span["chars"]]])
    return {"pattern transitions px": rows, "hebrew": hebrew}


readings = json.load(open(OUT)) if os.path.exists(OUT) else {}
drawn = [deck for deck in CASES if os.path.isdir(os.path.join(ROOT, deck))]
readings.setdefault("alike", {}).update({deck: alike(deck) for deck in drawn})
for deck in drawn:
    if deck.endswith("-a") and deck[:-2] + "-b" in drawn:
        a, b = digests(deck), digests(deck[:-2] + "-b")
        readings.setdefault("pairs", {})[deck[:-2]] = [x == y for x, y in zip(a, b)]
for name, read in (("bubble-match", bubble_match), ("charts", charts), ("chartex", chartex), ("effects", effects)):
    value = read() if name in drawn or name == "bubble-match" else None
    if value is not None:
        readings[name] = value
readings["cases"] = CASES
with open(OUT, "w") as f:
    json.dump(readings, f, indent=1, sort_keys=True)
