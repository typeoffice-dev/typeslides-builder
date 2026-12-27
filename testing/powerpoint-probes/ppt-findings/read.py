"""Reads what PowerPoint drew for the probe decks of make_decks.py.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
Needs PyMuPDF (fitz) and Pillow. Lengths are in points, read from the PDF PowerPoint saved.
Each probe whose render is in the out dir is read and written over its entry in
readings.json; the entries of probes not rendered this time are kept.
"""

import json
import os
import sys

import fitz
from PIL import Image

DECKS, OUT, DEST = sys.argv[1:4]
BOXES = json.load(open(os.path.join(DECKS, "boxes.json")))


def page(name, slide=1):
    pages = json.load(open(os.path.join(OUT, name, "reference.json")))["pages"]
    return fitz.open(os.path.join(OUT, name, "deck.pdf"))[pages.index(slide)]


def spans(pg):
    out = []
    for b in pg.get_text("dict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                if s["text"].strip():
                    out.append({
                        "text": s["text"],
                        "x": round(s["origin"][0], 2),
                        "y": round(s["origin"][1], 2),
                        "size": round(s["size"], 2),
                        "font": s["font"],
                    })
    return out


def lines_in(all_spans, bx):
    """The spans inside a box grouped into lines by baseline, top to bottom."""
    inside = [s for s in all_spans if bx["x"] - 1 <= s["x"] <= bx["x"] + bx["w"] and bx["y"] <= s["y"] <= bx["y"] + bx["h"] + 1]
    inside.sort(key=lambda s: (s["y"], s["x"]))
    lines = []
    for s in inside:
        if lines and abs(lines[-1][0]["y"] - s["y"]) < 0.2:
            lines[-1].append(s)
        else:
            lines.append([s])
    return lines


readings = json.load(open(DEST)) if os.path.exists(DEST) else {}


def rendered(name):
    return os.path.exists(os.path.join(OUT, name, "deck.pdf"))


# Line metrics and mixed sizes: each line's baseline below its box's top.
for name in [n for n in BOXES if (n.startswith("lm-") or n == "mixed-sizes") and rendered(n)]:
    sp = spans(page(name))
    rows = []
    for bx in BOXES[name]:
        lines = lines_in(sp, bx)
        rows.append({
            "box": bx["label"],
            "baselines": [round(ln[0]["y"] - bx["y"], 2) for ln in lines],
            "texts": ["".join(s["text"] for s in ln) for ln in lines],
            "fonts": [sorted({s["font"] for s in ln}) for ln in lines],
        })
    readings[name] = rows

# Scripts: each shifted run's size and how far its baseline stands above the line's.
for name in [n for n in BOXES if n.startswith("scripts-") and n != "scripts-lines" and rendered(n)]:
    sp = spans(page(name))
    rows = []
    # The shifted run is its own span, the n-th "2" on the n-th line.
    base = sorted((s for s in sp if s["text"].startswith(("Hx", "한x"))), key=lambda s: s["y"])
    twos = sorted((s for s in sp if s["text"].strip() == "2"), key=lambda s: s["y"])
    for b, t in zip(base, twos):
        rows.append({"base_y": b["y"], "size": t["size"], "base_size": b["size"], "raised": round(b["y"] - t["y"], 2)})
    readings[name] = rows
if rendered("scripts-lines"):
    sp = spans(page("scripts-lines"))
    readings["scripts-lines"] = [
        {"box": bx["label"], "lines": [[{"text": s["text"], "y": round(s["y"] - bx["y"], 2), "size": s["size"]} for s in ln] for ln in lines_in(sp, bx)]}
        for bx in BOXES["scripts-lines"]
    ]

# The signs: the characters each face drew, by code point.
for name in [n for n in BOXES if n.startswith("glyph-signs-") and rendered(n)]:
    faces = {}
    for s in page(name).get_texttrace():
        face = s["font"].split("+")[-1]
        faces.setdefault(face, set()).update(chr(c[0]) for c in s["chars"] if c[0] > 0x7E)
    readings[name] = {face: "".join(sorted(chars)) for face, chars in sorted(faces.items()) if chars}

# Glyph fallback: the face each character was drawn in.
for name in [n for n in BOXES if n.startswith("glyph-") and not n.startswith("glyph-signs-") and rendered(n)]:
    sp = spans(page(name))
    readings[name] = [{"text": s["text"], "font": s["font"], "x": s["x"], "y": s["y"]} for s in sorted(sp, key=lambda s: (s["x"] // 100, s["y"]))]

# Data labels: the label texts and the small filled squares beside them.
for name in sorted(os.listdir(OUT)):
    if not (name.startswith("label-") or name.startswith("numfmt-")):
        continue
    # chart-scale.pptx shows the chart probed on its fourth slide.
    pg = page(name, 4 if name.startswith("numfmt-") else 1)
    squares = []
    for d in pg.get_drawings():
        r = d.get("rect")
        if d.get("fill") and r is not None and 1 < r.width < 20 and 1 < r.height < 20:
            squares.append({"x": round(r.x0, 2), "y": round(r.y0, 2), "w": round(r.width, 2), "h": round(r.height, 2), "fill": "%02X%02X%02X" % tuple(round(c * 255) for c in d["fill"])})
    readings[name] = {"spans": spans(pg), "squares": squares}

# Placeholders: which paints each box shows, from the 96 dpi PNG.
for name in [n for n in ("placeholder-no-geometry", "placeholder-master-ellipse") if rendered(n)]:
    img = Image.open(os.path.join(OUT, name, "slide-1.png")).convert("RGB")
    px = img.load()

    def count(box, rgb, tol=6):
        x0, y0, x1, y1 = box
        n = 0
        for y in range(y0, y1):
            for x in range(x0, x1):
                if all(abs(a - b) <= tol for a, b in zip(px[x, y], rgb)):
                    n += 1
        return n

    title = (64, 48, 64 + 1152, 48 + 80)
    body = (64, 150, 64 + 1152, 150 + 300)
    readings[name] = {
        "title_FFC000": count(title, (0xFF, 0xC0, 0x00)),
        "title_black": count(title, (0, 0, 0), 30),
        "title_corner_FFC000": count((64, 48, 74, 58), (0xFF, 0xC0, 0x00)),
        "body_9DC3E6": count(body, (0x9D, 0xC3, 0xE6)),
        "body_corner_9DC3E6": count((64, 150, 74, 160), (0x9D, 0xC3, 0xE6)),
        "size": img.size,
    }

# Vertical forms: the characters each face's column names in the PDF (a vertical form names
# its presentation-form code point, U+FE10 to U+FE48, where the face's cmap gives it one).
if rendered("vertical-forms"):
    forms = {}
    for b in page("vertical-forms").get_text("rawdict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                for c in s["chars"]:
                    forms.setdefault(s["font"], []).append(f"U+{ord(c['c']):04X}")
    readings["vertical-forms"] = forms

# Latin breaks: each box's lines as PowerPoint broke them.
for name in [n for n in BOXES if n.startswith("latin-breaks") and rendered(n)]:
    sp = spans(page(name))
    readings[name] = {bx["label"]: ["".join(s["text"] for s in ln) for ln in lines_in(sp, bx)] for bx in BOXES[name]}

with open(DEST, "w") as f:
    json.dump(readings, f, indent=1, ensure_ascii=False)
print("wrote", DEST)
