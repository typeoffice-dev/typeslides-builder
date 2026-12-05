"""Reads the axis-aligned edge probe into readings.json.

Usage: python3 -I read.py <out dir> <readings.json>

<out dir> holds boxes.json, edges.pdf, png/group-<slide>.png (PowerPoint's pictures of slides 4
to 6) and, when run.sh captured them, screen-<slide>.png (PowerPoint's window showing slides 1
and 3). For every filled rectangle and each axis, an edge pair is read along the line through
the rectangle's middle: the pixels painted at all, the pixels painted partly, and whether the
painted run is the one the centre rule gives (a pixel is painted when its centre is inside,
an edge on a centre resolved half down as `ceil(x - 0.5)` or half up as `floor(x + 0.5)`).
"""

import json
import math
import os
import subprocess
import sys
import tempfile
from fractions import Fraction

from PIL import Image

SLIDE_W, SLIDE_H = 960, 720
EMU_PER_PX = 9525


def longest_white(values):
    best, start = (0, 0), None
    for i, v in enumerate(list(values) + [None]):
        if v == (255, 255, 255) and start is None:
            start = i
        elif v != (255, 255, 255) and start is not None:
            if i - start > best[1] - best[0]:
                best = (start, i)
            start = None
    return best


def slide_frame(im):
    """The slide's origin and scale in a window capture: the white area inside the grey pane."""
    px = im.load()
    w, h = im.size
    x0, x1 = longest_white(px[x, h // 2] for x in range(w))
    scale = (x1 - x0) / SLIDE_W
    y0, y1 = longest_white(px[x1 - 3, y] for y in range(h))
    assert abs((y1 - y0) - SLIDE_H * scale) < 1, (y0, y1, scale)
    return x0, y0, scale


def edge_pairs(im, boxes, slide, x0, y0, scale):
    px = im.load()
    out = []
    for b in boxes:
        if b["slide"] != slide or b["kind"] != "fill":
            continue
        for axis in ("x", "y"):
            # Exact positions from the EMU the deck states, so an edge on a pixel centre is a tie
            # and not a rounding error either side of one.
            o = x0 if axis == "x" else y0
            k = Fraction(scale).limit_denominator(1000)
            start = Fraction(round(b[axis] * EMU_PER_PX), EMU_PER_PX)
            size = Fraction(round((b["w"] if axis == "x" else b["h"]) * EMU_PER_PX), EMU_PER_PX)
            a, e = start * k + o, (start + size) * k + o
            m = int((b["y"] + b["h"] / 2) * scale + y0) if axis == "x" else int((b["x"] + b["w"] / 2) * scale + x0)
            lo, hi = math.floor(a) - 3, math.floor(e) + 4
            cover = [255 - (px[i, m][0] if axis == "x" else px[m, i][0]) for i in range(lo, hi)]
            painted = [lo + i for i, v in enumerate(cover) if v > 0]
            partly = [lo + i for i, v in enumerate(cover) if 0 < v < 250]
            run = [painted[0], painted[-1] + 1] if painted else None
            out.append({
                "side": b["side"], "phase": b["phase"], "axis": axis, "from": round(float(a), 3), "to": round(float(e), 3),
                "painted": run, "partly": len(partly),
                "half_down": run == [math.ceil(a - 0.5), math.ceil(e - 0.5)],
                "half_up": run == [math.floor(a + 0.5), math.floor(e + 0.5)],
            })
    return out


def outlines_and_seams(im, boxes, slide, scale):
    """Slide 6: each outline's left side along the middle row (pixels painted, pixels painted
    partly) and each seam's pixels that are neither the blue nor the red fill."""
    px = im.load()
    lines, seams = [], []
    for b in boxes:
        if b["slide"] != slide:
            continue
        m = int((b["y"] + b["h"] / 2) * scale)
        if b["kind"] == "outline":
            k = Fraction(scale).limit_denominator(1000)
            centre = Fraction(round(b["x"] * EMU_PER_PX), EMU_PER_PX) * k
            lo, hi = math.floor((b["x"] - b["line"]) * scale) - 2, math.floor((b["x"] + b["line"]) * scale) + 3
            cover = [255 - px[i, m][0] for i in range(lo, hi)]
            painted = [lo + i for i, v in enumerate(cover) if v > 0]
            n = len(painted)
            lines.append({"line": round(b["line"], 3), "phase": b["phase"],
                          "device_width": round(b["line"] * scale, 3), "centre": round(float(centre), 3),
                          "painted": n, "partly": sum(1 for v in cover if 0 < v < 250),
                          "start": painted[0] if painted else None,
                          # The band's start as the pixel holding the centre rounded half up,
                          # less half the band's pixels rounded down.
                          "start_rule": painted[0] == math.floor(centre + Fraction(1, 2)) - n // 2 if painted else None})
        elif b["kind"] == "seam":
            c = math.floor(b["seam"] * scale)
            mixed = [px[i, m] for i in range(c - 2, c + 3) if px[i, m] not in ((0, 0, 255), (255, 0, 0))]
            seams.append({"phase": b["phase"], "neither_fill": len(mixed)})
    return lines, seams


def summary(pairs):
    return {
        "pairs": len(pairs),
        "with_partial_pixels": sum(1 for p in pairs if p["partly"]),
        "centre_rule_half_down": sum(p["half_down"] for p in pairs),
        "centre_rule_half_up": sum(p["half_up"] for p in pairs),
    }


def main(out, readings):
    boxes = json.load(open(os.path.join(out, "boxes.json")))
    result = {}
    for slide in (4, 5):
        im = Image.open(os.path.join(out, "png", f"group-{slide}.png")).convert("RGB")
        scale = im.size[0] / SLIDE_W
        pairs = edge_pairs(im, boxes, slide, 0, 0, scale)
        result[f"picture-{slide}"] = {"scale": scale, **summary(pairs),
                                     "not_half_up": [p for p in pairs if not p["half_up"]]}
    im = Image.open(os.path.join(out, "png", "group-6.png")).convert("RGB")
    lines, seams = outlines_and_seams(im, boxes, 6, im.size[0] / SLIDE_W)
    result["picture-6"] = {"outlines": lines, "seams": seams}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["pdftocairo", "-r", "96", "-png", "-f", "1", "-l", "2",
                        os.path.join(out, "edges.pdf"), os.path.join(tmp, "p")], check=True)
        for slide in (1, 2):
            name = next(f for f in sorted(os.listdir(tmp)) if f.endswith(f"-{slide}.png"))
            im = Image.open(os.path.join(tmp, name)).convert("RGB")
            result[f"pdf-{slide}"] = {"scale": 1.0, **summary(edge_pairs(im, boxes, slide, 0, 0, 1.0))}
    for slide in (1,):
        path = os.path.join(out, f"screen-{slide}.png")
        if not os.path.exists(path):
            continue
        im = Image.open(path).convert("RGB")
        x0, y0, scale = slide_frame(im)
        pairs = edge_pairs(im, boxes, slide, x0, y0, scale)
        s = summary(pairs)
        result[f"screen-{slide}"] = {"scale": scale, "pairs": s["pairs"],
                                     "with_partial_pixels": s["with_partial_pixels"]}
    with open(readings, "w") as f:
        json.dump(result, f, indent=1)
        f.write("\n")
    for k, v in result.items():
        if k == "picture-6":
            print(k, "outlines (line px, device width, painted, partly):",
                  sorted({(o["line"], o["device_width"], o["painted"], o["partly"]) for o in v["outlines"]}),
                  "band start rule holds:", sum(bool(o["start_rule"]) for o in v["outlines"]), "of", len(v["outlines"]),
                  "seam pixels of neither fill:", sum(x["neither_fill"] for x in v["seams"]))
        else:
            print(k, {x: y for x, y in v.items() if x != "not_half_up"})


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
