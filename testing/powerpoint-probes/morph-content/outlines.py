"""Writes the deck of morphs between outlines of different build (README.md 「Outlines」): each slide
holds the same six boxes in the same places, every one of them another shape than on the slide before,
and comes in by a morph. The boxes neither move nor change their size or colour, so a frame shows the
outline between the two alone. With `counts` the boxes hold regular polygons of 3 to 130 corners, from
which the place on one outline that each corner of the other goes to is read; with `contours` shapes of
several contours, of several paths, of open contours and with an outline of their own.

Usage: python3 -I outlines.py <out.pptx> [counts|contours]
"""

import json
import math
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import LAYOUT_REL, Slide, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"'
)
MORPH_MS, STAY = 2000, 400
BOXES = [(30 + 310 * (i % 3), 20 + 260 * (i // 3), 280, 240) for i in range(6)]
BACKGROUNDS = ("C0C8D0", "D0C8C0", "C0D0C0", "D0C0D0", "D0D0C0", "C0D0D0")


# Stands behind a geometry whose shape has an outline of 12 pt in a colour of its own.
LINED = "<!-- lined -->"


def preset(name, *values):
    guides = "".join(f'<a:gd name="{guide}" fmla="val {value}"/>' for guide, value in values)
    return f'<a:prstGeom prst="{name}"><a:avLst>{guides}</a:avLst></a:prstGeom>'


def drawn(*contours, closed=True, line=False):
    """A shape of its own points in a square of 1000: each contour a list of `(x, y)` joined by lines, a
    curve where an entry holds three points."""
    path = ""
    for contour in contours:
        for i, entry in enumerate(contour):
            points = entry if isinstance(entry[0], tuple) else (entry,)
            body = "".join(f'<a:pt x="{x}" y="{y}"/>' for x, y in points)
            kind = "moveTo" if i == 0 else "cubicBezTo" if len(points) == 3 else "lnTo"
            path += f"<a:{kind}>{body}</a:{kind}>"
        path += "<a:close/>" if closed else ""
    return (
        '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>'
        f'<a:path w="1000" h="1000">{path}</a:path></a:pathLst></a:custGeom>' + (LINED if line else "")
    )


SQUARE = [(0, 0), (1000, 0), (1000, 1000), (0, 1000)]
# The same square with four more points on its top edge, and one that starts at its lower right corner.
CROWDED = [(0, 0), (200, 0), (400, 0), (600, 0), (800, 0), (1000, 0), (1000, 1000), (0, 1000)]
TURNED = [(1000, 1000), (0, 1000), (0, 0), (1000, 0)]
REVERSED = [(0, 0), (0, 1000), (1000, 1000), (1000, 0)]
TRIANGLE = [(500, 0), (1000, 1000), (0, 1000)]
# A square whose top edge is one curve with its handles near the left end.
CURVED = [(0, 0), ((100, 0), (200, 0), (1000, 0)), (1000, 1000), (0, 1000)]


def small(contour, x, y, size=0.4):
    return [(int(x + size * px), int(y + size * py)) for px, py in contour]


# What each box holds on each slide in turn.
SLIDES = [
    ("start", [
        preset("rect"), drawn(SQUARE), preset("rect"), preset("roundRect", ("adj", 16667)), drawn(SQUARE), preset("ellipse"),
    ]),
    ("points", [
        preset("ellipse"), drawn(CROWDED), preset("roundRect", ("adj", 25000)), preset("ellipse"), drawn(TURNED), preset("triangle"),
    ]),
    ("rounded", [
        preset("roundRect", ("adj", 25000)), drawn(TRIANGLE), preset("roundRect", ("adj", 50000)), preset("triangle"), drawn(REVERSED),
        preset("star5"),
    ]),
    ("curved", [
        preset("octagon"), drawn(CROWDED), drawn(CURVED), preset("snip1Rect"), drawn(SQUARE), preset("plus"),
    ]),
    # One contour against two, two against two, two against three, and one against none.
    ("contours", [
        preset("donut"), drawn(small(SQUARE, 0, 0), small(SQUARE, 600, 600)), preset("line"), preset("frame"), drawn(SQUARE, small(REVERSED, 300, 300)),
        preset("can"),
    ]),
    ("contours-more", [
        preset("rect"), drawn(small(TRIANGLE, 600, 600), small(TRIANGLE, 0, 0)), preset("rect"), preset("donut"),
        drawn(small(SQUARE, 0, 0), small(SQUARE, 600, 0), small(SQUARE, 300, 600)), preset("cube"),
    ]),
]


# The corners of the polygon each box holds on each slide in turn; a count with `+` closes its outline with
# a line of its own besides.
COUNTS = (
    ("start", 3, 4, 3, 5, 6, 4), ("a", 4, 8, 6, 10, 9, "4+"), ("b", 5, 16, 3, 5, 6, 8), ("c", 6, 4, 7, 11, 9, "8+"),
    ("d", 7, 12, 3, 5, 12, "4+"), ("e", 8, 4, 8, 12, 9, 3), ("f", 9, 6, 3, 7, 12, "3+"), ("g", 10, 4, 9, 14, 8, 6),
    ("h", 11, 5, 3, 7, 12, "6+"), ("i", 12, 4, 10, 16, 5, 12),
    ("j", 70, 130, 40, 64, 61, 45), ("k", 4, 8, 7, 3, 70, 30),
)


HOLE, SECOND, THIRD = small(REVERSED, 100, 100, 0.3), small(REVERSED, 600, 100, 0.3), small(REVERSED, 100, 600, 0.3)
APART = small(SQUARE, 0, 0), small(SQUARE, 600, 600)
CONTOURS = [
    ("start", [
        drawn(SQUARE, HOLE), drawn(SQUARE, small(SQUARE, 100, 500, 0.4)), drawn(*APART), preset("can", ("adj", 25000)),
        drawn(SQUARE, closed=False), preset("rect") + LINED,
    ]),
    ("a", [
        drawn(SQUARE, HOLE, SECOND), drawn(SQUARE), drawn(small(SQUARE, 600, 0), small(SQUARE, 0, 600)), preset("can", ("adj", 50000)),
        drawn(TRIANGLE), preset("ellipse") + LINED,
    ]),
    ("b", [
        drawn(SQUARE, HOLE, SECOND, THIRD), drawn(small(REVERSED, 100, 500, 0.4), SQUARE), drawn(*APART, small(SQUARE, 600, 0)),
        preset("cube", ("adj", 25000)), drawn(CROWDED[:7], closed=False), preset("donut", ("adj", 25000)) + LINED,
    ]),
    ("c", [
        drawn(SQUARE), drawn(SQUARE), drawn(small(TRIANGLE, 0, 0), small(TRIANGLE, 600, 600), small(TRIANGLE, 600, 0)),
        preset("cube", ("adj", 50000)), drawn(SQUARE[:3], closed=False), preset("rect") + LINED,
    ]),
    ("d", [
        drawn(SQUARE, HOLE, SECOND), drawn(SQUARE, [(100, 100), (100, 900), (400, 900)]), drawn(SQUARE), preset("bevel", ("adj", 12500)),
        drawn(TURNED[:3], closed=False), preset("can", ("adj", 25000)) + LINED,
    ]),
    ("e", [
        drawn(SQUARE, small(REVERSED, 100, 100, 0.8), small(SQUARE, 300, 300, 0.4)), drawn(TRIANGLE), drawn(*APART), preset("bevel", ("adj", 25000)),
        drawn(SQUARE[:3], closed=False, line=True), preset("can", ("adj", 50000)) + LINED,
    ]),
    ("f", [
        drawn(SQUARE, HOLE), preset("donut", ("adj", 10000)), drawn(SQUARE, HOLE), preset("rect"),
        drawn(CROWDED[:7], closed=False, line=True), preset("ellipse") + LINED,
    ]),
    ("g", [
        drawn(small(SQUARE, 0, 0), small(SQUARE, 600, 600), small(REVERSED, 100, 100, 0.2)), preset("blockArc"), drawn(*APART), preset("can", ("adj", 25000)),
        drawn(SQUARE, line=True), drawn(*APART) + LINED,
    ]),
]


def polygon(corners):
    """A regular polygon from the left end of its circle on, clockwise."""
    count = int(str(corners).rstrip("+"))
    points = [
        (round(5000 - 5000 * math.cos(2 * math.pi * k / count)), round(5000 - 5000 * math.sin(2 * math.pi * k / count)))
        for k in range(count)
    ]
    return drawn(points + points[:1] if str(corners).endswith("+") else points).replace('w="1000" h="1000"', 'w="10000" h="10000"')


def shape(i, geometry):
    line = '<a:solidFill><a:srgbClr val="202020"/></a:solidFill>' if 'prst="line"' in geometry else "<a:noFill/>"
    width = 25400
    if geometry.endswith(LINED):
        geometry, line, width = geometry[: -len(LINED)], '<a:solidFill><a:srgbClr val="B02020"/></a:solidFill>', 152400
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 2}" name="!!shape {i}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*BOXES[i])}{geometry}'
        f'<a:solidFill><a:srgbClr val="202020"/></a:solidFill><a:ln w="{width}">{line}</a:ln></p:spPr></p:sp>'
    )


def slide(i, shapes):
    stays = f'advClick="0" advTm="{STAY if i else 1000}"'
    comes = f"<p:transition {stays}/>"
    if i:
        comes = (
            '<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">'
            '<mc:Choice xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" Requires="p159">'
            f'<p:transition spd="slow" {stays} p14:dur="{MORPH_MS}"><p159:morph option="byObject"/></p:transition></mc:Choice>'
            f'<mc:Fallback><p:transition spd="slow" {stays}><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>'
        )
    back = f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{BACKGROUNDS[i % len(BACKGROUNDS)]}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<p:sld {NS}><p:cSld>{back}<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f"<p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{comes}</p:sld>"
    )


def main(path, asked):
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    made = SLIDES
    if "counts" in asked:
        made = [(name, [polygon(count) for count in counts]) for name, *counts in COUNTS]
    if "contours" in asked:
        made = CONTOURS
    slides = [
        Slide(slide(i, "".join(shape(k, geometry) for k, geometry in enumerate(shapes))), rels)
        for i, (_, shapes) in enumerate(made)
    ]
    write_deck(BASE, path, slides)
    plan = [
        {"name": name, "background": BACKGROUNDS[i % len(BACKGROUNDS)], "transition_ms": MORPH_MS if i else None, "steps": []}
        for i, (name, _) in enumerate(made)
    ]
    with open(re.sub(r"\.pptx$", ".json", path), "w", encoding="utf-8") as f:
        json.dump({"slides": plan}, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
