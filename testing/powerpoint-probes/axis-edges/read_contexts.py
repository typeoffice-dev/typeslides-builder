"""Reads the outline-context probe into contexts-readings.json.

Usage: python3 -I read_contexts.py <contexts.json> <pictures dir> <readings.json>

<pictures dir> holds group-<slide>.png, PowerPoint's picture of shape 1 of each slide at 330 dpi
(or TypeSlides's render of the slide at `--scale 3.4375`, read the same way): the slide-sized
chart (1), the slide-sized group of the same shapes on the slide (2), the diagram's frame (3) and
the slide-sized group of the diagram's shapes on the slide (4).

For every copy of a row it reads, in each picture it is in:
- a line (a straight or flat curved connector): along the middle half of its length, each
  column (row, for a steep line) across it gives its ink, the coverage summed, and the centre of
  that ink; the centres are compared with the line's stated centre and with where the connector
  rule moves it (`crisp_centre(x0) - x0`, `crisp_centre(y0) - y0`, x0 y0 the box's top-left
  corner, `crisp_centre(c) = floor(c + 0.5) - floor(n / 2) + n / 2`, n the rounded width), and
  the ink turned across the stroke is its width;
- an ellipse: the ink across its left side along its middle row;
- a rectangle and a right arrow: the band across the top side (the arrow's shaft) along a
  column, its pixels, how many are painted partly, and its ink;
- every shape of slides 1 and 2: the pixels that differ between the chart's picture and the
  slide's, the same places on both, over the box grown by 8 device pixels.
The diagram's arrows are read in its picture and in the slide's picture of its shapes: the
shaft's edges and height (`diagram`).
"""

import json
import math
import sys

from PIL import Image

K = 330 / 96


def cover(px, x, y):
    r, g, b = px[x, y][:3]
    return 255 - min(r, g, b)


def crisp_centre(c, n):
    return math.floor(c + 0.5) - n // 2 + n / 2


def line_reading(px, size, e):
    """Ink and centres across a straight or flat line, in device pixels."""
    n = max(1, round(e["line"] / 9525 * K))
    x0, y0, w, h = e["x"] * K, e["y"] * K, e["w"] * K, e["h"] * K
    steep = h > w
    shift = (crisp_centre(x0, n) - x0, crisp_centre(y0, n) - y0)
    reach = n + 6
    centres, inks = [], []
    stated_off, moved_off = [], []
    length = h if steep else w
    for i in range(int(length * 0.25), int(length * 0.75)):
        along = (y0 if steep else x0) + i + 0.5
        t = (along - (y0 if steep else x0)) / length
        stated = (x0 + t * w) if steep else (y0 + t * h)
        lo, hi = math.floor(stated - reach), math.ceil(stated + reach)
        vals = [(j, cover(px, int(along), j) if not steep else cover(px, j, int(along)))
                for j in range(max(0, lo), min(size[1] if not steep else size[0], hi))]
        total = sum(v for _, v in vals)
        if total < 255 * 0.5:
            continue  # a dash's gap
        centre = sum((j + 0.5) * v for j, v in vals) / total
        # The connector rule moves the line whole: across a flat line by the y shift, across a
        # steep one by the x shift; the shift along it moves the stated centre by slope times it.
        if steep:
            moved = x0 + shift[0] + ((along - shift[1] - y0) / length) * w
        else:
            moved = y0 + shift[1] + ((along - shift[0] - x0) / length) * h
        centres.append(centre)
        inks.append(total / 255)
        stated_off.append(centre - stated)
        moved_off.append(centre - moved)
    if not centres:
        return {"n": n, "columns": 0}
    cos = math.cos(math.atan2(min(w, h), max(w, h)))
    mean = lambda v: sum(v) / len(v)
    return {
        "n": n, "device_width": round(e["line"] / 9525 * K, 3), "columns": len(centres),
        "width": round(mean(inks) * cos, 3),
        "stated_mean": round(mean(stated_off), 3), "stated_abs": round(mean([abs(v) for v in stated_off]), 3),
        "moved_mean": round(mean(moved_off), 3), "moved_abs": round(mean([abs(v) for v in moved_off]), 3),
        "shift": [round(shift[0], 3), round(shift[1], 3)],
    }


def ink_across(px, x_lo, x_hi, y):
    vals = [cover(px, x, y) for x in range(max(0, x_lo), x_hi)]
    return round(sum(vals) / 255, 3), sum(1 for v in vals if 8 < v < 247)


def band_down(px, x, y_lo, y_hi):
    vals = [cover(px, x, y) for y in range(max(0, y_lo), y_hi)]
    painted = [i for i, v in enumerate(vals) if v > 8]
    return {"n": len(painted), "partly": sum(1 for v in vals if 8 < v < 247),
            "ink": round(sum(vals) / 255, 3),
            "start": (y_lo + painted[0]) if painted else None}


def shape_reading(px, size, e):
    x0, y0, w, h = e["x"] * K, e["y"] * K, e["w"] * K, e["h"] * K
    reach = round(e["line"] / 9525 * K) + 6
    if e["preset"] in ("straightConnector1", "curvedConnector3"):
        return line_reading(px, size, e)
    if e["preset"] == "ellipse":
        y = int(y0 + h / 2)
        ink, partly = ink_across(px, int(x0 - reach), int(x0 + reach), y)
        return {"ink": ink, "partly": partly, "device_width": round(e["line"] / 9525 * K, 3)}
    if e["preset"] == "rect":
        top = band_down(px, int(x0 + w / 2), int(y0 - reach), int(y0 + reach))
    else:  # rightArrow: the shaft's top side, a quarter of the height down
        top = band_down(px, int(x0 + w / 4), int(y0 + h / 4 - reach), int(y0 + h / 4 + reach))
    top["device_width"] = round(e["line"] / 9525 * K, 3)
    top["edge"] = round((y0 if e["preset"] == "rect" else y0 + h / 4), 3)
    return top


def differing(a, b, e):
    pad = 8
    x0, y0 = math.floor(e["x"] * K - pad), math.floor(e["y"] * K - pad)
    x1, y1 = math.ceil((e["x"] + e["w"]) * K + pad), math.ceil((e["y"] + e["h"]) * K + pad)
    pa, pb = a.load(), b.load()
    count, peak = 0, 0
    for y in range(max(0, y0), min(a.height, b.height, y1)):
        for x in range(max(0, x0), min(a.width, b.width, x1)):
            d = max(abs(u - v) for u, v in zip(pa[x, y][:3], pb[x, y][:3]))
            if d > 8:
                count += 1
            peak = max(peak, d)
    return {"differing": count, "peak": peak}


def edge(px, fixed, lo, hi, vertical):
    """Where the one step from white to the shape's colour (or back) lies in a scan of the red
    channel from `lo` to `hi`, to a fraction of a pixel."""
    vals = [(px[fixed, i] if vertical else px[i, fixed])[0] for i in range(lo, hi)]
    a, b = vals[0], vals[-1]
    if a == b:
        return None
    # The run of the colour the scan starts in, its partly painted pixel counted by its share.
    return lo + sum((v - b) / (a - b) for v in vals)


def diagram(dia, twins, at, arrows):
    """Each arrow's shaft read in both pictures: its top and bottom edges along a column a quarter
    of the way in, and its height. The diagram's picture starts where its shapes' ink starts,
    off the device grid, so the edges of one picture are a constant shift of the other's where
    both draw by one rule, and the shaft's height tells the rule apart from the shift: the crisp
    rule's height is whole pixels, a line drawn as stated is `0.5 h + w` (`w` 9.167 device
    pixels for 2 pt). A slide-sized picture (a render) lies at no offset."""
    slide_sized = dia.size == twins.size
    ox = 0 if slide_sized else math.floor(at[0] * K) - 4
    oy = 0 if slide_sized else math.floor(at[1] * K) - 4
    pd, pt = dia.load(), twins.load()
    out = {"arrows": []}
    for (x, y, w, h) in arrows:
        col = int(x + w / 4)
        top, bottom = int(y + h / 4), int(y + 3 * h / 4)
        reading = {"stated": [round(top_e, 3) for top_e in (y + h / 4 - 9.167 / 2, y + 3 * h / 4 + 9.167 / 2)]}
        for name, px, dx, dy in (("slide", pt, 0, 0), ("diagram", pd, ox, oy)):
            # The diagram's picture is searched over the few pixels its origin can be off.
            t = edge(px, col - dx, top - 12 - dy, top + 12 - dy, True)
            b = edge(px, col - dx, bottom - 12 - dy, bottom + 12 - dy, True)
            if t is None or b is None:
                reading[name] = None
                continue
            reading[name] = {"top": round(t + dy, 3), "bottom": round(b + dy, 3), "height": round(b - t, 3)}
        out["arrows"].append(reading)
    return out


def on_white(picture):
    """The picture over white: a diagram's picture is transparent outside its shapes."""
    rgba = picture.convert("RGBA")
    page = Image.new("RGBA", rgba.size, (255, 255, 255, 255))
    return Image.alpha_composite(page, rgba).convert("RGB")


def main(entries_path, pictures, readings_path):
    with open(entries_path) as f:
        spec = json.load(f)
    rows = spec["rows"]
    pics = {n: on_white(Image.open(f"{pictures}/group-{n}.png")) for n in (1, 2, 3, 4)}
    out = {"sizes": {n: list(p.size) for n, p in pics.items()}, "rows": []}
    loaded = {n: p.load() for n, p in pics.items()}
    for e in rows:
        r = {k: e[k] for k in ("slide", "kind", "phase")}
        r["reading"] = shape_reading(loaded[e["slide"]], pics[e["slide"]].size, e)
        if e["slide"] == 1:
            r["against_slide"] = differing(pics[1], pics[2], e)
        out["rows"].append(r)
    # The diagram's arrows on the slide: frame + (2322710, 1023342) and (5224859, 1023342),
    # 580429 by 696515 EMU.
    at = spec["diagram_at"]
    arrows = [((at[0] + off_x / 9525) * K, (at[1] + 1023342 / 9525) * K, 580429 / 9525 * K, 696515 / 9525 * K)
              for off_x in (2322710, 5224859)]
    out["diagram"] = diagram(pics[3], pics[4], at, arrows)
    with open(readings_path, "w") as f:
        json.dump(out, f, indent=1)
    summarize(out)


def summarize(out):
    """One line per row and slide: the mean of each reading over the ten phases."""
    groups = {}
    for r in out["rows"]:
        groups.setdefault((r["slide"], r["kind"]), []).append(r)
    for (slide, kind), rs in groups.items():
        keys = [k for k, v in rs[0]["reading"].items() if isinstance(v, (int, float)) and k not in ("edge",)]
        means = {k: round(sum(r["reading"].get(k, 0) or 0 for r in rs) / len(rs), 3) for k in keys}
        extra = ""
        if slide == 1:
            extra = " vs slide: differing " + str([r["against_slide"]["differing"] for r in rs])
        print(slide, kind, means, extra)
    print("diagram", out["diagram"])


if __name__ == "__main__":
    main(*sys.argv[1:4])
