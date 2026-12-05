"""Reads how PowerPoint tiled each case into readings.json.

From the PDF: each page's tiling pattern as PowerPoint wrote it (its step, in the picture's
own pixels, and its matrix), the tile's size in 96 dpi pixels, and the resolution the
pattern draws the picture's pixels at, scale included (72 / the matrix's x scale: 0.75 is
96 dpi). From the
page's 96 dpi PNG: the colour runs along the row 3 px below the frame's top and the column
3 px right of its left edge, inside the frame, as (colour, start, length) in pixels from the
frame's edge, the first eight of each.

Usage: python3 -I read.py <manifest.json> <render dir> <readings.json>
<render dir> is what `testing/reference render` wrote for the deck: deck.pdf and slide-N.png.
"""

import json
import os
import re
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "up-arrow"))
sys.path.insert(0, HERE)
from quadrants import colour_name  # noqa: E402
from read_pdf import objects  # noqa: E402

EMU_PER_PX = 9525


def ref(body, key):
    m = re.search(rb"/" + key + rb"\s*(\d+) 0 R", body)
    return int(m.group(1)) if m else None


def page_patterns(pdf):
    """Each page's tiling patterns, in page order: (matrix, xstep, ystep, bbox)."""
    objs = objects(pdf)
    root = next(b for b in objs.values() if re.search(rb"/Type\s*/Pages\b", b) and b"/Parent" not in b)
    out = []

    def numbers(body, key):
        m = re.search(rb"/" + key + rb"\s*\[([^\]]*)\]", body)
        return [float(v) for v in m.group(1).split()] if m else None

    def walk(node):
        kids = re.search(rb"/Kids\s*\[(.*?)\]", node, re.S)
        if kids is None:
            res = objs[ref(node, b"Resources")]
            patterns = []
            block = re.search(rb"/Pattern\s*<<(.*?)>>", res, re.S)
            for n in re.findall(rb"(\d+) 0 R", block.group(1) if block else b""):
                p = objs[int(n)]
                step = lambda k: float(re.search(rb"/" + k + rb"\s*([-\d.]+)", p).group(1))  # noqa: E731
                patterns.append({"matrix": numbers(p, b"Matrix"), "xstep": step(b"XStep"),
                                 "ystep": step(b"YStep"), "bbox": numbers(p, b"BBox")})
            out.append(patterns)
            return
        for k in re.findall(rb"(\d+) 0 R", kids.group(1)):
            walk(objs[int(k)])

    walk(root)
    return out


def runs(pixels):
    out = []
    for i, p in enumerate(pixels):
        c = colour_name(p) or "mixed"
        if out and out[-1][0] == c:
            out[-1][2] += 1
        else:
            out.append([c, i, 1])
    return out


def main():
    manifest_path, render, readings_path = sys.argv[1:]
    manifest = json.load(open(manifest_path))
    patterns = page_patterns(open(os.path.join(render, "deck.pdf"), "rb").read())
    cases = []
    for n, (case, page) in enumerate(zip(manifest, patterns), start=1):
        if len(page) != 1:
            sys.exit(f"{case['case']}: {len(page)} patterns on page {n}")
        p = page[0]
        a, _, _, d, _, _ = p["matrix"]
        x, y, cx, cy = (round(v / EMU_PER_PX) for v in case["frame_emu"])
        image = Image.open(os.path.join(render, f"slide-{n}.png")).convert("RGB")
        cases.append({
            "case": case["case"], "element": case["element"], "picture": case["picture"],
            "tile": case["tile"],
            "pdf_pattern": p,
            "tile_px": [round(p["xstep"] * a / 0.75, 4), round(p["ystep"] * d / 0.75, 4)],
            "dpi_drawn": round(72 / abs(a), 4),
            "row_runs": runs([image.getpixel((x + i, y + 3)) for i in range(cx)])[:8],
            "column_runs": runs([image.getpixel((x + 3, y + i)) for i in range(cy)])[:8],
        })
    report = json.load(open(os.path.join(os.path.dirname(render.rstrip("/")), "report.json")))
    with open(readings_path, "w") as out:
        json.dump({"powerpoint": report["powerpoint"], "macos": report["macos"],
                   "rasterizer": report.get("rasterizer_version"), "cases": cases}, out, indent=1)
        out.write("\n")
    for c in cases:
        print(c["case"], c["picture"], "tile", c["tile_px"], "dpi", c["dpi_drawn"])


if __name__ == "__main__":
    main()
