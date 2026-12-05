"""Compares two renders of make_presets.py's deck cell by cell and prints the cells with pixels that differ
by more than 100 levels, most first.

Usage: python3 -I compare_presets.py <ours dir> <PowerPoint dir> <names.json>
Each dir holds slide-N.png.
"""

import json
import sys

from PIL import Image, ImageChops

ours, theirs, names_file = sys.argv[1:4]
names = json.load(open(names_file))
rows = []
for s, chunk in enumerate(names, 1):
    a = Image.open(f"{ours}/slide-{s}.png").convert("RGB")
    b = Image.open(f"{theirs}/slide-{s}.png").convert("RGB")
    w, h = a.size
    cw, ch = w / 8, h / 6
    for k, name in enumerate(chunk):
        x, y = int((k % 8) * cw), int((k // 8) * ch)
        box = (x, y, int(x + cw), int(y + ch))
        diff = ImageChops.difference(a.crop(box), b.crop(box)).convert("L")
        rows.append((sum(1 for p in diff.getdata() if p > 100), name, s))
for strong, name, s in sorted(rows, reverse=True)[:20]:
    print(f"{strong:6d}  {name}  slide {s}")
