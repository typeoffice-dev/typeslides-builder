"""Writes the decks the on-screen shape-editing readings drive (drive.py) into <out dir>.

Every slide is 10 by 7.5 in and carries two magenta markers (MarkTL, MarkBR) at known places, which
drive.py finds in a capture of the document window to map slide inches to screen points.

- fg-merge: one slide per merge (union, combine, fragment, intersect, subtract), each holding the
  rectangle "A" (2, 2)-(5, 4.5) in, blue, and over it the ellipse "B" (4, 3)-(7, 5.5) in, orange.
- fg-points: one shape per slide whose points are edited: an ellipse, a rounded rectangle, a
  rectangle, and a custom geometry ("Custom") with one vertex whose handles lie on one line at
  different lengths, one whose handles lie on one line at equal lengths and one whose handles do not.
- fg-kinds: a custom geometry whose three vertices have handles on one line at equal lengths
  (horizontal), at different lengths (horizontal) and at equal lengths (diagonal).
- fg-warp: a text box warped `textArchUp` and one warped `textWave1`, each 4 by 2 in.
- fg-crop: a 4 by 2 in picture of a 400 by 400 px image on each of two slides.
- fg-freeform: four empty slides to draw on.
- fg-strokes: one empty slide per entry of STROKES.

Usage: python3 -I make_screen_decks.py <out dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/vector-metafile.pptx"
EMU_PER_IN = 914400
MARKERS = {"MarkTL": (0.2, 0.2), "MarkBR": (9.5, 7.0)}
MARK_SIDE = 0.3
# Strokes for reading which runs PowerPoint writes as lines: (length, bulge), both in screen
# points at fit zoom; a stroke is a horizontal run whose middle bulges up by `bulge`, a circular
# arc through its ends, every sample on a whole screen point (PowerPoint receives the pointer on
# whole points, so a bulge under one point does not reach it).
STROKES = [(length, bulge) for length in (50, 100, 200) for bulge in (0, 1, 2, 3, 4)]
MERGES = ["union", "combine", "fragment", "intersect", "subtract"]


def e(v):
    return round(v * EMU_PER_IN)


def xfrm(x, y, w, h):
    return f'<a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def sp(sid, name, box, geometry, fill, line="<a:ln><a:noFill/></a:ln>", text=""):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f"<p:spPr>{xfrm(*box)}{geometry}{fill}{line}</p:spPr>{text}</p:sp>"
    )


def prst(name):
    return f'<a:prstGeom prst="{name}"><a:avLst/></a:prstGeom>'


def markers():
    return "".join(
        sp(90 + i, name, (x, y, MARK_SIDE, MARK_SIDE), prst("rect"), solid("FF00FF"))
        for i, (name, (x, y)) in enumerate(MARKERS.items())
    )


RELS = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"))


def deck(out, name, trees, rels=RELS, media=None):
    slides = [Slide(slide_xml(markers() + tree), rels, media or {}) for tree in trees]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"), slides)


def merge_deck(out):
    pair = sp(2, "A", (2, 2, 3, 2.5), prst("rect"), solid("4472C4")) + sp(
        3, "B", (4, 3, 3, 2.5), prst("ellipse"), solid("ED7D31")
    )
    deck(out, "fg-merge", [pair] * len(MERGES))


# A custom geometry in a 3 by 2 in box, path units 300 by 200: vertex 1 straight (collinear handles
# of lengths 60 and 30), vertex 2 smooth (collinear, both 40), vertex 3 a corner (handles at a
# right angle).
CUSTOM = (
    '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/>'
    '<a:pathLst><a:path w="300" h="200">'
    '<a:moveTo><a:pt x="0" y="200"/></a:moveTo>'
    '<a:cubicBezTo><a:pt x="0" y="140"/><a:pt x="40" y="40"/><a:pt x="100" y="40"/></a:cubicBezTo>'
    '<a:cubicBezTo><a:pt x="130" y="40"/><a:pt x="160" y="0"/><a:pt x="200" y="0"/></a:cubicBezTo>'
    '<a:cubicBezTo><a:pt x="240" y="0"/><a:pt x="300" y="60"/><a:pt x="300" y="100"/></a:cubicBezTo>'
    '<a:cubicBezTo><a:pt x="340" y="100"/><a:pt x="300" y="200"/><a:pt x="300" y="200"/></a:cubicBezTo>'
    "<a:close/></a:path></a:pathLst></a:custGeom>"
)


def points_deck(out):
    line = '<a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>'
    trees = [
        sp(2, "Ellipse", (3, 2, 4, 3), prst("ellipse"), solid("9DC3E6"), line),
        sp(2, "Rounded", (3, 2, 4, 3), prst("roundRect"), solid("9DC3E6"), line),
        sp(2, "Rect", (3, 2, 4, 3), prst("rect"), solid("9DC3E6"), line),
        sp(2, "Custom", (3, 2, 3, 2), CUSTOM, solid("9DC3E6"), line),
    ]
    deck(out, "fg-points", trees)


# A custom geometry in a 6 by 2 in box, path units 600 by 200: vertex 1 (100, 100) with handles
# along one horizontal line at equal lengths (50), vertex 2 (250, 50) along one horizontal line at
# 50 and 80, vertex 3 (400, 100) along one diagonal at equal lengths.
KINDS = (
    '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/>'
    '<a:pathLst><a:path w="600" h="200">'
    '<a:moveTo><a:pt x="0" y="200"/></a:moveTo>'
    '<a:cubicBezTo><a:pt x="0" y="100"/><a:pt x="50" y="100"/><a:pt x="100" y="100"/></a:cubicBezTo>'
    '<a:cubicBezTo><a:pt x="150" y="100"/><a:pt x="200" y="50"/><a:pt x="250" y="50"/></a:cubicBezTo>'
    '<a:cubicBezTo><a:pt x="330" y="50"/><a:pt x="370" y="70"/><a:pt x="400" y="100"/></a:cubicBezTo>'
    '<a:cubicBezTo><a:pt x="430" y="130"/><a:pt x="600" y="200"/><a:pt x="600" y="200"/></a:cubicBezTo>'
    "<a:close/></a:path></a:pathLst></a:custGeom>"
)


def kinds_deck(out):
    line = '<a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>'
    deck(out, "fg-kinds", [sp(2, "Kinds", (2, 2, 6, 2), KINDS, solid("9DC3E6"), line)])


def warp_text(prst_name):
    return (
        f'<p:txBody><a:bodyPr wrap="none"><a:prstTxWarp prst="{prst_name}"><a:avLst/></a:prstTxWarp>'
        '</a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="4000"><a:solidFill>'
        '<a:srgbClr val="000000"/></a:solidFill></a:rPr><a:t>Warped words</a:t></a:r></a:p></p:txBody>'
    )


def warp_deck(out):
    trees = [
        sp(2, "Arch", (3, 2.5, 4, 2), prst("rect"), "<a:noFill/>", text=warp_text("textArchUp")),
        sp(2, "Wave", (3, 2.5, 4, 2), prst("rect"), "<a:noFill/>", text=warp_text("textWave1")),
    ]
    deck(out, "fg-warp", trees)


def crop_deck(out):
    image = png(400, 400, lambda x, y: (255 * x // 399, 255 * y // 399, 0))
    rels = relationships(
        ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"),
        ("rIdPicture", IMAGE_REL, "../media/coded.png"),
    )
    pic = (
        '<p:pic><p:nvPicPr><p:cNvPr id="2" name="Picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        '<p:blipFill><a:blip r:embed="rIdPicture"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(3, 2.5, 4, 2)}{prst("rect")}</p:spPr></p:pic>'
    )
    deck(out, "fg-crop", [pic, pic], rels, {"coded.png": image})


def freeform_deck(out):
    deck(out, "fg-freeform", ["", "", "", ""])
    deck(out, "fg-strokes", [""] * len(STROKES))


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    merge_deck(out)
    points_deck(out)
    kinds_deck(out)
    warp_deck(out)
    crop_deck(out)
    freeform_deck(out)


if __name__ == "__main__":
    main()
