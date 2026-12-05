"""Reads PowerPoint's miter limit for each case into readings.json: the limit its PDF states
with the `M` operator on the page, and, from the page's 96 dpi PNG, how far each chevron's
stroke reaches above its apex, with whether that is the miter's reach or the bevel's.

Usage: python3 -I read.py <manifest.json> <render dir> <readings.json>
<render dir> is what `testing/reference render` wrote for the deck: deck.pdf and slide-N.png.
"""

import json
import math
import os
import sys

from PIL import Image

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "up-arrow"))
from read_pdf import TOKEN, pages  # noqa: E402

EMU_PER_PX = 9525


def miter_limits(content):
    tokens = [t.decode("latin1") for t in TOKEN.findall(content)]
    return [float(tokens[i - 1]) for i, t in enumerate(tokens) if t == "M"]


def reach_px(image, x, apex_y):
    """How many pixels above `apex_y` the topmost inked pixel of column `x` stands."""
    for y in range(apex_y - 90, apex_y + 1):
        r, g, b = image.getpixel((x, y))[:3]
        if min(r, g, b) < 200:
            return apex_y - y
    return None


def main():
    manifest_path, render, readings_path = sys.argv[1:]
    manifest = json.load(open(manifest_path))
    contents = pages(open(os.path.join(render, "deck.pdf"), "rb").read())
    cases = []
    for n, (case, content) in enumerate(zip(manifest, contents), start=1):
        image = Image.open(os.path.join(render, f"slide-{n}.png")).convert("RGB")
        half_px = case["line_emu"] / 2 / EMU_PER_PX
        shapes = []
        for shape in case["shapes"]:
            x = round(shape["apex_x_emu"] / EMU_PER_PX)
            apex_y = round(shape["apex_y_emu"] / EMU_PER_PX)
            reach = reach_px(image, x, apex_y)
            s = math.sin(math.radians(shape["angle"] / 2))
            miter, bevel = half_px / s, half_px * s
            joined = "miter" if abs(reach - miter) < abs(reach - bevel) else "bevel"
            shapes.append({"angle": shape["angle"], "miter_ratio": round(1 / s, 3),
                           "reach_px": reach, "miter_reach_px": round(miter, 2),
                           "bevel_reach_px": round(bevel, 2), "join_drawn": joined})
        cases.append({"case": case["case"], "lim": case["lim"],
                      "pdf_miter_limit": miter_limits(content), "shapes": shapes})
    report = json.load(open(os.path.join(os.path.dirname(render.rstrip("/")), "report.json")))
    with open(readings_path, "w") as f:
        json.dump({"powerpoint": report["powerpoint"], "macos": report["macos"],
                   "rasterizer": report.get("rasterizer_version"), "cases": cases}, f, indent=1)
        f.write("\n")
    for c in cases:
        print(c["case"], c["pdf_miter_limit"], [(s["angle"], s["reach_px"], s["join_drawn"]) for s in c["shapes"]])


if __name__ == "__main__":
    main()
