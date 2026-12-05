"""Writes the coverage probe: straight slanted edges, whose place is known exactly, to read how
PowerPoint counts the coverage of a pixel a line's edge crosses.

Usage: python3 -I make_coverage.py <out dir>
Writes <out dir>/coverage.pptx and <out dir>/coverage.json (every probe shape in pixels at 96 dpi).

Every slide holds one group of the slide's size with a white slide-sized rectangle, saved as a
picture on the slide's pixel grid (330 dpi). Each row holds ten copies of one shape, the n-th
moved by n tenths of a pixel on both axes:
- slide 1: unfilled rectangles 60 by 24 px with a line 2 pt wide turned by 7, 23, 30, 45 and 61
  degrees, beside filled rectangles with no line turned by 7 and 30 degrees;
- slide 2: straight connectors (`line`) 2 pt wide across boxes 60 px wide and 3, 9, 25 and 40 px
  high, and a straight connector 1 pt wide across a box 60 by 9 px.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

from make_outlines import BASE, FIXTURES_COMMIT, NO_LINE, POINT, cxn, slide, sp  # noqa: E402
from make_remaining import NO_FILL, ln, rows_of  # noqa: E402
from probe_deck import deck_at, write_deck  # noqa: E402

BLACK = '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>'


def slide_one(boxes):
    rows = []
    for rot in (7, 23, 30, 45, 61):
        rows.append((f"rect-rot{rot}", 2 * POINT, (60, 24),
                     lambda n, b, r=rot: sp(n, b, "rect", NO_FILL, ln(2 * POINT), rot=r), {"rot": rot}))
    for rot in (7, 30):
        rows.append((f"fill-rot{rot}", 2 * POINT, (60, 24),
                     lambda n, b, r=rot: sp(n, b, "rect", BLACK, NO_LINE, rot=r), {"rot": rot}))
    return slide(rows_of(1, rows, boxes, pitch=90))


def slide_two(boxes):
    rows = []
    for h in (3, 9, 25, 40):
        rows.append((f"diagonal-{h}", 2 * POINT, (60, h),
                     lambda n, b: cxn(n, b, "line", ln(2 * POINT)), {}))
    rows.append(("diagonal-9", POINT, (60, 9), lambda n, b: cxn(n, b, "line", ln(POINT)), {}))
    return slide(rows_of(2, rows, boxes, pitch=70))


def main(out):
    boxes = []
    slides = [slide_one(boxes), slide_two(boxes)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "coverage.pptx"), slides)
    with open(os.path.join(out, "coverage.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
