"""Writes the fourth outline-kind probe: the outline kinds the third one (make_remaining.py) read
through a fill or at whole-pixel widths only.

Usage: python3 -I make_residue.py <out dir>
Writes <out dir>/residue.pptx and <out dir>/residue.json (every probe shape in pixels at 96 dpi).

Every slide holds one group of the slide's size with a white slide-sized rectangle, saved as a
picture on the slide's pixel grid (330 dpi). Each row holds ten copies of one shape, the n-th
moved by n tenths of a pixel on both axes:
- slide 1: inset and centred lines on unfilled rectangles with a 3D scene, beside the same lines
  with none, at whole and fractional device-pixel widths;
- slide 2: compound lines at a fractional device-pixel width: on flat straight connectors, centred
  on rectangles and inset on them;
- slide 3: arrowheads on a shape's open path and on connectors turned by 90 and 180 degrees, and
  rectangles turned by 90 and 180 degrees.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

from make_outlines import BASE, FIXTURES_COMMIT, POINT, D255, cxn, device, slide, sp  # noqa: E402
from make_remaining import (  # noqa: E402
    FLAT, INSET_BOX, NO_FILL, custom, ln, rows_of, turned, with_scene,
)
from probe_deck import deck_at, write_deck  # noqa: E402

TWO_POINT = 25400 / 9525


def slide_one(boxes):
    rows = []
    for width in (device(3), device(4), POINT, D255):
        rows.append(("inset-3d", width, INSET_BOX,
                     lambda n, b, w=width: with_scene(sp(n, b, "rect", NO_FILL, ln(w, inset=True))), {}))
        rows.append(("centre-3d", width, INSET_BOX,
                     lambda n, b, w=width: with_scene(sp(n, b, "rect", NO_FILL, ln(w))), {}))
    for width in (POINT, D255):
        rows.append(("inset-flat", width, INSET_BOX,
                     lambda n, b, w=width: sp(n, b, "rect", NO_FILL, ln(w, inset=True)), {}))
    return slide(rows_of(1, rows, boxes, pitch=50))


def slide_two(boxes):
    rows = []
    for cmpd in ("dbl", "thickThin", "tri"):
        rows.append((f"straight-{cmpd}", TWO_POINT, FLAT,
                     lambda n, b, c=cmpd: cxn(n, b, "straightConnector1", ln(TWO_POINT, cmpd=c)), {"cmpd": cmpd}))
    for cmpd in ("dbl", "thickThin", "tri"):
        rows.append((f"centre-{cmpd}", TWO_POINT, INSET_BOX,
                     lambda n, b, c=cmpd: sp(n, b, "rect", NO_FILL, ln(TWO_POINT, cmpd=c)), {"cmpd": cmpd}))
    for cmpd in ("dbl", "thickThin", "tri"):
        rows.append((f"inset-{cmpd}", TWO_POINT, INSET_BOX,
                     lambda n, b, c=cmpd: sp(n, b, "rect", NO_FILL, ln(TWO_POINT, inset=True, cmpd=c)),
                     {"cmpd": cmpd}))
    return slide(rows_of(2, rows, boxes, pitch=40))


def slide_three(boxes):
    bent = [(0, 0), (0.5, 0), (0.5, 1), (1, 1)]
    rows = []
    for width in (POINT, D255):
        rows.append(("open-path-tail", width, (40, 24),
                     lambda n, b, w=width: custom(n, b, bent, ln(w, tail="triangle")), {}))
    for rot in (90, 180):
        rows.append((f"straight-tail-rot{rot}", POINT, FLAT,
                     lambda n, b, r=rot: turned(cxn(n, b, "straightConnector1", ln(POINT, tail="triangle")), r),
                     {"rot": rot}))
        rows.append((f"rect-rot{rot}", POINT, INSET_BOX,
                     lambda n, b, r=rot: turned(sp(n, b, "rect", NO_FILL, ln(POINT)), r), {"rot": rot}))
    return slide(rows_of(3, rows, boxes, pitch=75))


def main(out):
    boxes = []
    slides = [slide_one(boxes), slide_two(boxes), slide_three(boxes)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "residue.pptx"), slides)
    with open(os.path.join(out, "residue.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
