"""Reads the outline-kind probe into kinds-readings.json.

Usage: python3 -I read_kinds.py <out dir> <kinds-readings.json>

<out dir> holds kinds.json, kinds.pdf, kinds-png/ (PowerPoint's pictures: group-1.png and
group-2.png of the grouped slides, <slide>-<shape name>.png of each shape of slides 3 and 4 alone)
and kinds-screen-3.png (PowerPoint's window showing slide 3 at 100 %).

A band is the run of pixels a line paints across its centre, read on the line through the
shape's middle: its pixels (`n`), how many are painted partly, and whether it is the crisp outline
rule's, `n = max(1, round(device width))` pixels starting at `floor(centre + 0.5) - floor(n / 2)`,
the centre computed exactly from the EMU the deck states. The same bands are read from the PDF
rasterized at the pictures' 330 dpi.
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


def exact(px):
    return Fraction(round(px * EMU_PER_PX), EMU_PER_PX)


def cover(px, x, y):
    r, g, b = px[x, y][:3]
    return 255 - min(r, g, b)


def band(px, size, centre, width, k, along, axis):
    """The band a line at `centre` (slide px) paints, read across it at `along` (device px)."""
    c = centre * k
    lo = max(0, math.floor(c - width * k) - 3)
    hi = min(size[0 if axis == "x" else 1], math.floor(c + width * k) + 4)
    values = [cover(px, i, along) if axis == "x" else cover(px, along, i) for i in range(lo, hi)]
    painted = [lo + i for i, v in enumerate(values) if v > 0]
    n = len(painted)
    expected_n = max(1, round(float(width * k)))
    return {
        "centre": round(float(c), 3), "device_width": round(float(width * k), 3), "n": n,
        "partly": sum(1 for v in values if 0 < v < 250),
        "start": painted[0] if painted else None,
        "contiguous": bool(painted) and painted[-1] - painted[0] + 1 == n,
        "width_rule": n == expected_n,
        "start_rule": bool(painted) and painted[0] == math.floor(c + Fraction(1, 2)) - n // 2,
    }


def partly_in(px, size, box, k, pad):
    x0, y0, x1, y1 = box
    a, b = max(0, math.floor(x0 * k - pad)), min(size[0], math.ceil(x1 * k + pad))
    c, d = max(0, math.floor(y0 * k - pad)), min(size[1], math.ceil(y1 * k + pad))
    return sum(1 for x in range(a, b) for y in range(c, d) if 0 < cover(px, x, y) < 250)


def read_grouped(im, boxes, slide):
    px, size = im.load(), im.size
    k = Fraction(size[0], SLIDE_W)
    out = []
    for b in boxes:
        if b["slide"] != slide:
            continue
        x, y, w, h = exact(b["x"]), exact(b["y"]), exact(b["w"]), exact(b["h"])
        width = exact(b["line"]) if "line" in b else None
        r = {key: b[key] for key in ("kind", "row", "phase", "rot", "pen", "line") if key in b}
        if b["kind"] in ("rect", "roundRect"):
            cx, cy = x + w / 2, y + h / 2
            vw, vh = (h, w) if b["rot"] == 90 else (w, h)
            box = (cx - vw / 2, cy - vh / 2, cx + vw / 2, cy + vh / 2)
            if b["rot"] in (0, 90, 180):
                row, col = math.floor(cy * k), math.floor(cx * k)
                r["sides"] = {
                    "left": band(px, size, box[0], width, k, row, "x"),
                    "right": band(px, size, box[2], width, k, row, "x"),
                    "top": band(px, size, box[1], width, k, col, "y"),
                    "bottom": band(px, size, box[3], width, k, col, "y"),
                }
            r["partly_total"] = partly_in(px, size, box, k, float(width * k) + 3)
        elif b["kind"] == "hline":
            r["sides"] = {"line": band(px, size, y, width, k, math.floor((x + 20) * k), "y")}
            r["partly_total"] = partly_in(px, size, (x, y, x + w, y), k, float(width * k) + 3)
        elif b["kind"] == "vline":
            r["sides"] = {"line": band(px, size, x, width, k, math.floor((y + 20) * k), "x")}
            r["partly_total"] = partly_in(px, size, (x, y, x, y + h), k, float(width * k) + 3)
        elif b["kind"] == "diagonal":
            r["partly_total"] = partly_in(px, size, (x, y, x + w, y + h), k, float(width * k) + 3)
        elif b["kind"] == "metafile":
            # The run across each line, without assuming where in the metafile's pixel the line lies.
            hb = band(px, size, y + 20, Fraction(1, 4), k, math.floor((x + 12) * k), "y")
            vb = band(px, size, x + 20, Fraction(1, 4), k, math.floor((y + 12) * k), "x")
            for name, bd, origin in (("horizontal", hb, y), ("vertical", vb, x)):
                for key in ("width_rule", "start_rule", "device_width"):
                    bd.pop(key)
                bd["start_in_slide_px"] = round((bd["start"] or 0) / float(k) - float(origin), 3)
            r["sides"] = {"horizontal": hb, "vertical": vb}
            r["partly_total"] = partly_in(px, size, (x, y, x + w, y + h), k, 3)
        out.append(r)
    return out


def summary(rows):
    sides = [s for r in rows for s in r.get("sides", {}).values() if "width_rule" in s]
    return {
        "bands": len(sides),
        "with_partial_pixels": sum(1 for s in sides if s["partly"]),
        "width_rule": sum(s["width_rule"] for s in sides),
        "start_rule": sum(s["start_rule"] for s in sides),
    }


def by_kind(rows):
    kinds = {}
    for r in rows:
        key = f'{r["kind"]} rot {r["rot"]}' if "rot" in r else (
            f'{r["kind"]} pen {r["pen"]}' if "pen" in r else r["kind"])
        kinds.setdefault(key, []).append(r)
    out = {}
    for key, rs in kinds.items():
        out[key] = {**summary(rs), "shapes": len(rs), "partly_total": sum(r["partly_total"] for r in rs)}
        bad = [(r.get("line"), r["phase"], name, s["n"], s["device_width"], s["start"], s["centre"])
               for r in rs for name, s in r.get("sides", {}).items()
               if "width_rule" in s and not (s["width_rule"] and s["start_rule"] and not s["partly"])]
        if bad:
            out[key]["not_the_rule"] = bad[:12]
        if key.startswith("metafile"):
            out[key]["bands"] = sorted({(name, s["n"], s["partly"], s["start_in_slide_px"])
                                        for r in rs for name, s in r["sides"].items()})
    return out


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


def alone(path, b):
    """A shape's picture saved alone: its size, its scale against the shape, and its edges, read
    along the row and the column a quarter in (clear of a 2 by 2 table's inner rules)."""
    im = Image.open(path).convert("RGBA")
    px = im.load()
    w, h = im.size

    def ink(x, y):
        return round(px[x, y][3] * (255 - min(px[x, y][:3])) / 255)

    row = [ink(x, h // 4) for x in range(w)]
    col = [ink(w // 4, y) for y in range(h)]
    return {
        "size": [w, h], "scale": round(w / b["w"], 4) if b["w"] else None,
        "row_runs": runs(row), "column_runs": runs(col),
        "row_ends": ends(row), "column_ends": ends(col),
        "edge_values": sorted({v for v in row + col if 0 < v < 255}),
    }


def ends(values):
    """The first and last painted pixel of a line of values, each with its value, and the line's
    length: where a picture puts a shape's edges and how much of each edge pixel it covers."""
    painted = [i for i, v in enumerate(values) if v > 0]
    if not painted:
        return None
    return {"first": [painted[0], values[painted[0]]], "last": [painted[-1], values[painted[-1]]],
            "length": len(values), "ink": round(sum(values) / 255, 3)}


def resampled(reading, b):
    """Whether a filled shape's picture alone is its crisp drawing on the slide's 330 dpi grid moved
    into a picture whose origin is the whole point at or before the shape's left and top edge: each
    edge pixel's
    value predicted from that model against the value read, for the row and the column."""
    k = Fraction(330, 96)
    out = {}
    for axis, start, size, key in (("x", b["x"], b["w"], "row_ends"), ("y", b["y"], b["h"], "column_ends")):
        a, e = exact(start) * k, (exact(start) + exact(size)) * k
        # A point is 4/3 px.
        origin = math.floor(exact(start) * Fraction(3, 4)) * Fraction(4, 3) * k
        left, right = math.floor(a + Fraction(1, 2)) - origin, math.floor(e + Fraction(1, 2)) - origin
        first = [math.floor(left), round(255 * (1 - (left - math.floor(left))))]
        last = [math.floor(right), round(255 * (right - math.floor(right)))]
        if last[1] == 0:
            last = [last[0] - 1, 255]
        if first[1] == 0:
            first = [first[0] + 1, 255]
        read = reading[key]
        length = read["length"]
        clipped = last[0] >= length
        out[axis] = {"predicted": [first, last], "read": [read["first"], read["last"]], "clipped": clipped,
                     "agrees": abs(first[0] - read["first"][0]) == 0 and abs(first[1] - read["first"][1]) <= 3
                     and (clipped or (last[0] == read["last"][0] and abs(last[1] - read["last"][1]) <= 3))}
    return out


def window_frame(im):
    """The slide's origin and scale in the window capture: the white run across the middle of the
    slide pane, from its left edge (the slide is 960 px wide, its left part shown)."""
    px = im.load()
    w, h = im.size
    best, start = (0, 0, 0), None
    for y in range(h // 4, 3 * h // 4, max(1, h // 40)):
        start = None
        for x in range(w + 1):
            white = x < w and px[x, y][:3] == (255, 255, 255)
            if white and start is None:
                start = x
            elif not white and start is not None:
                if x - start > best[1] - best[0]:
                    best = (start, x, y)
                start = None
    return best


def read_window(path, boxes):
    im = Image.open(path).convert("RGB")
    px, size = im.load(), im.size
    x0, x1, _ = window_frame(im)
    k = Fraction(x1 - x0, SLIDE_W).limit_denominator(100)
    # The slide's top and bottom: the white run down a column inside its left margin.
    col = x0 + 2
    best, start = (0, 0), None
    for y in range(size[1] + 1):
        white = y < size[1] and px[col, y][:3] == (255, 255, 255)
        if white and start is None:
            start = y
        elif not white and start is not None:
            if y - start > best[1] - best[0]:
                best = (start, y)
            start = None
    y0 = best[0]
    out = {"frame": [x0, y0, x1 - x0, best[1] - best[0]], "scale": float(k), "shapes": []}
    for b in boxes:
        if b["slide"] != 3:
            continue
        x, top = exact(b["x"]), exact(b["y"])
        row = y0 + math.floor((top + 20) * k)
        lo, hi = x0 + math.floor((x - 4) * k), x0 + math.ceil((x + 84) * k)
        values = [cover(px, i, row) for i in range(lo, min(hi, size[0]))]
        out["shapes"].append({
            "kind": b["kind"], "line": round(b["line"], 4), "phase": b["phase"],
            "device_width": round(float(exact(b["line"]) * k), 3),
            # (start from the slide's left edge in device px, pixels, pixels painted partly, darkest)
            "bands": [(lo + s - x0, n, p, max(values[s:s + n])) for s, n, p in runs(values)],
        })
    return out


def read_pdf(pdf, boxes, dpi):
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["pdftocairo", "-r", str(dpi), "-png", "-f", "1", "-l", "2", pdf,
                        os.path.join(tmp, "p")], check=True)
        out = {}
        for slide in (1, 2):
            name = next(f for f in sorted(os.listdir(tmp)) if f.endswith(f"-{slide}.png"))
            im = Image.open(os.path.join(tmp, name)).convert("RGB")
            out[f"slide-{slide}"] = by_kind(read_grouped(im, boxes, slide))
    return out


def main(out, readings):
    boxes = json.load(open(os.path.join(out, "kinds.json")))
    result = {}
    for slide in (1, 2):
        im = Image.open(os.path.join(out, "kinds-png", f"group-{slide}.png")).convert("RGB")
        result[f"picture-{slide}"] = {"scale": im.size[0] / SLIDE_W,
                                      **by_kind(read_grouped(im, boxes, slide))}
    result["pdf-330dpi"] = read_pdf(os.path.join(out, "kinds.pdf"), boxes, 330)
    pictures = os.path.join(out, "kinds-png")
    result["alone"] = {}
    for b in boxes:
        if b["slide"] in (3, 4) and "name" in b:
            path = os.path.join(pictures, f'{b["slide"]}-{b["name"]}.png')
            key = f'{b["slide"]}-{b["name"]} {b["kind"]}'
            result["alone"][key] = alone(path, b) if os.path.exists(path) else "not saved"
            if b["kind"] in ("single-fill", "single-group") and os.path.exists(path):
                result["alone"][key]["resampled_model"] = resampled(result["alone"][key], b)
    screen = os.path.join(out, "kinds-screen-3.png")
    if os.path.exists(screen):
        result["window-3"] = read_window(screen, boxes)
    with open(readings, "w") as f:
        json.dump(result, f, indent=1)
        f.write("\n")
    for key in ("picture-1", "picture-2"):
        for kind, v in result[key].items():
            if isinstance(v, dict):
                print(key, kind, {x: y for x, y in v.items() if x not in ("not_the_rule",)})


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
