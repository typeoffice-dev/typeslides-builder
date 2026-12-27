"""Writes mirrored-text.pptx and cases.json into <out-dir>: where the words of a mirrored shape stand.

A preset states the rectangle its text lies in, off the middle of the box for a right triangle, a
callout and a rectangle with one corner cut; a custom geometry states its own. Each slide holds one such shape four times, as it is
and with `flipH`, `flipV` and both, its words in one corner of the text rectangle: the first and the
last corner tell the rectangle apart. cases.json holds the box, the mirrorings and the names of the
words, by which read.py finds them in PowerPoint's PDF export.

Usage: python3 -I make_deck.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
E = 12700
SIZE = (150, 100)
FLIPS = ("", ' flipH="1"', ' flipV="1"', ' flipH="1" flipV="1"')
NAMES = ("Ha", "Hb", "Hc", "Hd")
PRESETS = ("rtTriangle", "rightArrowCallout", "snip1Rect")
# A box whose text rectangle is its left quarter's upper half.
OWN = (
    '<a:custGeom><a:avLst/><a:gdLst><a:gd name="q" fmla="*/ w 1 4"/></a:gdLst><a:ahLst/><a:cxnLst/>'
    '<a:rect l="0" t="0" r="q" b="vc"/><a:pathLst><a:path w="1" h="1"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>'
    '<a:lnTo><a:pt x="1" y="0"/></a:lnTo><a:lnTo><a:pt x="1" y="1"/></a:lnTo><a:lnTo><a:pt x="0" y="1"/></a:lnTo>'
    "<a:close/></a:path></a:pathLst></a:custGeom>"
)


def place_of(k):
    """The corner of the box of the shape in the `k`th mirroring."""
    return 20 + 175 * k, 150


def preset(name):
    return f'<a:prstGeom prst="{name}"><a:avLst/></a:prstGeom>'


def frame(x, y, w, h, turn, tag="a:xfrm", inner=""):
    x, y, w, h = (round(v * E) for v in (x, y, w, h))
    return f'<{tag}{turn}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/>{inner}</{tag}>'


def words(text, last, insets, body):
    left, top, right, foot = (round(v * E) for v in insets)
    return (
        f'<p:txBody><a:bodyPr wrap="square" lIns="{left}" tIns="{top}" rIns="{right}" bIns="{foot}" '
        f'anchor="{"b" if last else "t"}"{body}><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p><a:pPr algn="{"r" if last else "l"}"/>'
        '<a:r><a:rPr lang="en-US" sz="1200"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Arial"/></a:rPr>'
        f"<a:t>{text}</a:t></a:r></a:p></p:txBody>"
    )


def shape(ident, xfrm, geometry, text):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{ident}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm}{geometry}'
        '<a:solidFill><a:srgbClr val="DDE6F4"/></a:solidFill><a:ln w="6350"><a:solidFill><a:srgbClr val="808080"/></a:solidFill></a:ln>'
        f"</p:spPr>{text}</p:sp>"
    )


def four(geometry, rot=0, last=False, insets=(0, 0, 0, 0), body="", grouped=False, long=False):
    """The shape in its four mirrorings; `grouped` mirrors a group round each instead of the shape."""
    out = []
    for k, flip in enumerate(FLIPS):
        x, y = place_of(k)
        turn = (f' rot="{round(rot * 60000)}"' if rot else "") + flip
        text = words(NAMES[k] * (20 if long else 1), last, insets, body)
        if long:
            text = text.replace('wrap="square"', 'wrap="none"')
        if grouped:
            x_, y_, w, h = (round(v * E) for v in (x, y, *SIZE))
            child = f'<a:chOff x="{x_}" y="{y_}"/><a:chExt cx="{w}" cy="{h}"/>'
            out.append(
                f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{20 + k}" name="group {k}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
                f"<p:grpSpPr>{frame(x, y, *SIZE, turn, inner=child)}</p:grpSpPr>"
                f"{shape(2 + k, frame(x, y, *SIZE, ''), geometry, text)}</p:grpSp>"
            )
        else:
            out.append(shape(2 + k, frame(x, y, *SIZE, turn), geometry, text))
    return "".join(out)


def cases():
    out = []

    def add(name, geometry, **given):
        for last in (False, True):
            stated = {"name": name, "last": last, "size": SIZE, "corners": [place_of(k) for k in range(4)], "rot": given.get("rot", 0), "words": NAMES}
            out.append((stated, four(geometry, last=last, **given)))

    for name in PRESETS:
        for rot in (0, 90, 30):
            add(f"{name}, turned by {rot}", preset(name), rot=rot)
    add("rtTriangle, insets of 20 and 10 pt at its left and top", preset("rtTriangle"), insets=(20, 10, 0, 0))
    add("rtTriangle, the body upright", preset("rtTriangle"), rot=90, body=' upright="1"')
    add("rtTriangle, the body turned by 90", preset("rtTriangle"), body=' rot="5400000"')
    add("rtTriangle, vertical words", preset("rtTriangle"), body=' vert="vert"')
    add("rtTriangle in a mirrored group", preset("rtTriangle"), grouped=True)
    add("a text rectangle of its own", OWN)
    add("rtTriangle, a long line cut off", preset("rtTriangle"), insets=(10, 0, 10, 0), body=' horzOverflow="clip"', long=True)
    return out


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    made = cases()
    slides = [Slide(slide_xml(tree), relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))) for _, tree in made]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "mirrored-text.pptx"), slides)
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump([{"slide": n, **stated} for n, (stated, _) in enumerate(made, 1)], f, indent=1)


if __name__ == "__main__":
    main()
