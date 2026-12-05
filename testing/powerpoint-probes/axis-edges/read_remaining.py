"""Reads the third outline-kind probe into remaining-readings.json.

Usage: python3 -I read_remaining.py <remaining.json> <PowerPoint pictures dir> <readings.json> [<TypeSlides pictures dir>]

Each pictures dir holds group-<slide>.png at 330 dpi (PowerPoint's `save as picture` of the
slide-sized group, or TypeSlides's slides at `--scale 3.4375`). Across each straight side named
in SIDES the band is read as read_outlines.py reads it: its pixels, how many are painted partly,
and its edges to a fraction of a pixel, given against the side's line where the deck states it
(`edges_off`, device px). A dashed rectangle is read on all four sides: the runs of painted
pixels along the band's first row or column, from the corner each side starts at. With
TypeSlides's pictures beside PowerPoint's, every band is compared (`same_band`: the same pixels
and edges within a fiftieth of a pixel) and every shape's surroundings are counted for pixels
whose coverage differs by more than 8 (`differing`).
"""

import json
import math
import os
import sys
from fractions import Fraction

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from pixels import open_rgb  # noqa: E402
from read_outlines import (  # noqa: E402
    SLIDE_W, band, cover, crisp_centre, exact, inset_centre, picture_centre, runs,
)

CUBE_D, BEVEL_D = Fraction(10), Fraction(5)


def sides_of(kind, w, h):
    """(name, axis, edge, along) of the straight sides read, edge and along in slide px from the
    box's corner (x across a vertical side, y across a horizontal one)."""
    if kind in ("rightArrow-open", "rightArrow-filled", "shaft-closed"):
        out = [("shaft-top", "y", h / 4, w * Fraction(3, 10)), ("shaft-bottom", "y", h * 3 / 4, w * Fraction(3, 10))]
        if kind != "shaft-closed":
            out.append(("head-back", "x", w - min(w, h) / 2, h / 10))
        return out + [("back", "x", Fraction(0), h / 2)]
    if kind == "leftArrow-open":
        return [("shaft-top", "y", h / 4, w * Fraction(7, 10)), ("shaft-bottom", "y", h * 3 / 4, w * Fraction(7, 10))]
    if kind == "shaft-path":
        return [("shaft-top", "y", h / 4, w * Fraction(3, 10))]
    if kind == "upArrow-open":
        return [("shaft-left", "x", w / 4, h * Fraction(8, 10)), ("shaft-right", "x", w * 3 / 4, h * Fraction(8, 10)),
                ("bottom", "y", h, w / 2)]
    if kind == "cube":
        return [("outer-top", "y", Fraction(0), w * Fraction(6, 10)), ("front-top", "y", CUBE_D, w * Fraction(4, 10)),
                ("left", "x", Fraction(0), h * Fraction(6, 10)), ("front-right", "x", w - CUBE_D, h * Fraction(6, 10)),
                ("outer-right", "x", w, h * Fraction(4, 10)), ("bottom", "y", h, w * Fraction(4, 10))]
    if kind == "bevel":
        return [("left", "x", Fraction(0), h / 2), ("inner-left", "x", BEVEL_D, h / 2),
                ("inner-right", "x", w - BEVEL_D, h / 2), ("inner-top", "y", BEVEL_D, w / 2),
                ("inner-bottom", "y", h - BEVEL_D, w / 2), ("top", "y", Fraction(0), w / 2)]
    if kind == "foldedCorner":
        return [("left", "x", Fraction(0), h / 2), ("top", "y", Fraction(0), w / 2),
                ("right", "x", w, h * Fraction(3, 10)), ("bottom", "y", h, w * Fraction(3, 10))]
    if kind == "can":
        return [("left", "x", Fraction(0), h * Fraction(6, 10)), ("right", "x", w, h * Fraction(6, 10))]
    if kind.startswith("straight") and "rot" not in kind or kind == "curved-flat":
        return [("line", "y", Fraction(0), w * Fraction(3, 10))]
    if kind == "bent3-tail":
        return [("first", "y", Fraction(0), w / 4), ("middle", "x", w / 2, h / 2)]
    if kind.startswith(("inset", "centre")) or kind == "pic" or kind == "pic-roundRect":
        return [("left", "x", Fraction(0), h / 2), ("right", "x", w, h / 2), ("top", "y", Fraction(0), w / 2),
                ("bottom", "y", h, w / 2)]
    if kind == "pic-ellipse":
        return [("left", "x", Fraction(0), h / 2), ("top", "y", Fraction(0), w / 2)]
    if kind == "pic-triangle":
        return [("bottom", "y", h, w / 2)]
    if kind.startswith("open-path"):
        return [("first", "y", Fraction(0), w / 4), ("middle", "x", w / 2, h / 2), ("last", "y", h, w * 3 / 4)]
    return []


def model_of(kind, axis, e, width, k, box):
    """The centre (device px) a rule T12c read places the band on, or None."""
    n = max(1, round(width * k))
    x, y, w, h = box
    low = e in (x, y)
    if kind == "pic" or kind.startswith("pic-"):
        return picture_centre(e * k, width * k, low)
    if kind in ("inset-flat", "inset-3d", "inset-dbl", "inset-thickThin"):
        return inset_centre(e * k, n, low)
    if kind.startswith(("straight", "bent3", "curved")):
        c = (x if axis == "x" else y) * k
        return e * k + crisp_centre(c, n) - c
    return None


def dash_runs(px, size, x, y, w, h, width, k):
    """Each side's runs (offset from the side's starting corner, length, partly painted), read along
    the band's first painted row or column."""
    out = {}
    for name, axis, edge, start, end, rev in (
        ("top", "y", y, x, x + w, False), ("bottom", "y", y + h, x, x + w, False),
        ("left", "x", x, y, y + h, True), ("right", "x", x + w, y, y + h, False),
    ):
        b = band(px, size, edge, width, k, math.floor((start + (end - start) / 2) * k), axis)
        line_at = b["start"] if b["start"] is not None else math.floor(edge * k)
        lo, hi = math.floor((start - width) * k) - 2, math.ceil((end + width) * k) + 3
        values = [cover(px, i, line_at) if axis == "y" else cover(px, line_at, i) for i in range(lo, hi)]
        origin = float(start * k)
        rs = [(round(lo + s - origin, 2), n, p) for s, n, p in runs(values)]
        out[name] = rs if not rev else [(round(float((end - start) * k) - o - n, 2), n, p) for o, n, p in rs][::-1]
    return out


def differing(pa, pb, size, box, k, pad):
    x0, y0, x1, y1 = box
    a, b = max(0, math.floor(x0 * k - pad)), min(size[0], math.ceil(x1 * k + pad))
    c, d = max(0, math.floor(y0 * k - pad)), min(size[1], math.ceil(y1 * k + pad))
    return sum(1 for i in range(a, b) for j in range(c, d) if abs(cover(pa, i, j) - cover(pb, i, j)) > 8)


def read_slide(pictures, boxes, slide):
    ims = [open_rgb(os.path.join(d, f"group-{slide}.png")) for d in pictures]
    size = ims[0].size
    k = Fraction(size[0], SLIDE_W)
    out = []
    for b in boxes:
        if b["slide"] != slide:
            continue
        x, y, w, h = exact(b["x"]), exact(b["y"]), exact(b["w"]), exact(b["h"])
        width, kind = exact(b["line"]), b["kind"]
        r = {key: b[key] for key in ("kind", "row", "phase", "line", "dash", "rot") if key in b}
        r["reads"] = []
        for im in ims:
            px = im.load()
            sides = {}
            for name, axis, off, along in sides_of(kind, w, h):
                e = (x if axis == "x" else y) + off
                a = math.floor(((y if axis == "x" else x) + along) * k)
                model = model_of(kind, axis, e, width, k, (x, y, w, h))
                s = band(px, size, e, width, k, a, axis, model)
                if "edges" in s:
                    s["edges_off"] = [round(v - float(e * k), 3) for v in s["edges"]]
                sides[name] = s
            read = {"sides": sides}
            if kind == "dashed":
                read["dash_runs"] = dash_runs(px, size, x, y, w, h, width, k)
            r["reads"].append(read)
        if len(ims) == 2:
            pp, cli = r["reads"]
            r["same_band"] = {
                name: s["n"] == cli["sides"][name]["n"] and "edges" in s and "edges" in cli["sides"][name]
                and all(abs(p - q) < 0.02 for p, q in zip(s["edges"], cli["sides"][name]["edges"]))
                for name, s in pp["sides"].items()
            }
            pad = float(width * k) * 2 + 4
            r["differing"] = differing(ims[0].load(), ims[1].load(), size, (x, y, x + w, y + h), k, pad)
        out.append(r)
    return out


def summary(rows, both):
    groups = {}
    for r in rows:
        key = f'{r["kind"]} {r.get("dash", "")} line {round(float(r["line"]) * 330 / 96, 3)} dpx'.replace("  ", " ")
        groups.setdefault(key, []).append(r)
    result = {}
    for key, rs in groups.items():
        s = {"shapes": len(rs)}
        names = list(rs[0]["reads"][0]["sides"])
        for i, who in enumerate(["powerpoint", "typeslides"][: len(rs[0]["reads"])]):
            per = {}
            for name in names:
                bands = [r["reads"][i]["sides"][name] for r in rs]
                per[name] = {
                    "n": sorted({bd["n"] for bd in bands}),
                    "partly": sorted({bd["partly"] for bd in bands}),
                    "edges_off": [bd.get("edges_off") for bd in bands],
                }
                if any("model_rule" in bd for bd in bands):
                    per[name]["model_rule"] = sum(1 for bd in bands if bd.get("model_rule"))
            s[who] = per
            if "dash_runs" in rs[0]["reads"][i]:
                s[f"{who}_dash_runs"] = [r["reads"][i]["dash_runs"] for r in rs[:3]]
        if both:
            s["same_band"] = {name: sum(1 for r in rs if r["same_band"][name]) for name in names}
            s["differing"] = sum(r["differing"] for r in rs)
        result[key] = s
    return result


def main(boxes_path, pictures, readings):
    boxes = json.load(open(boxes_path))
    result = {}
    for slide in sorted({b["slide"] for b in boxes}):
        rows = read_slide(pictures, boxes, slide)
        result[f"slide-{slide}"] = summary(rows, len(pictures) == 2)
    with open(readings, "w") as f:
        json.dump(result, f, indent=1)
        f.write("\n")
    for slide, kinds in result.items():
        for key, s in kinds.items():
            line = f"{slide} {key}"
            if "same_band" in s:
                line += f' same {s["same_band"]} differing {s["differing"]}'
            print(line)


if __name__ == "__main__":
    main(sys.argv[1], [sys.argv[2]] + sys.argv[4:5], sys.argv[3])
