"""Writes the deck of morphs that ask how wide the line of an element is while its box changes
(README.md 「Lines」). Every change is a pair of slides of its own, as in `kinds.py`, whose elements
it uses.

Usage: python3 -I lines.py <out.pptx>
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kinds import ln, sp, write  # noqa: E402

PAIRS = [
    # Lines of one width: in a box that grows wide and flat, around one outline and around two, in a
    # box that grows evenly with dashes, and around a box that turns while it grows.
    ("one-width", "byObject", [
        sp("!!flat", (40, 40, 80, 160), line=ln(8)),
        sp("!!round", (40, 280, 80, 160), line=ln(8)),
        sp("!!dash", (480, 40, 80, 50), line=ln(8, dash="dash")),
        sp("!!turned", (560, 300, 80, 160), line=ln(8)),
    ], [
        sp("!!flat", (40, 40, 320, 80), line=ln(8)),
        sp("!!round", (40, 280, 320, 80), geometry="ellipse", line=ln(8)),
        sp("!!dash", (480, 40, 240, 150), line=ln(8, dash="dash")),
        sp("!!turned", (560, 300, 320, 80), line=ln(8), rot=90),
    ]),
    # Lines of two widths, one that comes and one that goes, in boxes that grow.
    ("two-widths", "byObject", [
        sp("!!wider", (40, 40, 80, 50), line=ln(4)),
        sp("!!comes", (360, 40, 80, 50)),
        sp("!!goes", (660, 40, 80, 50), line=ln(8)),
        sp("!!flat", (40, 280, 80, 160), line=ln(4)),
        sp("!!round", (480, 280, 80, 160), line=ln(4)),
    ], [
        sp("!!wider", (40, 40, 240, 150), line=ln(16)),
        sp("!!comes", (360, 40, 240, 150), line=ln(12)),
        sp("!!goes", (660, 40, 240, 150)),
        sp("!!flat", (40, 280, 320, 80), line=ln(16)),
        sp("!!round", (480, 280, 320, 80), geometry="ellipse", line=ln(16)),
    ]),
]


if __name__ == "__main__":
    write(sys.argv[1], PAIRS, still=7)
