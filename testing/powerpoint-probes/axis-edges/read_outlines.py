"""Reads the second outline-kind probe into outlines-readings.json.

Usage: python3 -I read_outlines.py <outlines.json> <pictures dir> <readings.json>

<pictures dir> holds group-<slide>.png, a picture of each grouped slide at 330 dpi (PowerPoint's,
or TypeSlides's at `--scale 3.4375`, so both are read the same way).

A band is the run of pixels a line paints across its centre, read across one straight side: its
pixels (`n`), how many are painted partly, its edges to a fraction of a pixel, and whether it is
the crisp outline rule's, `n = max(1, round(device width))` pixels starting at
`floor(centre + 0.5) - floor(n / 2)`, the centre computed exactly from the EMU the deck states.
Three kinds are checked against a positional rule instead (`model_rule`: a band `n` wide about
the centre the rule predicts, its edges within a hundredth of a pixel):
- a picture's line (`p:pic`): outside the frame, centred on `quarter(floor(e + 0.5) -+ w / 2)`
  for an edge at `e` and a stated width `w`, `quarter(c) = floor(4c + 0.5) / 4`;
- an inset line: centred on `E + floor((n - 1) / 2)` on the low side and `E + 1 - floor(n / 2)`
  on the high side, `E = floor(e + 0.5)`;
- a connector (`p:cxnSp`): the whole path moved by `crisp_centre(x0) - x0` across and
  `crisp_centre(y0) - y0` down, `x0 y0` the box's top-left corner and `crisp_centre(c) =
  floor(c + 0.5) - floor(n / 2) + n / 2`. A width on a curve or a slanted side
is the ink across it, the painted coverage summed along a line through it and turned into the
width across the stroke. A dashed side is read as its runs of painted pixels.
"""

import json
import math
import os
import sys
from fractions import Fraction

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from pixels import open_rgb  # noqa: E402

SLIDE_W = 960
EMU_PER_PX = 9525


def exact(px):
    return Fraction(round(px * EMU_PER_PX), EMU_PER_PX)


def cover(px, x, y):
    r, g, b = px[x, y][:3]
    return 255 - min(r, g, b)


def values_across(px, size, centre, reach, along, axis):
    lo = max(0, math.floor(centre - reach) - 3)
    hi = min(size[0 if axis == "x" else 1], math.floor(centre + reach) + 4)
    return lo, [cover(px, i, along) if axis == "x" else cover(px, along, i) for i in range(lo, hi)]


def crisp_centre(c, n):
    """Where the crisp outline rule puts the centre of a band of `n` pixels about `c`."""
    return math.floor(c + Fraction(1, 2)) - n // 2 + Fraction(n, 2)


def band(px, size, edge, width, k, along, axis, model=None):
    """The band of the line along `edge` (slide px), read across it at `along` (device px).
    `model` is the centre (device px) a positional rule predicts for it, checked against the
    band's edges read to a fraction of a pixel from the partly painted pixels at its ends."""
    centre = edge * k
    look = model if model is not None else centre
    lo, values = values_across(px, size, look, width * k, along, axis)
    painted = [lo + i for i, v in enumerate(values) if v > 0]
    n = len(painted)
    expected_n = max(1, round(float(width * k)))
    out = {
        "centre": round(float(centre), 3), "device_width": round(float(width * k), 3), "n": n,
        "partly": sum(1 for v in values if 0 < v < 250),
        "start": painted[0] if painted else None,
        "contiguous": bool(painted) and painted[-1] - painted[0] + 1 == n,
        "width_rule": n == expected_n,
        "start_rule": bool(painted) and painted[0] == math.floor(centre + Fraction(1, 2)) - n // 2,
    }
    if painted:
        first, last = values[painted[0] - lo], values[painted[-1] - lo]
        a = painted[0] + 1 - Fraction(first, 255)
        b = painted[-1] + Fraction(last, 255)
        out["edges"] = [round(float(a), 3), round(float(b), 3)]
        out["ink"] = round(float(sum(values)) / 255, 3)
    if model is not None:
        half = Fraction(expected_n, 2)
        out["model"] = round(float(model), 3)
        out["model_rule"] = bool(painted) and abs(float(a - (model - half))) < 0.01 \
            and abs(float(b - (model + half))) < 0.01
    return out


def quarter(c):
    return Fraction(math.floor(4 * c + Fraction(1, 2)), 4)


def picture_centre(e, w, low):
    """A picture's line lies outside its frame: its centre is the frame's edge rounded to a whole
    pixel and moved out by half the stated width, on a quarter pixel."""
    edge = math.floor(e + Fraction(1, 2))
    return quarter(edge - w / 2) if low else quarter(edge + w / 2)


def inset_centre(e, n, low):
    """An inset line's centre: on a whole pixel, floor((n - 1) / 2) inside the rounded edge on the
    low side and floor(n / 2) - 1 inside it on the high side."""
    edge = math.floor(e + Fraction(1, 2))
    return edge + (n - 1) // 2 if low else edge + 1 - n // 2


def ink(px, size, centre, reach, along, axis):
    """The coverage across a stroke near `centre` (device px), in pixels."""
    _, values = values_across(px, size, centre, reach, along, axis)
    return sum(values) / 255, sum(1 for v in values if 0 < v < 250)


def partly_in(px, size, box, k, pad):
    x0, y0, x1, y1 = box
    a, b = max(0, math.floor(x0 * k - pad)), min(size[0], math.ceil(x1 * k + pad))
    c, d = max(0, math.floor(y0 * k - pad)), min(size[1], math.ceil(y1 * k + pad))
    return sum(1 for x in range(a, b) for y in range(c, d) if 0 < cover(px, x, y) < 250)


def runs(values):
    """(start, length, partly) of each run of painted values."""
    out, start = [], None
    for i, v in enumerate(list(values) + [0]):
        if v > 0 and start is None:
            start = i
        elif v == 0 and start is not None:
            seg = values[start:i]
            out.append((start, i - start, sum(1 for s in seg if s < 250)))
            start = None
    return out


# Where each preset's straight sides are read: (name, axis, edge, along), edge and along as
# fractions of the box (x across a vertical side, y across a horizontal one).
SIDES = {
    "rect": [("left", "x", 0, 0.5), ("right", "x", 1, 0.5), ("top", "y", 0, 0.5), ("bottom", "y", 1, 0.5)],
    "roundRect": [("left", "x", 0, 0.5), ("right", "x", 1, 0.5), ("top", "y", 0, 0.5), ("bottom", "y", 1, 0.5)],
    "bentConnector3": [("first", "y", 0, 0.25), ("middle", "x", 0.5, 0.5), ("last", "y", 1, 0.75)],
    "bentConnector2": [("first", "y", 0, 0.5), ("last", "x", 1, 0.5)],
    "bent3-flipH": [("first", "y", 0, 0.75), ("middle", "x", 0.5, 0.5), ("last", "y", 1, 0.25)],
    "bent3-flipV": [("first", "y", 1, 0.25), ("middle", "x", 0.5, 0.5), ("last", "y", 0, 0.75)],
    "rtTriangle": [("left", "x", 0, 0.75), ("bottom", "y", 1, 0.25)],
    "homePlate": [("left", "x", 0, 0.5), ("top", "y", 0, 0.25), ("bottom", "y", 1, 0.25)],
    "snip1Rect": [("left", "x", 0, 0.5), ("right", "x", 1, 0.75), ("top", "y", 0, 0.25), ("bottom", "y", 1, 0.5)],
    "flowChartProcess": [("left", "x", 0, 0.5), ("right", "x", 1, 0.5), ("top", "y", 0, 0.5), ("bottom", "y", 1, 0.5)],
    "triangle": [("bottom", "y", 1, 0.5)],
    "parallelogram": [("top", "y", 0, 0.5), ("bottom", "y", 1, 0.5)],
}
CONNECTORS = ("bentConnector3", "bentConnector2", "bent3-flipH", "bent3-flipV")
PRESET_OF = {"pic": "rect", "blip-rect": "rect", "inset": "rect", "pic-roundRect": "roundRect",
             "sp-bentConnector3": "bentConnector3", "open-path": "bentConnector3"}


def read_slide(im, boxes, slide):
    px, size = im.load(), im.size
    k = Fraction(size[0], SLIDE_W)
    out = []
    for b in boxes:
        if b["slide"] != slide:
            continue
        x, y, w, h = exact(b["x"]), exact(b["y"]), exact(b["w"]), exact(b["h"])
        width = exact(b["line"])
        kind = b["kind"]
        r = {key: b[key] for key in ("kind", "row", "phase", "line", "dash") if key in b}
        preset = PRESET_OF.get(kind, kind)
        if preset in SIDES:
            sides = {}
            for name, axis, edge, along in SIDES[preset]:
                if axis == "x":
                    e, a = x + w * edge, math.floor((y + h * Fraction(along)) * k)
                else:
                    e, a = y + h * edge, math.floor((x + w * Fraction(along)) * k)
                n = max(1, round(width * k))
                low = edge == 0
                if kind == "pic":
                    model = picture_centre(e * k, width * k, low)
                elif kind == "inset":
                    model = inset_centre(e * k, n, low)
                elif kind in CONNECTORS:
                    shift = crisp_centre((x if axis == "x" else y) * k, n) - (x if axis == "x" else y) * k
                    model = e * k + shift
                else:
                    model = None
                sides[name] = band(px, size, e, width, k, a, axis, model)
            r["sides"] = sides
        if kind == "dashed":
            # The top side: the band's rows, and the runs along its first painted row.
            col = math.floor((x + w / 2) * k)
            top = band(px, size, y, width, k, col, "y")
            row = top["start"] if top["start"] is not None else math.floor(y * k)
            lo, hi = math.floor((x - width) * k) - 2, math.ceil((x + w + width) * k) + 3
            values = [cover(px, i, row) for i in range(lo, hi)]
            r["top_runs"] = [(lo + s - round(float(x * k), 3), n, p) for s, n, p in runs(values)]
            # The band's width across a dash: the column through the longest run's middle.
            longest = max(runs(values), key=lambda t: t[1], default=None)
            if longest:
                c = lo + longest[0] + longest[1] // 2
                r["dash_band"] = band(px, size, y, width, k, c, "y")
        if kind in ("circle-roundRect", "ellipse"):
            cx, cy = (x + w / 2) * k, (y + h / 2) * k
            reach = width * k + 2
            r["ink"] = {
                "left": ink(px, size, x * k, reach, math.floor(cy), "x"),
                "right": ink(px, size, (x + w) * k, reach, math.floor(cy), "x"),
                "top": ink(px, size, y * k, reach, math.floor(cx), "y"),
                "bottom": ink(px, size, (y + h) * k, reach, math.floor(cx), "y"),
            }
            r["device_width"] = round(float(width * k), 3)
            r["width_read"] = round(sum(v[0] for v in r["ink"].values()) / 4, 3)
        if kind in ("rtTriangle", "triangle"):
            # A slanted side, crossed by the middle row: the right triangle's hypotenuse from the
            # top-left to the bottom-right corner, the triangle's right side from its apex.
            row = math.floor((y + h / 2) * k)
            if kind == "rtTriangle":
                cx, theta = (x + w / 2) * k, math.atan2(float(h), float(w))
            else:
                cx, theta = (x + w * Fraction(3, 4)) * k, math.atan2(float(h), float(w / 2))
            across = ink(px, size, float(cx), float(width * k) * 2 + 2, row, "x")
            r["device_width"] = round(float(width * k), 3)
            r["width_read"] = round(across[0] * math.sin(theta), 3)
        if kind == "diagonal":
            # A straight connector from the box's top-left to its bottom-right corner: where its
            # ink lies across the middle row, against the line where the deck states it and the
            # line moved by the connector rule.
            row = math.floor((y + h / 2) * k)
            n = max(1, round(width * k))
            x0, y0 = x * k, y * k
            sx, sy = crisp_centre(x0, n) - x0, crisp_centre(y0, n) - y0
            yr = row + Fraction(1, 2)
            stated = x0 + (yr - y0) * w / h
            moved = x0 + sx + (yr - y0 - sy) * w / h
            lo, values = values_across(px, size, float(stated), float(width * k) * 2 + 2, row, "x")
            total = sum(values)
            centroid = sum((lo + i + 0.5) * v for i, v in enumerate(values)) / total if total else None
            r["centroid_off_stated"] = round(centroid - float(stated), 3) if centroid else None
            r["centroid_off_moved"] = round(centroid - float(moved), 3) if centroid else None
        if kind == "rect-30":
            # The centre row crosses the two sides turned 30 degrees from upright, each slanted at
            # 60 degrees to the row: the ink along the row is the width over sin 60.
            cx, cy = (x + w / 2) * k, (y + h / 2) * k
            off = float(w / 2 * k) / math.cos(math.radians(30))
            reach = float(width * k) * 1.2 + 2
            left = ink(px, size, float(cx) - off, reach, math.floor(cy), "x")
            right = ink(px, size, float(cx) + off, reach, math.floor(cy), "x")
            s = math.sin(math.radians(60))
            r["ink"] = {"left": left, "right": right}
            r["device_width"] = round(float(width * k), 3)
            r["width_read"] = round((left[0] + right[0]) / 2 * s, 3)
        pad = float(width * k) + 3
        r["partly_total"] = partly_in(px, size, (x, y, x + w, y + h), k, pad)
        out.append(r)
    return out


def summary(rows):
    out = {}
    for r in rows:
        key = f'{r["kind"]} {r.get("dash", "")} line {round(float(r["line"]) * 330 / 96, 3)} dpx'.replace("  ", " ")
        out.setdefault(key, []).append(r)
    result = {}
    for key, rs in out.items():
        s = {"shapes": len(rs), "partly_total": sum(r["partly_total"] for r in rs)}
        bands = [(r["phase"], name, b) for r in rs for name, b in r.get("sides", {}).items()]
        if bands:
            s["bands"] = len(bands)
            s["crisp_rule"] = sum(1 for _, _, b in bands if b["width_rule"] and b["start_rule"] and not b["partly"])
            s["with_partial_pixels"] = sum(1 for _, _, b in bands if b["partly"])
            s["n_read"] = sorted({b["n"] for _, _, b in bands})
            if any("model_rule" in b for _, _, b in bands):
                s["model_rule"] = sum(1 for _, _, b in bands if b.get("model_rule"))
            bad = [(p, name, b["n"], b["partly"], b["start"], b["centre"]) for p, name, b in bands
                   if not (b["width_rule"] and b["start_rule"] and not b["partly"])]
            if bad:
                s["not_the_rule"] = bad[:10]
            by_side = {}
            for _, name, b in bands:
                t = by_side.setdefault(name, [0, 0])
                t[0] += 1
                t[1] += int(b["width_rule"] and b["start_rule"] and not b["partly"])
            s["crisp_by_side"] = by_side
        if any("width_read" in r for r in rs):
            reads = [r["width_read"] for r in rs]
            s["device_width"] = rs[0]["device_width"]
            s["width_read"] = [min(reads), round(sum(reads) / len(reads), 3), max(reads)]
        if any("centroid_off_moved" in r for r in rs):
            offs = [(r["centroid_off_stated"], r["centroid_off_moved"]) for r in rs]
            s["off_stated"] = [min(o[0] for o in offs), max(o[0] for o in offs)]
            s["off_moved"] = [min(o[1] for o in offs), max(o[1] for o in offs)]
        if any("top_runs" in r for r in rs):
            inner = [n for r in rs for (_, n, _) in r["top_runs"][1:-1]]
            gaps = []
            for r in rs:
                tr = r["top_runs"]
                gaps += [round(tr[i + 1][0] - tr[i][0] - tr[i][1], 3) for i in range(1, len(tr) - 2)]
            s["dash_runs"] = sorted(set(inner))
            s["dash_gaps"] = sorted(set(gaps))
            s["dash_partly"] = sum(p for r in rs for (_, _, p) in r["top_runs"][1:-1])
            s["dash_band_n"] = sorted({r["dash_band"]["n"] for r in rs if "dash_band" in r})
            s["dash_band_partly"] = sum(r["dash_band"]["partly"] for r in rs if "dash_band" in r)
        result[key] = s
    return result


def main(boxes_path, pictures, readings):
    boxes = json.load(open(boxes_path))
    slides = sorted({b["slide"] for b in boxes})
    result = {}
    for slide in slides:
        im = open_rgb(os.path.join(pictures, f"group-{slide}.png"))
        rows = read_slide(im, boxes, slide)
        result[f"slide-{slide}"] = {"scale": im.size[0] / SLIDE_W, "summary": summary(rows)}
    with open(readings, "w") as f:
        json.dump(result, f, indent=1)
        f.write("\n")
    for key, v in result.items():
        for kind, s in v["summary"].items():
            print(key, kind, {a: b for a, b in s.items() if a not in ("not_the_rule",)})


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3])
