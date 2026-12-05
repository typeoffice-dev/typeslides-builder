"""Reads PowerPoint's renders of arc-over-turn.pptx: for each slide, the directions from the
circle's centre along which the closing line is drawn (where the arc ended) and how much of the
circle the arc covers, at 10 degree steps.

Usage: python3 -I read.py <render dir with slide-N.png> <cases.json>
"""
import json
import math
import sys

from PIL import Image

out_dir, cases_path = sys.argv[1:3]
cases = json.load(open(cases_path))
for i, sw in enumerate(cases, 1):
    im = Image.open(f"{out_dir}/slide-{i}.png").convert("L")
    s = im.size[0] / 10.0  # px per inch on a 10 in slide
    cx, cy, r = 5.0 * s, 3.75 * s, 2.0 * s
    dark = lambda x, y: im.getpixel((int(x), int(y))) < 100  # noqa: E731
    rays = [
        deg for deg in range(0, 360, 5)
        if sum(dark(cx + r * t / 10 * math.cos(math.radians(deg)), cy + r * t / 10 * math.sin(math.radians(deg))) for t in range(5, 10)) >= 4
    ]
    covered = sum(
        1 for deg in range(0, 360, 10)
        if any(dark(cx + r * math.cos(math.radians(deg)) + dx, cy + r * math.sin(math.radians(deg)) + dy) for dx in (-2, 0, 2) for dy in (-2, 0, 2))
    )
    print(json.dumps({"swAng_degrees": sw / 60000, "line_directions": rays, "circle_covered_of_36": covered}))
