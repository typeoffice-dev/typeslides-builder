"""Writes the sixth outline-kind probe: inset lines, single and compound, on geometry other than a
rectangle.

Usage: python3 -I make_residue3.py <out dir>
Writes <out dir>/residue3.pptx and <out dir>/residue3.json (every probe shape in pixels at 96 dpi).

The one slide holds one group of the slide's size with a white slide-sized rectangle, saved as a
picture on the slide's pixel grid (330 dpi). Each row holds ten copies of one unfilled shape 48 by
40 px, the n-th moved by n tenths of a pixel on both axes. Slide 1: rounded rectangles, ellipses,
triangles and right arrows with an inset line 2 pt wide, single, `dbl` and `thickThin`. Slide 2:
convex presets (pentagon, hexagon, octagon) and presets with a concave corner (plus, star, chevron,
left arrow) with a single inset line 2 pt wide, and a hexagon and a chevron with a `dbl` one.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

from make_outlines import BASE, FIXTURES_COMMIT, POINT, slide, sp  # noqa: E402
from make_remaining import NO_FILL, ln, rows_of  # noqa: E402
from probe_deck import deck_at, write_deck  # noqa: E402

TWO_POINT = 2 * POINT


def slide_one(boxes):
    rows = []
    for prst in ("roundRect", "ellipse", "triangle", "rightArrow"):
        for cmpd in (None, "dbl", "thickThin"):
            rows.append((f"inset-{prst}-{cmpd or 'sng'}", TWO_POINT, (48, 40),
                         lambda n, b, p=prst, c=cmpd: sp(n, b, p, NO_FILL, ln(TWO_POINT, inset=True, cmpd=c)),
                         {"prst": prst, "cmpd": cmpd or "sng"}))
    return slide(rows_of(1, rows, boxes, pitch=54))


def slide_two(boxes):
    rows = []
    for prst in ("pentagon", "hexagon", "octagon", "plus", "star5", "chevron", "leftArrow"):
        rows.append((f"inset-{prst}-sng", TWO_POINT, (48, 40),
                     lambda n, b, p=prst: sp(n, b, p, NO_FILL, ln(TWO_POINT, inset=True)),
                     {"prst": prst, "cmpd": "sng"}))
    for prst in ("hexagon", "chevron"):
        rows.append((f"inset-{prst}-dbl", TWO_POINT, (48, 40),
                     lambda n, b, p=prst: sp(n, b, p, NO_FILL, ln(TWO_POINT, inset=True, cmpd="dbl")),
                     {"prst": prst, "cmpd": "dbl"}))
    return slide(rows_of(2, rows, boxes, pitch=54))


def main(out):
    boxes = []
    slides = [slide_one(boxes), slide_two(boxes)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "residue3.pptx"), slides)
    with open(os.path.join(out, "residue3.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
