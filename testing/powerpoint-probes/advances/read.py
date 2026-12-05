"""Reads what PowerPoint drew for the decks of make_decks.py.

Usage: python3 -I read.py <decks dir> <render out dir> <readings.json>
Needs PyMuPDF (fitz). Lengths are in points, read from the PDF PowerPoint saved.

origins: each glyph's advance (the next origin less this one) against the face's `hmtx` advance at
the size, as the difference in 1/8 pt steps; a space is read with the glyph before it.
sweep: for each word and face, the narrowest box width at which the word stays on one line, against
the width its `hmtx` advances sum to.
"""

import json
import os
import sys

import fitz

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE]
from sfnt import Font  # noqa: E402

DECKS, OUT, DEST = sys.argv[1:4]
BOXES = json.load(open(os.path.join(DECKS, "boxes.json")))
DFONTS = "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts"
FILES = {"Verdana": "verdana.ttf", "Meiryo": "meiryo.ttc", "Arial": "arial.ttf", "Tahoma": "tahoma.ttf"}


def pages(name):
    index = json.load(open(os.path.join(OUT, name, "reference.json")))["pages"]
    doc = fitz.open(os.path.join(OUT, name, "deck.pdf"))
    return {slide: doc[i] for i, slide in enumerate(index)}


def chars(pg):
    out = []
    for b in pg.get_text("rawdict")["blocks"]:
        for line in b.get("lines", []):
            for s in line["spans"]:
                for c in s["chars"]:
                    out.append({"c": c["c"], "x": c["origin"][0], "y": c["origin"][1]})
    return out


def inside(all_chars, bx):
    got = [c for c in all_chars if bx["x"] - 0.5 <= c["x"] <= bx["x"] + bx["w"] + 0.5 and bx["y"] <= c["y"] <= bx["y"] + bx["h"] + 1]
    got.sort(key=lambda c: (round(c["y"], 1), c["x"]))
    lines = []
    for c in got:
        if lines and abs(lines[-1][0]["y"] - c["y"]) < 0.2:
            lines[-1].append(c)
        else:
            lines.append([c])
    return lines


result = {"origins": [], "sweep": []}
fonts = {}


def font(face):
    if face not in fonts:
        fonts[face] = Font(os.path.join(DFONTS, FILES[face]))
    return fonts[face]


pg = pages("origins")
cs = {s: chars(p) for s, p in pg.items()}
for bx in BOXES["origins"]:
    (line,) = inside(cs[bx["slide"]], bx)
    text = bx["text"]
    f = font(bx["face"])
    # PDF characters omit the spaces: map the drawn glyphs to the text's non-space characters.
    glyphs = [c for c in line if c["c"].strip()]
    letters = [ch for ch in text if ch != " "]
    assert "".join(c["c"] for c in glyphs) == "".join(letters), (bx["face"], bx["size"], "".join(c["c"] for c in glyphs))
    rows = []
    k = 0
    for i, ch in enumerate(text[:-1]):
        if ch == " ":
            continue
        nxt = text[i + 1]
        step_chars = 1
        adv = f.advance(ch) * bx["size"] / f.upem
        if nxt == " ":
            adv += f.advance(" ") * bx["size"] / f.upem
        if k + 1 >= len(glyphs):
            break
        read = glyphs[k + 1]["x"] - glyphs[k]["x"]
        rows.append({"pair": ch + ("_" if nxt == " " else ""), "read": round(read, 3), "hmtx": round(adv, 3)})
        k += 1
    result["origins"].append({"face": bx["face"], "size": bx["size"], "rows": rows})

pg = pages("sweep")
cs = {s: chars(p) for s, p in pg.items()}
groups = {}
for bx in BOXES["sweep"]:
    lines = inside(cs[bx["slide"]], bx)
    # A box too narrow breaks inside the word; a box that fits holds the word on one line.
    groups.setdefault((bx["face"], bx["text"], bx["size"], bx.get("bullet", "")), []).append((bx["w"], len(lines), bx["exact"]))
for (face, word, size, bullet), rows in groups.items():
    rows.sort()
    fits = [w for w, n, _ in rows if n == 1]
    result["sweep"].append({
        "face": face, "word": word, "size": size, "bullet": bullet, "hmtx": round(rows[0][2], 3),
        "narrowest_fit": min(fits) if fits else None,
        "widest_break": max([w for w, n, _ in rows if n > 1], default=None),
        "lines": [[w, n] for w, n, _ in rows],
    })
json.dump(result, open(DEST, "w"), indent=1)
for r in result["sweep"]:
    print(r["face"], r["word"], r["size"], r["bullet"], "hmtx", r["hmtx"], "fits from", r["narrowest_fit"], "breaks to", r["widest_break"])
