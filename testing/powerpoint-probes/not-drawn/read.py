"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

- `autonum`, `autonum2`: per scheme, the label PowerPoint gives each number, from the PDF's
  text left of the paragraph's own `n<number>` on its baseline, with the faces drawing it.
- every deck: which slides PowerPoint drew pixel for pixel alike (`alike`, lists of slide
  numbers), so a `same-*` deck whose slides fall in one list draws nothing for its row; and
  for a `pair-<name>-a` and `-b` deck, whether each slide of one is the other's (`pairs`).
- `lines`: per slide, the red and blue ink and how much of it stands off the straight segments
  between the points (smoothed curves), and the ink of round blobs at the points (markers).
- `catax`: per slide, the box of the green tick label ink, and per label the box of its ink.
- `lbloffset`: per slide, where the category axis line stands and the box of the labels.
- `hlink`: per slide, the colours of the words' ink and whether a line runs under them.
- `pattern`, `boxes`: per slide, the colours in each region, or each fill colour's box.

Usage: python3 -I read.py <decks dir> <render root> <readings.json>
<render root> is what `testing/reference render` wrote: <deck>/slide-N.png and <deck>/deck.pdf.
"""

import hashlib
import json
import os
import re
import sys
from collections import Counter

import fitz
from PIL import Image

DECKS, ROOT, OUT = sys.argv[1:4]
CASES = json.load(open(os.path.join(DECKS, "cases.json")))
PX = 96 / 72


def pages(deck):
    folder = os.path.join(ROOT, deck)
    n = len(CASES[deck])
    return [os.path.join(folder, f"slide-{i + 1}.png") for i in range(n)]


def alike(deck):
    groups = {}
    for i, path in enumerate(pages(deck)):
        if not os.path.exists(path):
            continue
        digest = hashlib.sha256(Image.open(path).convert("RGB").tobytes()).hexdigest()
        groups.setdefault(digest, []).append(i + 1)
    return sorted(groups.values())


def near(p, q, tol=60):
    return all(abs(a - b) <= tol for a, b in zip(p, q))


def ink_box(image, test, box=None):
    x0, y0, x1, y1 = box or (0, 0, image.width, image.height)
    px = image.load()
    xs, ys = [], []
    for y in range(y0, y1):
        for x in range(x0, x1):
            if test(px[x, y]):
                xs.append(x)
                ys.append(y)
    if not xs:
        return None
    return [min(xs), min(ys), max(xs) + 1, max(ys) + 1, len(xs)]


def colours(image, box, n=5):
    x0, y0, x1, y1 = [int(v) for v in box]
    px = image.load()
    counts = Counter(px[x, y] for y in range(y0, y1) for x in range(x0, x1))
    total = sum(counts.values())
    return [["%02X%02X%02X" % c, round(k / total, 4)] for c, k in counts.most_common(n)]


def autonum(deck):
    """Per case, the label of each number: the text left of the paragraph's own `n<number>`
    on its baseline, glyph by glyph as the PDF holds them (a right-to-left label in the
    order its glyphs stand)."""
    doc = fitz.open(os.path.join(ROOT, deck, "deck.pdf"))
    out = []
    for case, page in zip(CASES[deck], doc):
        spans = []
        for block in page.get_text("rawdict")["blocks"]:
            for line in block.get("lines", []):
                for span in line["spans"]:
                    text = "".join(c["c"] for c in span["chars"])
                    if text.strip():
                        spans.append((span["bbox"], text, span["font"]))
        labels = {}
        for box, text, _ in spans:
            m = re.fullmatch(r"\s*n(\d+)\s*", text)
            if not m:
                continue
            middle = (box[1] + box[3]) / 2
            left = sorted(
                (b, t, f) for b, t, f in spans
                if b[2] <= box[0] + 1 and abs((b[1] + b[3]) / 2 - middle) < 3 and box[0] - b[0] < 200
                and not re.fullmatch(r"\s*n\d+\s*", t)
            )
            labels[m.group(1)] = {"label": "".join(t for _, t, _ in left).strip(),
                                  "fonts": sorted({f for _, _, f in left})}
        out.append({"scheme": case["scheme"], "labels": {str(n): labels.get(str(n)) for n in case["numbers"]}})
    return out


def lines():
    out = []
    for case, path in zip(CASES["lines"], pages("lines")):
        image = Image.open(path).convert("RGB")
        red = ink_box(image, lambda p: near(p, (255, 0, 0)))
        blue = ink_box(image, lambda p: near(p, (0, 0, 255)))
        out.append({"case": case, "red": red, "blue": blue})
    return out


def catax():
    out = []
    for case, path in zip(CASES["catax"], pages("catax")):
        image = Image.open(path).convert("RGB")
        green = lambda p: p[1] > 100 and p[0] < 120 and p[2] < 120  # noqa: E731
        whole = ink_box(image, green)
        labels = []
        if whole:
            # Split the ink into runs of columns (a bar chart) or rows (horizontal bars).
            x0, y0, x1, y1, _ = whole
            px = image.load()
            horizontal = case.get("bar_dir") == "bar"
            span = range(y0, y1) if horizontal else range(x0, x1)
            hit = [any(green(px[x, s] if horizontal else px[s, y]) for x in range(x0, x1)) if horizontal
                   else any(green(px[s, y]) for y in range(y0, y1)) for s in span]
            runs, start, gap = [], None, 0
            for k, on in enumerate(hit):
                if on:
                    start = k if start is None else start
                    gap = 0
                elif start is not None:
                    gap += 1
                    if gap > (6 if horizontal else 12):
                        runs.append((start, k - gap + 1))
                        start, gap = None, 0
            if start is not None:
                runs.append((start, len(hit) - gap))
            for a, b in runs:
                box = (x0, y0 + a, x1, y0 + b) if horizontal else (x0 + a, y0, x0 + b, y1)
                labels.append(ink_box(image, green, box))
        out.append({"case": case, "labels_box": whole, "labels": labels})
    return out


def hlink():
    out = []
    for case, path in zip(CASES["hlink"], pages("hlink")):
        image = Image.open(path).convert("RGB")
        box = (36 * PX, 36 * PX, 676 * PX, 116 * PX)
        found = colours(image, box, 4)
        ink = ink_box(image, lambda p: p != (255, 255, 255), tuple(int(v) for v in box))
        under = None
        if ink:
            # A full-width row of ink in the lower fifth of the ink's box is an underline.
            px = image.load()
            x0, y0, x1, y1, _ = ink
            for y in range(y1 - 1, y0 + (y1 - y0) * 4 // 5, -1):
                row = sum(1 for x in range(x0, x1) if px[x, y] != (255, 255, 255))
                if row > 0.9 * (x1 - x0):
                    under = {"y": y, "colour": "%02X%02X%02X" % px[(x0 + x1) // 2, y]}
                    break
        out.append({"case": case, "colours": found, "ink": ink, "underline": under})
    return out


def pattern():
    out = []
    for case, path in zip(CASES["pattern"], pages("pattern")):
        image = Image.open(path).convert("RGB")
        regions = {
            "background": (700 * PX - 40, 380 * PX, 700 * PX, 400 * PX),
            "table": (370 * PX, 46 * PX, 650 * PX, 186 * PX),
            "outline": (40 * PX, 240 * PX, 330 * PX, 254 * PX),
        }
        out.append({"case": case, "regions": {k: colours(image, v) for k, v in regions.items()}})
    return out


BOX_COLOURS = {"title": (0, 255, 0), "legend": (255, 165, 0), "axis_title": (0, 255, 255),
               "units": (255, 255, 0), "trendline": (255, 0, 255)}


def boxes():
    out = []
    for case, path in zip(CASES["boxes"], pages("boxes")):
        image = Image.open(path).convert("RGB")
        found = {k: ink_box(image, lambda p, c=c: near(p, c, 12)) for k, c in BOX_COLOURS.items()}
        out.append({"case": case, "boxes": found})
    return out


def lbloffset():
    """Per slide, where the axis line stands and where the green labels start, px."""
    out = []
    for case, path in zip(CASES["lbloffset"], pages("lbloffset")):
        image = Image.open(path).convert("RGB")
        px = image.load()
        horizontal = case.get("bar")
        dark = lambda p: max(p) < 80  # noqa: E731
        green = lambda p: p[1] > 100 and p[0] < 120 and p[2] < 120  # noqa: E731
        if horizontal:
            line = [x for x in range(image.width) if sum(1 for y in range(60, 480) if dark(px[x, y])) > 300]
            ink = ink_box(image, green)
            out.append({"case": case, "axis_x": line, "labels_box": ink})
        else:
            line = [y for y in range(image.height) if sum(1 for x in range(100, 860) if dark(px[x, y])) > 600]
            ink = ink_box(image, green)
            out.append({"case": case, "axis_y": line, "labels_box": ink})
    return out


def pairs():
    """For each `pair-<name>-a` and `-b` both drawn, whether each slide of one is pixel for
    pixel the other's."""
    out = {}
    for deck in CASES:
        if not deck.endswith("-a") or not deck.startswith("pair-"):
            continue
        other = deck[:-2] + "-b"
        if not (os.path.isdir(os.path.join(ROOT, deck)) and os.path.isdir(os.path.join(ROOT, other))):
            continue
        out[deck[5:-2]] = [
            Image.open(a).convert("RGB").tobytes() == Image.open(b).convert("RGB").tobytes()
            for a, b in zip(pages(deck), pages(other))
        ]
    return out


readings = {"alike": {deck: alike(deck) for deck in CASES if os.path.isdir(os.path.join(ROOT, deck))},
            "pairs": pairs()}
for deck, reader in [("autonum", lambda: autonum("autonum")), ("autonum2", lambda: autonum("autonum2")),
                     ("lines", lines), ("catax", catax), ("hlink", hlink), ("pattern", pattern),
                     ("boxes", boxes), ("lbloffset", lbloffset)]:
    if os.path.isdir(os.path.join(ROOT, deck)):
        readings[deck] = reader()
with open(OUT, "w") as f:
    json.dump(readings, f, indent=1, ensure_ascii=False)
    f.write("\n")
