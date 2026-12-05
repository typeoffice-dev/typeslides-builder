"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

- every deck: which slides PowerPoint drew pixel for pixel alike (`alike`, lists of slide numbers).
- `links`: per slide, the colour at the picture's centre and the share of the picture's box that
  is not the slide's white.
- `sysclr`: per slide and token, the colour at the box's centre.
- `svgblend`: per mode, the colours where the circle lies over the orange square, over the blue
  rectangle and over the white ground.
- `emfplus`: per slide, the colours at the rectangle's corner, the ellipse's centre and the
  triangle's centre.
- `warp-glyphs`, `wordart-fill`, `txsp`, `ole`, `big`: per slide, the box of the ink that is not white.

Usage: python3 -I read.py <decks dir> <render root> <readings.json>
<render root> is what `testing/reference render` wrote: <deck>/slide-N.png.
"""

import hashlib
import json
import os
import sys

from PIL import Image

DECKS, ROOT, OUT = sys.argv[1:4]
CASES = json.load(open(os.path.join(DECKS, "cases.json")))
PX = 96 / 72


def pages(deck):
    folder = os.path.join(ROOT, deck)
    return [os.path.join(folder, f"slide-{i + 1}.png") for i in range(len(CASES[deck]))]


def image(deck, n):
    path = pages(deck)[n]
    return Image.open(path).convert("RGB") if os.path.exists(path) else None


def alike(deck):
    groups = {}
    for i, path in enumerate(pages(deck)):
        if os.path.exists(path):
            digest = hashlib.sha256(Image.open(path).convert("RGB").tobytes()).hexdigest()
            groups.setdefault(digest, []).append(i + 1)
    return sorted(groups.values())


def at(img, x_pt, y_pt):
    return "%02X%02X%02X" % img.getpixel((round(x_pt * PX), round(y_pt * PX)))


def ink_box(img, threshold=245):
    px = img.load()
    xs, ys = [], []
    for y in range(0, img.height, 2):
        for x in range(0, img.width, 2):
            if min(px[x, y]) < threshold:
                xs.append(x)
                ys.append(y)
    if not xs:
        return None
    return [round(min(xs) / PX, 1), round(min(ys) / PX, 1), round(max(xs) / PX, 1), round(max(ys) / PX, 1)]


readings = {}
for deck in CASES:
    entry = {"alike": alike(deck)}
    slides = []
    for n in range(len(CASES[deck])):
        img = image(deck, n)
        if img is None:
            slides.append(None)
            continue
        if deck == "links":
            slides.append({"centre": at(img, 360, 202), "corner": at(img, 170, 90), "ink": ink_box(img)})
        elif deck == "sysclr":
            slides.append({t: at(img, 70 + (i % 6) * 115, 50 + (i // 6) * 75)
                           for i, t in enumerate(CASES[deck][n]["tokens"])})
        elif deck == "svgblend":
            # Picture i spans (20 + col * 175, 20 + row * 95) at 160 x 96 pt for a 200 x 120 SVG.
            k = 160 / 200
            out = {}
            for i, mode in enumerate(CASES[deck][n]["modes"]):
                x0, y0 = 20 + (i % 4) * 175, 20 + (i // 4) * 95
                out[mode] = {"over-orange": at(img, x0 + 105 * k, y0 + 15 * k),
                             "over-blue": at(img, x0 + 75 * k, y0 + 60 * k),
                             "over-white": at(img, x0 + 160 * k, y0 + 60 * k)}
            slides.append(out)
        elif deck == "emfplus":
            # The picture is 480 x 240 pt for a 192 x 96 px metafile: 2.5 pt a pixel.
            k = 2.5
            slides.append({"rect": at(img, 120 + 12 * k, 60 + 84 * k), "ellipse": at(img, 120 + 56 * k, 60 + 48 * k),
                           "triangle": at(img, 120 + 146 * k, 60 + 66 * k), "ink": ink_box(img)})
        else:
            slides.append({"ink": ink_box(img)})
    entry["slides"] = slides
    readings[deck] = entry

with open(OUT, "w") as f:
    json.dump(readings, f, indent=1)
print(f"wrote {OUT}")
