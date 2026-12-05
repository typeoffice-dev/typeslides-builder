"""Writes the wipe-lines probe deck (README.md): one slide a (shape, direction) pair, each with a
black 10 pt line, a vertical line, or a point (a shape with no width and no height) wiped in by
one click, and a box wiped in the same way as the control.

Usage: python3 -I make_deck.py <out.pptx>; also writes <out>.json, the cases the reader checks.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
sys.path.insert(0, os.path.join(HERE, "..", "playback"))

from probe_deck import Slide, relationships, write_deck, xfrm, LAYOUT_REL  # noqa: E402
import make_deck as playback  # noqa: E402

# Wipe's direction names, preset subtypes and filter names (PowerPoint's own timing XML).
DIRECTIONS = [("left", 8), ("right", 2), ("up", 1), ("down", 4)]
LINE_WIDTH = 10 * 12700
DURATION = 2000
# Each slide's background, which the reader names a frame's slide by: light, and far apart.
BACKGROUNDS = [
    "F4C7C7", "C7F4C7", "C7C7F4", "F4F4C7", "C7F4F4", "F4C7F4", "FFE0B0", "B0FFE0",
    "E0B0FF", "E0FFB0", "B0E0FF", "FFB0E0", "D8D8D8", "F0D0D0", "D0F0D0", "D0D0F0", "F0F0D0", "D0F0F0",
    "F0D0F0", "E8C8A8", "A8E8C8", "C8A8E8", "E8E8A8", "A8C8E8", "E8A8C8", "C0C0C0", "FFD0A0", "A0FFD0",
    "D0A0FF", "FFFFB0", "B0B0FF",
]


def line(spid, box):
    x, y, w, h = box
    return (
        f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{spid}" name="line"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
        f'<p:spPr>{xfrm(x, y, w, h)}<a:prstGeom prst="line"><a:avLst/></a:prstGeom>'
        f'<a:ln w="{LINE_WIDTH}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr></p:cxnSp>'
    )


def box(spid, box):
    return playback.rect(spid, "box", box, "000000")


def effect(ctn, spid, dur, node_type, filt, preset, subtype, leaving=False):
    """An entrance (or, `leaving`, an exit) through the filter `filt`."""
    if leaving:
        return (
            f'<p:par><p:cTn id="{ctn}" presetID="{preset}" presetClass="exit" presetSubtype="{subtype}" fill="hold" '
            f'nodeType="{node_type}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
            f'<p:animEffect transition="out" filter="{filt}"><p:cBhvr><p:cTn id="{ctn + 1}" dur="{dur}"/>'
            f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect>'
            f'<p:set><p:cBhvr><p:cTn id="{ctn + 2}" dur="1" fill="hold"><p:stCondLst><p:cond delay="{dur - 1}"/>'
            f'</p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst>'
            '<p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="hidden"/>'
            '</p:to></p:set></p:childTnLst></p:cTn></p:par>'
        )
    return (
        f'<p:par><p:cTn id="{ctn}" presetID="{preset}" presetClass="entr" presetSubtype="{subtype}" fill="hold" '
        f'nodeType="{node_type}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f"{playback.visible(ctn + 1, spid)}"
        f'<p:animEffect transition="in" filter="{filt}"><p:cBhvr><p:cTn id="{ctn + 2}" dur="{dur}"/>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>'
    )


# Shapes in points on the 960 x 540 pt slide: a horizontal line, a vertical line, a point.
SHAPES = [
    ("hline", lambda: line(2, (280, 270, 400, 0))),
    ("vline", lambda: line(2, (480, 120, 0, 300))),
    ("point", lambda: line(2, (480, 270, 0, 0))),
    ("box", lambda: box(2, (280, 170, 400, 200))),
]


# The other filters that stretch a texture over the box (`filter` string, preset id, subtype), run
# over the two lines, and the wipe leaving.
OTHERS = [
    ("dissolve", "dissolve", 9, 0, False),
    ("randombar", "randombar(horizontal)", 14, 10, False),
    ("split", "barn(inVertical)", 16, 21, False),
    ("wheel1", "wheel(1)", 21, 1, False),
    ("wipeout-left", "wipe(left)", 22, 8, True),
    ("wipeout-down", "wipe(down)", 22, 4, True),
]


def cases():
    out = []
    for shape, tree in SHAPES:
        for direction, subtype in DIRECTIONS:
            if shape == "box" and direction != "left":
                continue
            out.append((f"{shape}-{direction}", tree(), f"wipe({direction})", 22, subtype, False))
    for shape, tree in SHAPES[:2]:
        for name, filt, preset, subtype, leaving in OTHERS:
            out.append((f"{shape}-{name}", tree(), filt, preset, subtype, leaving))
    return out


def main(path):
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    rows = cases()
    slides = []
    for i, (name, tree, filt, preset, subtype, leaving) in enumerate(rows):
        timing = playback.timing([[(0, [lambda n, f=filt, p=preset, s=subtype, l=leaving: effect(n, 2, DURATION, "clickEffect", f, p, s, l)])]])
        slides.append(Slide(playback.slide(tree, BACKGROUNDS[i], '<p:transition advClick="0" advTm="5000"/>', timing), rels))
    write_deck(playback.BASE, path, slides)
    with open(os.path.splitext(path)[0] + ".json", "w") as f:
        json.dump({"slides": [r[0] for r in rows], "backgrounds": BACKGROUNDS[: len(rows)], "duration_ms": DURATION}, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
