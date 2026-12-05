"""Reads the colour PowerPoint drew at the middle of each of the probe picture's quadrants into
readings.json, from each page's 96 dpi PNG, with whether the four are grey (every channel
within 2 levels of the others).

A stretched picture's quadrants are the frame's quarters; a tiled one's are those of its first
tile, 40 x 20 px at the frame's top-left corner (96 dpi, 100 %).

Usage: python3 -I read.py <manifest.json> <render dir> <readings.json>
<render dir> is what `testing/reference render` wrote for the deck: slide-N.png.
"""

import json
import os
import sys

from PIL import Image

EMU_PER_PX = 9525
QUADRANTS = ["red", "green", "blue", "yellow"]


def centres(case):
    x, y, cx, cy = (v / EMU_PER_PX for v in case["frame_emu"])
    if case["mode"] == "tile":
        return [(x + 10, y + 5), (x + 30, y + 5), (x + 10, y + 15), (x + 30, y + 15)]
    return [(x + cx / 4, y + cy / 4), (x + 3 * cx / 4, y + cy / 4),
            (x + cx / 4, y + 3 * cy / 4), (x + 3 * cx / 4, y + 3 * cy / 4)]


def main():
    manifest_path, render, readings_path = sys.argv[1:]
    manifest = json.load(open(manifest_path))
    cases = []
    for n, case in enumerate(manifest, start=1):
        image = Image.open(os.path.join(render, f"slide-{n}.png")).convert("RGB")
        drawn = {q: list(image.getpixel((round(px), round(py))))
                 for q, (px, py) in zip(QUADRANTS, centres(case))}
        grey = all(max(c) - min(c) <= 2 for c in drawn.values())
        cases.append({**{k: case[k] for k in ("case", "site", "mode", "effect")},
                      "drawn": drawn, "grey": grey})
    report = json.load(open(os.path.join(os.path.dirname(render.rstrip("/")), "report.json")))
    with open(readings_path, "w") as out:
        json.dump({"powerpoint": report["powerpoint"], "macos": report["macos"],
                   "rasterizer": report.get("rasterizer_version"), "cases": cases}, out, indent=1)
        out.write("\n")
    for c in cases:
        print(c["case"], c["drawn"], "grey" if c["grey"] else "")


if __name__ == "__main__":
    main()
