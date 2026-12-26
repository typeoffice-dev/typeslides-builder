"""Writes the deck of morphs that ask what an effect does while the outline that casts it changes its
form (README.md 「Casts」): shadows, glows, a reflection and a soft edge of a rectangle that becomes an
ellipse. One pair of slides, as in `kinds.py`, whose elements it uses.

Usage: python3 -I casts.py <out.pptx>
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kinds import GLOW, SHADOW, ln, sp, write  # noqa: E402
from parts import REFLECTION, SOFT  # noqa: E402

OTHER_SHADOW = (
    '<a:effectLst><a:outerShdw blurRad="0" dist="254000" dir="13500000" algn="br" rotWithShape="0"><a:srgbClr val="106010"/>'
    "</a:outerShdw></a:effectLst>"
)
OTHER_GLOW = '<a:effectLst><a:glow rad="127000"><a:srgbClr val="2020C0"/></a:glow></a:effectLst>'
INNER = (
    '<a:effectLst><a:innerShdw blurRad="0" dist="190500" dir="2700000"><a:srgbClr val="101080"/></a:innerShdw></a:effectLst>'
)

# (name, what the outgoing element adds, what the incoming one adds)
PAIRS = [
    ("!!shadow", {"effects": SHADOW}, {"effects": SHADOW}),
    ("!!shadows", {"effects": SHADOW}, {"effects": OTHER_SHADOW}),
    ("!!glows", {"effects": GLOW}, {"effects": OTHER_GLOW}),
    ("!!comes", {}, {"effects": GLOW}),
    ("!!reflected", {"effects": REFLECTION}, {"effects": REFLECTION}),
    ("!!soft", {"effects": SOFT}, {"effects": SOFT}),
    ("!!inner", {"effects": INNER}, {"effects": INNER}),
    ("!!clear", {"effects": SHADOW, "fill": None, "line": ln(6)}, {"effects": SHADOW, "fill": None, "line": ln(6)}),
]


def side(which):
    forms = [((160, 100), "rect"), ((180, 130), "ellipse")]
    (w, h), geometry = forms[which]
    return [
        sp(row[0], (30 + 235 * (i % 4), 50 + 260 * (i // 4), w, h), geometry=geometry, **row[1 + which])
        for i, row in enumerate(PAIRS)
    ]


if __name__ == "__main__":
    write(sys.argv[1], [("casts", "byObject", side(0), side(1))], still=7)
