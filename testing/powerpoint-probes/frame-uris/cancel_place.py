"""Prints where to click the 취소 button of the repair prompt PowerPoint 16.114 draws inside a
document window, in screen points, from a full-screen capture: the prompt's 복구 button is the
one patch of its brick colour, and 취소 stands 54 pt to its right on the same line. Prints
nothing when no such patch is found.

Usage: python3 -I cancel_place.py <capture.png> <capture pixels per point>
"""

import sys
from collections import Counter

from PIL import Image

# The colour of the 복구 button, and how far a pixel may stray from it.
BUTTON = (163, 78, 39)
SLACK = 12
# 취소's centre right of 복구's centre, in points.
STEP = 54


def main():
    image = Image.open(sys.argv[1]).convert("RGB")
    scale = float(sys.argv[2])
    w, h = image.size
    pixels = image.load()
    xs, ys = [], []
    for y in range(0, h, 2):
        for x in range(0, w, 2):
            r, g, b = pixels[x, y]
            if abs(r - BUTTON[0]) <= SLACK and abs(g - BUTTON[1]) <= SLACK and abs(b - BUTTON[2]) <= SLACK:
                xs.append(x)
                ys.append(y)
    # A button is a few thousand pixels; a stray match (the prompt's icon, a badge) is not: the
    # button is the matches gathered round the densest 100-pixel cell.
    if len(xs) < 200:
        return
    cells = Counter((x // 100, y // 100) for x, y in zip(xs, ys))
    (gx, gy), _ = cells.most_common(1)[0]
    near = [(x, y) for x, y in zip(xs, ys) if abs(x - gx * 100 - 50) < 160 and abs(y - gy * 100 - 50) < 80]
    nx = [x for x, _ in near]
    ny = [y for _, y in near]
    cx = (min(nx) + max(nx)) / 2 / scale
    cy = (min(ny) + max(ny)) / 2 / scale
    print(f"{round(cx + STEP)} {round(cy)}")


main()
