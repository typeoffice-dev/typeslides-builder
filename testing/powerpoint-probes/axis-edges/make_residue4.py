"""Writes the sixth residue probe: where an inset `dbl` line 6 device pixels wide draws 3-1-3, and
how wide the soft inner edge of a line in a 3D scene is, at many places and widths.

Usage: python3 -I make_residue4.py <out dir>
Writes <out dir>/residue4.pptx and <out dir>/residue4.json (every probe shape in pixels at 96 dpi).

Every slide holds one group of the slide's size with a white slide-sized rectangle, saved as a
picture on the slide's pixel grid (330 dpi):
- slide 1: 600 unfilled rectangles 40 by 8 px with an inset `dbl` line 6 device pixels wide, in 50
  rows of 12, the rows 10.37 px apart from 6 px down and each column 0.083 px further down, so
  the tops and bottoms cover every place on the slide's height at about a tenth of a device pixel;
- slide 2: the same rectangles at the same heights in three columns far apart (60, 400 and 800 px
  across), to tell a dependence on the side's height from one on its place across;
- slide 3: centred lines on unfilled rectangles 60 by 30 px in a 3D scene (the flat camera of
  make_remaining.SCENE) at 2 to 12 device pixels by halves, ten phases each.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

from make_outlines import BASE, EMU_PER_PX, FIXTURES_COMMIT, device, emu, slide, sp  # noqa: E402
from make_remaining import NO_FILL, ln, rows_of, with_scene  # noqa: E402
from probe_deck import deck_at, write_deck  # noqa: E402

DBL = (40, 8)


def dbl(n, box):
    return sp(n, box, "rect", NO_FILL, ln(device(6), inset=True, cmpd="dbl"))


def grid(slide_no, boxes, columns):
    shapes, n = [], 2
    for row in range(50):
        for col, x in enumerate(columns):
            y = 6 + row * 10.37 + col * (10.37 / len(columns))
            box = (emu(x), emu(y), emu(DBL[0]), emu(DBL[1]))
            shapes.append(dbl(n, box))
            boxes.append({"slide": slide_no, "kind": "inset-dbl", "row": row, "col": col,
                          "line": emu(device(6)) / EMU_PER_PX, "x": box[0] / EMU_PER_PX,
                          "y": box[1] / EMU_PER_PX, "w": box[2] / EMU_PER_PX, "h": box[3] / EMU_PER_PX})
            n += 1
    return slide(shapes)


def slide_three(boxes):
    rows = []
    for half in range(4, 25):
        width = device(half / 2)
        rows.append(("centre-3d", width, (60, 30),
                     lambda n, b, w=width: with_scene(sp(n, b, "rect", NO_FILL, ln(w))), {}))
    return slide(rows_of(3, rows, boxes, pitch=25, top=6))


def main(out):
    boxes = []
    slides = [grid(1, boxes, [30 + 75 * c for c in range(12)]), grid(2, boxes, [60, 400, 800]),
              slide_three(boxes)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "residue4.pptx"), slides)
    with open(os.path.join(out, "residue4.json"), "w") as f:
        json.dump(boxes, f, indent=0)


if __name__ == "__main__":
    main(sys.argv[1])
