"""Writes the deck of morphs whose boxes have no height or no width on one side (README.md 「Boxes without a
side」): lines, connectors and a rectangle. Every change is a pair of slides of its own, as in `kinds.py`,
whose elements it uses.

Usage: python3 -I flat.py <out.pptx>
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kinds import connector, ln, sp, write  # noqa: E402

PAIRS = [
    # A level and an upright line that lean on the next slide, and one that leans the whole way round.
    ("lines", "byObject", [
        connector("!!level", (60, 150, 320, 0), ln(8)),
        connector("!!upright", (480, 60, 0, 180), ln(8)),
        connector("!!across", (580, 420, 320, 0), ln(8)),
    ], [
        connector("!!level", (60, 60, 320, 180), ln(8)),
        connector("!!upright", (480, 60, 320, 180), ln(8)),
        connector("!!across", (740, 300, 0, 200), ln(8)),
    ]),
    # The same back.
    ("back", "byObject", [
        connector("!!level", (60, 60, 320, 180), ln(8)),
        connector("!!upright", (480, 60, 320, 180), ln(8)),
    ], [
        connector("!!level", (60, 150, 320, 0), ln(8)),
        connector("!!upright", (480, 60, 0, 180), ln(8)),
    ]),
    # Rectangles that open from a line and an ellipse beside a rectangle.
    ("boxes", "byObject", [
        sp("!!low", (60, 120, 320, 0), fill="E02020", line=ln(8)),
        sp("!!narrow", (640, 60, 0, 180), fill="E02020", line=ln(8)),
        sp("!!round", (60, 400, 320, 0), fill="E02020", line=ln(8)),
    ], [
        sp("!!low", (60, 40, 320, 160), fill="E02020", line=ln(8)),
        sp("!!narrow", (500, 60, 280, 180), fill="E02020", line=ln(8)),
        sp("!!round", (60, 320, 320, 160), geometry="ellipse", fill="E02020", line=ln(8)),
    ]),
]


if __name__ == "__main__":
    write(sys.argv[1], PAIRS, still=7)
