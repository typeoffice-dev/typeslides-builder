"""Compares the runs of the gradients of overlay-runs.pptx in PowerPoint's pages with the rules of the README.

Usage: python3 read_runs.py <folder of pages p-NN.png at 96 dpi> <runs.json>

runs.json holds for each way of painting, kind of gradient, box and start or direction how far the page is from the
rule, as the root mean square over the box's inner pixels in levels of 255: `ends` for a circle whose end circle does not
grow, `grows` for one that grows to hold its start; `each` where each of two stops at one place is drawn, `first` where the
first is alone. Needs numpy and Pillow.
"""

import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

from make_run_deck import BANDS, BOXES, KINDS, SLIDES, places

POINT = 4 / 3


def ramp(share, first_alone):
    stops = [(at / 100, [int(colour[i:i + 2], 16) for i in (0, 2, 4)]) for colour, low, high in BANDS for at in (low, high)]
    if first_alone:
        stops = [stop for n, stop in enumerate(stops) if n == 0 or stop[0] != stops[n - 1][0]]
    at = [place + 1e-9 * n for n, (place, _) in enumerate(stops)]
    share = np.clip(share, 0, 1)
    return np.stack([np.interp(share, at, [colour[c] for _, colour in stops]) for c in range(3)], -1)


def linear(x, y, width, height, angle, scaled):
    dx, dy = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    if scaled:
        length = math.hypot(dx / width, dy / height)
        dx, dy = dx / width / length, dy / height / length
    whole = width * abs(dx) + height * abs(dy)
    return ((x - width / 2) * dx + (y - height / 2) * dy) / whole + 0.5


def start_of(stated, width, height):
    if stated is None:
        return width / 2, height / 2
    left, top, right, bottom = stated
    return (width * left / (left + right) if left + right else 0, height * top / (top + bottom) if top + bottom else 0)


def circle(x, y, width, height, stated, grows):
    fx, fy = start_of(stated, width, height)
    dx, dy = width / 2 - fx, height / 2 - fy
    radius = math.hypot(width, height) / 2
    if grows:
        radius = max(radius, math.hypot(abs(dx) + POINT, abs(dy) + POINT))
    a = radius ** 2 - dx ** 2 - dy ** 2
    b = (x - fx) * dx + (y - fy) * dy
    c = (x - fx) ** 2 + (y - fy) ** 2
    return c / (b + np.sqrt(np.maximum(b * b + a * c, 0)) + 1e-12)


def rectangle(x, y, width, height, stated):
    left, top, right, bottom = (v / 100 for v in (stated or (50, 50, 50, 50)))
    x0, x1, y0, y1 = width * left, width * (1 - right), height * top, height * (1 - bottom)

    def side(at, low, high, whole):
        share = np.zeros_like(at)
        if low:
            share = np.where(at < low, (low - at) / low, share)
        if whole - high:
            share = np.where(at > high, (at - high) / (whole - high), share)
        return share

    return np.maximum(side(x, x0, x1, width), side(y, y0, y1, height))


def runs(kind, stated, width, height):
    y, x = np.mgrid[0:height, 0:width] + 0.5
    if kind == "linear":
        return {"": linear(x, y, width, height, *stated)}
    if kind == "circle":
        return {"ends ": circle(x, y, width, height, stated, False), "grows ": circle(x, y, width, height, stated, True)}
    return {"": rectangle(x, y, width, height, stated)}


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    out = {}
    for number, (paint, kind, box) in enumerate(SLIDES, 1):
        page = np.asarray(Image.open(Path(sys.argv[1]) / f"p-{number:02d}.png").convert("RGB")).astype(float)
        read = out.setdefault(paint, {}).setdefault(kind, {}).setdefault(box, {})
        for (x, y, width, height), stated in zip(places(box), KINDS[kind]):
            drawn = page[y:y + height, x:x + width][3:-3, 3:-3]
            read[str(stated)] = {
                name + stops: round(float(np.sqrt(((ramp(share, stops == "first")[3:-3, 3:-3] - drawn) ** 2).mean())), 1)
                for name, share in runs(kind, stated, width, height).items() for stops in ("each", "first")}
    Path(sys.argv[2]).write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
