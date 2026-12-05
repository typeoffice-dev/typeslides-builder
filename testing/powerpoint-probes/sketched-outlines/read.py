"""Reads PowerPoint's PDFs of the sketched-outline decks into readings.json: per slide, each
path PowerPoint drew (fill or stroke, its segments, its first segment's points in pt), the slides
whose paths are equal to an earlier slide's within 0.001 pt, and per slide of sk-text the box of
its words in pt.

Usage: python3 -I read.py <render out dir> <readings.json>
"""

import json
import os
import sys

import pymupdf

DECKS = ["sk-draw", "sk-text", "sk-line"]


def paths(page):
    """The page's paths but the slide's background and markers (single rectangles)."""
    out = []
    for d in page.get_drawings():
        items = d["items"]
        if len(items) == 1 and items[0][0] == "re":
            continue
        segments = [[(round(p.x, 3), round(p.y, 3)) for p in it[1:] if hasattr(p, "x")] for it in items]
        out.append({"kind": "fill" if d["type"] == "f" else "stroke", "segments": segments})
    return out


def same(a, b):
    if len(a) != len(b):
        return False
    for pa, pb in zip(a, b):
        if pa["kind"] != pb["kind"] or len(pa["segments"]) != len(pb["segments"]):
            return False
        for sa, sb in zip(pa["segments"], pb["segments"]):
            if any(abs(x - y) > 0.001 for p, q in zip(sa, sb) for x, y in zip(p, q)):
                return False
    return True


def main():
    out_dir, target = sys.argv[1:3]
    readings = {}
    for deck in DECKS:
        pdf = os.path.join(out_dir, deck, "deck.pdf")
        if not os.path.exists(pdf):
            continue
        doc = pymupdf.open(pdf)
        slides = []
        for n, page in enumerate(doc, start=1):
            drawn = paths(page)
            equal = next((s["slide"] for s in slides if same(s["paths"], drawn)), None)
            words = [w[:4] for w in page.get_text("words")]
            slides.append({
                "slide": n,
                "paths": drawn,
                "same_as": equal,
                "words": [round(v, 2) for v in words[0]] if words else None,
            })
        readings[deck] = [
            {
                "slide": s["slide"],
                "same_as": s["same_as"],
                "words": s["words"],
                "paths": [{"kind": p["kind"], "segments": len(p["segments"]), "first": p["segments"][0]}
                          for p in s["paths"]],
            }
            for s in slides
        ]
    with open(target, "w") as f:
        json.dump(readings, f, indent=1, ensure_ascii=False)
        f.write("\n")


if __name__ == "__main__":
    main()
