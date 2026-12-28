"""Reads where the box and the circle of each case stand in PowerPoint's PDF into readings.json.

Usage: python3 -I read.py <out dir> <readings.json>
<out dir> is what run.sh wrote (cases.json and svg-roots.pdf). Each page is drawn by `pdftoppm` at 144
dpi. A reading holds the case, what the frame of the picture shows (`drawn`, `box` for PowerPoint's frame of
a picture that cannot be shown, `raster` for the PNG beside the SVG file, `nothing`), and for a drawn one
the edges of the green box and of the yellow circle as shares of the frame, left, top, right and bottom.
"""

import json
import os
import subprocess
import sys
import tempfile

from PIL import Image, ImageChops

DPI = 144
FRAME = [round(v * DPI / 72) for v in (100, 100, 400, 325)]
folder, out = sys.argv[1:3]
cases = json.load(open(os.path.join(folder, "cases.json")))


def edges(page, colour):
    """The edges of what is painted in `colour`, as shares of the frame."""
    x0, y0, x1, y1 = FRAME
    apart = ImageChops.difference(page, Image.new("RGB", page.size, colour)).split()
    furthest = ImageChops.lighter(ImageChops.lighter(apart[0], apart[1]), apart[2])
    found = furthest.point(lambda v: 255 if v < 40 else 0).getbbox()
    if found is None:
        return None
    w, h = x1 - x0, y1 - y0
    return [round((found[i] - (x0, y0)[i % 2]) / (w, h)[i % 2], 3) for i in range(4)]


readings = []
with tempfile.TemporaryDirectory() as pages:
    subprocess.run(["pdftoppm", "-r", str(DPI), "-png", os.path.join(folder, "svg-roots.pdf"),
                    os.path.join(pages, "p")], check=True)
    for case, name in zip(cases, sorted(os.listdir(pages)), strict=True):
        page = Image.open(os.path.join(pages, name)).convert("RGB")
        green, yellow = edges(page, (46, 158, 91)), edges(page, (255, 210, 63))
        reading = {"case": case}
        if green is not None:
            reading |= {"shows": "drawn", "box": green, "circle": yellow}
        elif edges(page, (47, 85, 151)) is not None:
            reading["shows"] = "raster"
        else:
            reading["shows"] = "box" if edges(page, (0, 0, 0)) is not None else "nothing"
        readings.append(reading)
with open(out, "w") as f:
    json.dump(readings, f, indent=1, ensure_ascii=False)
