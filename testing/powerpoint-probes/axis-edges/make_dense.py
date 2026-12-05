"""Writes the dense-dash probe: lines whose custom dash pattern is far shorter than a pixel, to read
what PowerPoint draws for a pattern too fine to show.

Usage: python3 -I make_dense.py <out dir>
Writes <out dir>/dense.pptx and <out dir>/dense.json (every probe shape in pixels at 96 dpi).

The one slide holds one group of the slide's size with a white slide-sized rectangle, saved as a
picture on the slide's pixel grid (330 dpi). Each row holds ten flat straight connectors 80 px long
and 2 pt wide, the n-th moved by n tenths of a pixel on both axes, with a custom dash (`a:custDash`)
whose dash and space are the stated percentages of the width: 100 % and 100 % (a pattern that
shows), then 10, 1, 0.1 and 0.001 % each, and dash 1 % with space 3 % (a quarter of the pattern
drawn), and a solid line.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

from make_outlines import BASE, FIXTURES_COMMIT, POINT, cxn, slide  # noqa: E402
from make_remaining import ln, rows_of  # noqa: E402
from probe_deck import deck_at, write_deck  # noqa: E402

TWO_POINT = 2 * POINT
# Dash and space in thousandths of a percent of the line's width.
PATTERNS = [(100000, 100000), (10000, 10000), (1000, 1000), (100, 100), (1, 1), (1000, 3000), None]


def dashed(d_sp):
    out = ln(TWO_POINT)
    if d_sp is None:
        return out
    d, sp = d_sp
    custom = f'<a:custDash><a:ds d="{d}" sp="{sp}"/></a:custDash>'
    return out.replace("</a:ln>", f"{custom}</a:ln>")


def slide_one(boxes):
    rows = []
    for pattern in PATTERNS:
        name = "solid" if pattern is None else f"dash-{pattern[0]}-{pattern[1]}"
        rows.append((name, TWO_POINT, (80, 0),
                     lambda n, b, p=pattern: cxn(n, b, "straightConnector1", dashed(p)),
                     {"dash": name}))
    return slide(rows_of(1, rows, boxes, pitch=40, top=40))


def main(out):
    boxes = []
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "dense.pptx"), [slide_one(boxes)])
    with open(os.path.join(out, "dense.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
