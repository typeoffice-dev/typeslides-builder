"""Writes the fifth outline-kind probe: what the fourth one (make_residue.py) left unread.

Usage: python3 -I make_residue2.py <out dir>
Writes <out dir>/residue2.pptx and <out dir>/residue2.json (every probe shape in pixels at 96 dpi).

Every slide holds one group of the slide's size with a white slide-sized rectangle, saved as a
picture on the slide's pixel grid (330 dpi). Each row holds ten copies of one shape, the n-th
moved by n tenths of a pixel on both axes:
- slide 1: open arrowheads (`arrow`) at every width and length on flat straight connectors 6 pt
  wide, and at the medium and large sizes 2 pt wide, beside a stealth head 6 pt wide;
- slide 2: turned shapes: circles 2 pt wide turned by 0, 90 and 180 degrees, a rounded rectangle,
  bent connectors and rectangles 6 pt wide turned by 0 and 180 degrees, and a rectangle with a
  mitred line turned by 180 degrees;
- slide 3: centred and inset lines on unfilled rectangles in a 3D scene at 1, 2, 5, 6, 8 and 12
  device pixels;
- slide 4: inset `dbl` lines 6 device pixels wide on rectangles 24, 25, 26 and 30 px high, inset
  `dbl` 12 and `tri` 9 device pixels wide, and a centred `dbl` 6 device pixels wide.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

from make_outlines import BASE, FIXTURES_COMMIT, POINT, cxn, device, slide, sp  # noqa: E402
from make_remaining import INSET_BOX, NO_FILL, ln, rows_of, turned, with_scene  # noqa: E402
from probe_deck import deck_at, write_deck  # noqa: E402

SIX_POINT = 6 * POINT
TWO_POINT = 2 * POINT
SIZES = ("sm", "med", "lg")


def arrow_line(width, w, l, kind="arrow"):
    out = ln(width)
    return out.replace("</a:ln>", f'<a:tailEnd type="{kind}" w="{w}" len="{l}"/></a:ln>')


def slide_one(boxes):
    rows = []
    for w in SIZES:
        for l in SIZES:
            rows.append((f"arrow-{w}-{l}", SIX_POINT, (60, 0),
                         lambda n, b, w=w, l=l: cxn(n, b, "straightConnector1", arrow_line(SIX_POINT, w, l)),
                         {"head_w": w, "head_len": l}))
    for size in ("med", "lg"):
        rows.append((f"arrow-{size}-{size}", TWO_POINT, (60, 0),
                     lambda n, b, s=size: cxn(n, b, "straightConnector1", arrow_line(TWO_POINT, s, s)),
                     {"head_w": size, "head_len": size}))
    rows.append(("stealth-med-med", SIX_POINT, (60, 0),
                 lambda n, b: cxn(n, b, "straightConnector1", arrow_line(SIX_POINT, "med", "med", "stealth")),
                 {"head_w": "med", "head_len": "med"}))
    # The first row starts low enough that a 6 pt line's heads stay on the slide, which keeps
    # the group's picture on the slide's pixel grid.
    return slide(rows_of(1, rows, boxes, pitch=52, top=40))


def mitred(width):
    return ln(width).replace("</a:ln>", "<a:miter lim=\"800000\"/></a:ln>")


def slide_two(boxes):
    rows = []
    for rot in (0, 90, 180):
        rows.append((f"circle-rot{rot}", TWO_POINT, (40, 40),
                     lambda n, b, r=rot: turned(sp(n, b, "ellipse", NO_FILL, ln(TWO_POINT)), r), {"rot": rot}))
    rows.append(("roundRect-rot180", SIX_POINT, (56, 30),
                 lambda n, b: turned(sp(n, b, "roundRect", NO_FILL, ln(SIX_POINT)), 180), {"rot": 180}))
    for rot in (0, 180):
        rows.append((f"bent3-wide-rot{rot}", SIX_POINT, (56, 30),
                     lambda n, b, r=rot: turned(cxn(n, b, "bentConnector3", ln(SIX_POINT)), r), {"rot": rot}))
        rows.append((f"rect-wide-rot{rot}", SIX_POINT, (56, 30),
                     lambda n, b, r=rot: turned(sp(n, b, "rect", NO_FILL, ln(SIX_POINT)), r), {"rot": rot}))
    rows.append(("rect-mitred-rot180", SIX_POINT, (56, 30),
                 lambda n, b: turned(sp(n, b, "rect", NO_FILL, mitred(SIX_POINT)), 180), {"rot": 180}))
    return slide(rows_of(2, rows, boxes, pitch=58))


def slide_three(boxes):
    rows = []
    for d in (1.0, 2.0, 5.0, 6.0, 8.0, 12.0):
        width = device(d)
        rows.append(("centre-3d", width, INSET_BOX,
                     lambda n, b, w=width: with_scene(sp(n, b, "rect", NO_FILL, ln(w))), {}))
        rows.append(("inset-3d", width, INSET_BOX,
                     lambda n, b, w=width: with_scene(sp(n, b, "rect", NO_FILL, ln(w, inset=True))), {}))
    return slide(rows_of(3, rows, boxes, pitch=45))


def slide_four(boxes):
    rows = []
    for h in (24, 25, 26, 30):
        rows.append(("inset-dbl", device(6), (60, h),
                     lambda n, b: sp(n, b, "rect", NO_FILL, ln(device(6), inset=True, cmpd="dbl")), {}))
    rows.append(("inset-dbl", device(12), INSET_BOX,
                 lambda n, b: sp(n, b, "rect", NO_FILL, ln(device(12), inset=True, cmpd="dbl")), {}))
    rows.append(("inset-tri", device(9), INSET_BOX,
                 lambda n, b: sp(n, b, "rect", NO_FILL, ln(device(9), inset=True, cmpd="tri")), {}))
    rows.append(("centre-dbl", device(6), INSET_BOX,
                 lambda n, b: sp(n, b, "rect", NO_FILL, ln(device(6), cmpd="dbl")), {}))
    return slide(rows_of(4, rows, boxes, pitch=50))


def main(out):
    boxes = []
    slides = [slide_one(boxes), slide_two(boxes), slide_three(boxes), slide_four(boxes)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "residue2.pptx"), slides)
    with open(os.path.join(out, "residue2.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
