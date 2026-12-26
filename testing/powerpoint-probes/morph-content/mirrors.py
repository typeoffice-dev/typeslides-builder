"""Writes the deck of morphs between two mirrored forms of one shape (README.md 「Parts」): which way a
shape turns over when the outgoing slide is the one that mirrors it, and when both mirror it another
way. One pair of slides, as in `kinds.py`, whose elements it uses.

Usage: python3 -I mirrors.py <out.pptx>
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kinds import write  # noqa: E402
from parts import mirrored  # noqa: E402

# The mirroring of each shape on the outgoing slide and on the incoming one.
WAYS = [("h", ""), ("v", ""), ("hv", ""), ("h", "v"), ("v", "h"), ("h", "hv"), ("v", "hv"), ("hv", "h"), ("hv", "v")]


def side(which):
    return [
        mirrored(f"!!{a or 'n'}-{b or 'n'}", (80 + 320 * (i % 3), 40 + 180 * (i // 3), 160, 100), (a, b)[which])
        for i, (a, b) in enumerate(WAYS)
    ]


if __name__ == "__main__":
    write(sys.argv[1], [("mirrors", "byObject", side(0), side(1))], still=7)
