"""Reads what PowerPoint drew for each case of make_decks.py into readings.json, from each page's
96 dpi PNG.

- A pattern-filled text box: the phase of the `lgCheck` tile (a cell of 4/3 px, a tile of 32/3
  px) that best explains its red and blue ink, and the share of ink it explains.
- A picture-filled text box: the box the coded picture is stretched over, fitted from its ink
  (red carries x and green y), per line of ink and per half of a line; for a tiled one the
  tile's origin.
- A gradient group fill: the box the gradient runs across, fitted from the red of its ink.
- Every case: the colours drawn in the case's region, most frequent first, white left out.

With `--ours <dir>`, each slide is also compared with `<dir>/<deck>/slide-N.png`, a render of
the same deck by typeslides-render, as the count of pixels where a channel differs and of
those where it differs by more than 64 levels.

Usage: python3 -I read.py <manifest.json> <render root> <readings.json> [--ours <dir>]
<render root> is what `testing/reference render` wrote: <deck>/slide-N.png.
"""

import json
import os
import sys
from collections import Counter

from PIL import Image

CELL = 4 / 3
TILE = 8 * CELL


def region(image, box, pad=0):
    x, y, w, h = box
    x0, y0 = max(0, int(x - pad)), max(0, int(y - pad))
    x1, y1 = min(image.width, int(x + w + pad + 1)), min(image.height, int(y + h + pad + 1))
    return [(X, Y, image.getpixel((X, Y))) for Y in range(y0, y1) for X in range(x0, x1)]


def colours(pixels, n=6):
    counts = Counter(p for _, _, p in pixels if p != (255, 255, 255))
    return [[list(c), k] for c, k in counts.most_common(n)]


def near(p, q, tol=40):
    return all(abs(a - b) <= tol for a, b in zip(p, q))


def check_phase(pixels):
    """The lgCheck phase (ox, oy) in px, mod one tile, that classifies the most pure red and blue
    pixels as the foreground (red) and background (blue) cells."""
    ink = [(x + 0.5, y + 0.5, p[0] > p[2]) for x, y, p in pixels
           if near(p, (255, 0, 0), 30) or near(p, (0, 0, 255), 30)]
    total = len(ink)
    ink = ink[:: max(1, total // 1500)]
    best = (0.0, 0.0, -1.0)
    steps = 64
    for i in range(steps):
        ox = TILE * i / steps
        for j in range(steps):
            oy = TILE * j / steps
            hit = 0
            for x, y, red in ink:
                col = int(((x - ox) % TILE) // CELL)
                row = int(((y - oy) % TILE) // CELL)
                hit += ((col < 4) == (row < 4)) == red
            if hit > best[2]:
                best = (ox, oy, hit)
    return {"phase": [round(best[0], 3), round(best[1], 3)],
            "explained": round(best[2] / max(1, len(ink)), 4), "ink": total}


def fit(points):
    """Least squares of v = a * x + b over (x, v)."""
    n = len(points)
    if n < 2:
        return None
    sx = sum(x for x, _ in points)
    sv = sum(v for _, v in points)
    sxx = sum(x * x for x, _ in points)
    sxv = sum(x * v for x, v in points)
    d = n * sxx - sx * sx
    if d == 0:
        return None
    a = (n * sxv - sx * sv) / d
    b = (sv - a * sx) / n
    res = (sum((v - a * x - b) ** 2 for x, v in points) / n) ** 0.5
    return a, b, res


def stretch_box(ink, side=256):
    """The box a `side` px coded picture is stretched over: picture pixel i covers
    [L + i W / side, L + (i + 1) W / side], so its value i sits at its centre."""
    out = {}
    for axis, (pos, ch) in {"x": (0, 0), "y": (1, 1)}.items():
        f = fit([(p[pos] + 0.5, p[2][ch] * (side - 1) / 255) for p in ink])
        if f is None or f[0] == 0:
            return None
        a, b, res = f
        size = 1 / a
        start = -(b + 0.5) / a
        out[axis] = [round(start, 2), round(size, 2), round(res, 2)]
    return {"left": out["x"][0], "width": out["x"][1], "top": out["y"][0], "height": out["y"][1],
            "residual": [out["x"][2], out["y"][2]]}


def coded_ink(pixels):
    return [p for p in pixels if p[2][2] < 8 and p[2] != (0, 0, 0) and max(p[2][:2]) > 0]


def bands(ink):
    """The ink split into lines: runs of rows holding ink, separated by empty rows."""
    rows = sorted({y for _, y, _ in ink})
    groups, current = [], []
    for y in rows:
        if current and y > current[-1] + 3:
            groups.append(current)
            current = []
        current.append(y)
    if current:
        groups.append(current)
    return [[p for p in ink if g[0] <= p[1] <= g[-1]] for g in groups]


def picture_reading(pixels):
    out = []
    for band in bands(coded_ink(pixels)):
        xs = sorted(p[0] for p in band)
        mid = (xs[0] + xs[-1]) / 2
        out.append({
            "ink_x": [xs[0], xs[-1]],
            "ink_y": [min(p[1] for p in band), max(p[1] for p in band)],
            "line": stretch_box(band),
            "left_half": stretch_box([p for p in band if p[0] < mid]),
            "right_half": stretch_box([p for p in band if p[0] >= mid]),
        })
    return out


def tile_reading(ink, side):
    ox = Counter(round((x - p[0] * (side - 1) / 255) % side) % side for x, _, p in ink)
    oy = Counter(round((y - p[1] * (side - 1) / 255) % side) % side for _, y, p in ink)
    (bx, nx), (by, ny) = ox.most_common(1)[0], oy.most_common(1)[0]
    return {"origin_mod_tile": [bx, by], "share": [round(nx / len(ink), 3), round(ny / len(ink), 3)],
            "ink": len(ink)}


def gradient_reading(pixels):
    """Red falls from 255 to 0 across the gradient's run: R = 255 (1 - (x - L) / W)."""
    ink = [p for p in pixels if p[2][1] < 20 and p[2][0] + p[2][2] > 230]
    f = fit([(x + 0.5, p[0]) for x, _, p in ink])
    if f is None or f[0] == 0:
        return None
    a, b, res = f
    width = -255 / a
    left = (b - 255) * width / 255
    return {"left": round(left, 2), "width": round(width, 2), "residual": round(res, 2), "ink": len(ink)}


def compare(a, b):
    if a.size != b.size:
        return {"size_mismatch": [a.size, b.size]}
    differing = strong = 0
    pa, pb = a.load(), b.load()
    for y in range(a.height):
        for x in range(a.width):
            d = max(abs(c1 - c2) for c1, c2 in zip(pa[x, y], pb[x, y]))
            if d:
                differing += 1
                strong += d > 64
    return {"differing": differing, "strong": strong}


def main():
    args = sys.argv[1:]
    ours = None
    if "--ours" in args:
        i = args.index("--ours")
        ours = args[i + 1]
        del args[i:i + 2]
    manifest_path, render, readings_path = args
    manifest = json.load(open(manifest_path))
    seen = Counter()
    cases = []
    for case in manifest:
        deck = case["deck"]
        seen[deck] += 1
        n = seen[deck]
        path = os.path.join(render, deck, f"slide-{n}.png")
        if not os.path.exists(path):
            cases.append({"deck": deck, "case": case["case"], "missing": True})
            continue
        image = Image.open(path).convert("RGB")
        name = case["case"]
        reading = {"deck": deck, "slide": n, "case": name}
        if name == "text-pattern-anchor":
            reading["boxes"] = []
            for i, x in enumerate(case["boxes_x"]):
                px = region(image, (x, 60 + 210 * i, 768, 200))
                r = check_phase(px)
                r["box_x"] = round(x, 3)
                r["phase_from_box"] = [round((r["phase"][0] - x) % TILE, 3),
                                       round((r["phase"][1] - (60 + 210 * i)) % TILE, 3)]
                reading["boxes"].append(r)
        elif name.startswith("text-picture") and not name.endswith("tile"):
            reading["box"] = case["box"]
            reading["lines"] = picture_reading(region(image, (0, 0, image.width, image.height)))
        elif name.startswith("text-picture") and name.endswith("tile"):
            reading["box"] = case["box"]
            reading["tile"] = [tile_reading(band, case["tile"])
                               for band in bands(coded_ink(region(image, case["box"])))]
        elif name == "text-group-gradient":
            reading["group"] = case["group"]
            reading["gradient"] = gradient_reading(region(image, case["group"]))
        whole = region(image, case.get("box") or case.get("group") or (0, 0, image.width, image.height),
                       pad=80)
        reading["colours"] = colours(whole)
        if "box" in case and not name.startswith("text"):
            x, y, w, h = case["box"]
            reading["centre"] = list(image.getpixel((round(x + w / 2), round(y + h / 2))))
        if ours:
            mine = os.path.join(ours, deck, f"slide-{n}.png")
            if os.path.exists(mine):
                reading["against_ours"] = compare(image, Image.open(mine).convert("RGB"))
        cases.append(reading)
    report_path = os.path.join(render, "report.json")
    report = json.load(open(report_path)) if os.path.exists(report_path) else {}
    with open(readings_path, "w") as out:
        json.dump({"powerpoint": report.get("powerpoint"), "macos": report.get("macos"),
                   "rasterizer": report.get("rasterizer_version"), "cases": cases}, out, indent=1)
        out.write("\n")
    for c in cases:
        print(json.dumps(c))


if __name__ == "__main__":
    main()
