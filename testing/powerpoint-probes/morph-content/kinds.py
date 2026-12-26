"""Writes the deck of morphs that ask what a pair may be and how each part of it changes (README.md
「Kinds」): lines, text, elements of different kinds, pictures and effects. Every change is a pair of
slides of its own, the first entered by a cut and the second by a 2 s morph by object, as in
`testing/vrt/playback/make_deck.py`, whose shapes and pictures it uses.

Usage: python3 -I kinds.py <out.pptx>
"""

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
sys.path.insert(0, os.path.join(HERE, "..", "..", "vrt", "playback"))

import make_deck as vrt  # noqa: E402
from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, png, relationships, write_deck, xfrm  # noqa: E402

# Two marks on clear ground, a disc and a cross, whose rims cross each other.
MARKS = {
    "disc.png": lambda x, y: (224, 32, 32, 255) if (x - 80) ** 2 + (y - 80) ** 2 < 60**2 else (0, 0, 0, 0),
    "cross.png": lambda x, y: (32, 64, 224, 255) if abs(x - 80) < 20 or abs(y - 80) < 20 else (0, 0, 0, 0),
}
IMAGES = {**{name: vrt.quarters(colours) for name, colours in vrt.IMAGES.items()},
          **{name: png(160, 160, pixel, clear=True) for name, pixel in MARKS.items()}}
NAMES = sorted(IMAGES)


def ln(width, colour="202020", dash=None):
    """A line of `width` points."""
    dashed = f'<a:prstDash val="{dash}"/>' if dash else ""
    return f'<a:ln w="{round(width * 12700)}"><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>{dashed}</a:ln>'


def body(text, size=24, anchor="ctr", align="ctr", wrap="square", colour="202020"):
    return (
        f'<p:txBody><a:bodyPr wrap="{wrap}" lIns="0" tIns="0" rIns="0" bIns="0" anchor="{anchor}"><a:noAutofit/></a:bodyPr>'
        f'<a:lstStyle/><a:p><a:pPr algn="{align}"/><a:r><a:rPr lang="en-US" sz="{size * 100}" b="1"><a:solidFill>'
        f'<a:srgbClr val="{colour}"/></a:solidFill><a:latin typeface="Arial"/></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody>'
    )


def sp(name, box, fill="F0F0F0", line="<a:ln><a:noFill/></a:ln>", text="", rot=0, geometry="rect", effects="", at=None):
    """A shape; `fill` a colour, a whole fill element or None."""
    paint = "<a:noFill/>" if fill is None else fill if fill.startswith("<") else f'<a:solidFill><a:srgbClr val="{fill}"/></a:solidFill>'
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{{id}}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{at or vrt.turned(box, rot)}'
        f'<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom>{paint}{line}{effects}</p:spPr>{text}</p:sp>'
    )


def blip(tag, image, crop="", inner="", stretch="<a:fillRect/>"):
    return (
        f'<{tag}><a:blip r:embed="rIdImage{NAMES.index(image)}">{inner}</a:blip>{crop}<a:stretch>{stretch}</a:stretch></{tag}>'
    )


def pic(name, box, image, crop="", inner="", line="", rot=0, flip="", geometry="rect"):
    place = vrt.turned(box, rot).replace("<a:xfrm", f"<a:xfrm{flip}", 1)
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{{id}}" name="{name}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>{blip("p:blipFill", image, crop, inner)}'
        f'<p:spPr>{place}<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom>{line}</p:spPr></p:pic>'
    )


def group(name, box, *children):
    x, y, w, h = (round(v * 12700) for v in box)
    return (
        f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{{id}}" name="{name}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm>'
        f'<a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="{x}" y="{y}"/><a:chExt cx="{w}" cy="{h}"/></a:xfrm></p:grpSpPr>'
        f'{"".join(children)}</p:grpSp>'
    )


def connector(name, box, line):
    return (
        f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{{id}}" name="{name}"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>{xfrm(*box)}'
        f'<a:prstGeom prst="line"><a:avLst/></a:prstGeom>{line}</p:spPr></p:cxnSp>'
    )


def table(name, box, *colours):
    """A table of one row, a cell for each colour."""
    x, y, w, h = (round(v * 12700) for v in box)
    each = w // len(colours)
    cells = "".join(
        "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></a:txBody><a:tcPr><a:solidFill>"
        f'<a:srgbClr val="{c}"/></a:solidFill></a:tcPr></a:tc>' for c in colours
    )
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{{id}}" name="{name}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'<p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></p:xfrm><a:graphic>'
        '<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/><a:tblGrid>'
        f'{f"<a:gridCol w={chr(34)}{each}{chr(34)}/>" * len(colours)}</a:tblGrid><a:tr h="{h}">{cells}</a:tr></a:tbl></a:graphicData>'
        "</a:graphic></p:graphicFrame>"
    )


QUARTER = '<a:srcRect r="50000" b="50000"/>'
SHADOW = (
    '<a:effectLst><a:outerShdw blurRad="0" dist="254000" dir="2700000" algn="tl" rotWithShape="0"><a:srgbClr val="101080"/>'
    "</a:outerShdw></a:effectLst>"
)
GLOW = '<a:effectLst><a:glow rad="254000"><a:srgbClr val="C02020"/></a:glow></a:effectLst>'
GRAY = '<a:grayscl/>'

# (name, outgoing shapes, incoming shapes)
PAIRS = [
    # The width of a line in one place, the line of a box that grows, a dash, a line that comes, and
    # the line around a picture that grows.
    ("lines", [
        sp("!!width", (40, 40, 160, 100), line=ln(2)),
        sp("!!grown", (260, 40, 80, 50), line=ln(8)),
        sp("!!dash", (40, 220, 160, 100), line=ln(8, dash="dash")),
        sp("!!comes", (40, 400, 160, 100)),
        pic("!!framed", (600, 40, 80, 54), "one.png", line=ln(8)),
    ], [
        sp("!!width", (40, 40, 160, 100), line=ln(20)),
        sp("!!grown", (260, 40, 240, 150), line=ln(8)),
        sp("!!dash", (40, 220, 160, 100), line=ln(8)),
        sp("!!comes", (40, 400, 160, 100), line=ln(12)),
        pic("!!framed", (600, 40, 240, 160), "one.png", line=ln(8)),
    ]),
    # A box that grows around its text, a text that grows in its box, one that turns, one whose lines
    # break elsewhere, and one that moves from the top of its box to the bottom.
    ("text", [
        sp("!!box", (40, 40, 120, 60), text=body("HHHH")),
        sp("!!size", (400, 40, 300, 100), text=body("HHHH", 16)),
        sp("!!turn", (40, 260, 200, 60), text=body("HHHH")),
        sp("!!wrap", (400, 200, 300, 120), text=body("HHH HHH HHH")),
        sp("!!anchor", (740, 40, 160, 240), text=body("HHHH", anchor="t")),
    ], [
        sp("!!box", (40, 40, 320, 180), text=body("HHHH")),
        sp("!!size", (400, 40, 300, 100), text=body("HHHH", 48)),
        sp("!!turn", (40, 260, 200, 60), text=body("HHHH"), rot=90),
        sp("!!wrap", (400, 200, 120, 120), text=body("HHH HHH HHH")),
        sp("!!anchor", (740, 40, 160, 240), text=body("HHHH", anchor="b")),
    ]),
    # One name on elements of different kinds.
    ("kinds", [
        group("!!group", (40, 40, 200, 100), sp("a", (40, 40, 90, 100), "C02020"), sp("b", (150, 40, 90, 100), "2020C0")),
        connector("!!connector", (300, 40, 200, 100), ln(8)),
        table("!!table", (560, 40, 200, 60), "C02020", "2020C0"),
        group("!!groups", (40, 220, 200, 100), sp("a", (40, 220, 90, 100), "C02020"), sp("b", (150, 220, 90, 100), "2020C0")),
        pic("!!filled", (300, 220, 180, 120), "one.png"),
        table("!!tables", (560, 220, 200, 60), "C02020", "2020C0"),
        sp("!!nothing", (40, 400, 200, 100), None, text=body("HHHH")),
    ], [
        sp("!!group", (40, 40, 200, 100), "20A040"),
        sp("!!connector", (300, 40, 200, 100), "20A040"),
        sp("!!table", (560, 40, 200, 60), "20A040"),
        group("!!groups", (40, 220, 200, 100), sp("c", (40, 220, 200, 100), "20A040")),
        sp("!!filled", (300, 220, 180, 120), blip("a:blipFill", "one.png")),
        table("!!tables", (560, 220, 200, 60), "20A040", "E0C020", "101010"),
        sp("!!nothing", (40, 400, 200, 100), "20A040", geometry="ellipse"),
    ]),
    # Marks on clear ground, crops of two images, a mirrored picture, a cropped one that turns, a
    # recoloured one and a fill that leaves the rim of its shape free.
    ("pictures", [
        pic("!!marks", (40, 40, 160, 160), "disc.png"),
        pic("!!crops", (260, 40, 240, 160), "one.png", QUARTER),
        pic("!!mirrored", (560, 40, 240, 160), "one.png"),
        pic("!!turned", (40, 280, 240, 160), "one.png", QUARTER),
        pic("!!gray", (360, 280, 180, 120), "one.png"),
        sp("!!inset", (620, 280, 240, 160), blip("a:blipFill", "one.png")),
    ], [
        pic("!!marks", (40, 40, 160, 160), "cross.png"),
        pic("!!crops", (260, 40, 240, 160), "two.png"),
        pic("!!mirrored", (560, 40, 240, 160), "one.png", flip=' flipH="1"'),
        pic("!!turned", (40, 280, 240, 160), "one.png", rot=60),
        pic("!!gray", (360, 280, 180, 120), "one.png", inner=GRAY),
        sp("!!inset", (620, 280, 240, 160), blip("a:blipFill", "one.png", stretch='<a:fillRect l="25000" t="25000"/>')),
    ]),
    # Names of `!!` that stand on one slide only: a box of one colour and a picture of one image.
    ("alone", [
        sp("!!box", (40, 40, 160, 100), "C02020"),
        pic("!!image", (40, 300, 180, 120), "one.png"),
    ], [
        sp("!!other box", (700, 40, 160, 100), "C02020"),
        pic("!!other image", (700, 300, 180, 120), "one.png"),
    ]),
    # Two plain names, each on a picture and on an ellipse.
    ("plain", [
        pic("first", (40, 40, 180, 120), "one.png"),
        sp("second", (40, 300, 180, 120), "20A040", geometry="ellipse"),
    ], [
        sp("first", (700, 40, 180, 120), "20A040", geometry="ellipse"),
        pic("second", (700, 300, 180, 120), "one.png"),
    ]),
    # A shadow that comes and one that goes with a box that grows, a glow that goes, and a mirrored
    # and a flattened shape.
    ("effects", [
        sp("!!comes", (40, 40, 120, 80)),
        sp("!!grown", (260, 40, 80, 50), effects=SHADOW),
        sp("!!glow", (640, 60, 160, 100), effects=GLOW),
        sp("!!mirrored", (40, 300, 200, 140), geometry="rtTriangle"),
        sp("!!thin", (400, 300, 200, 140), geometry="rtTriangle"),
    ], [
        sp("!!comes", (40, 40, 120, 80), effects=SHADOW),
        sp("!!grown", (260, 40, 240, 150), effects=SHADOW),
        sp("!!glow", (640, 60, 160, 100)),
        sp("!!mirrored", (40, 300, 200, 140), geometry="rtTriangle",
           at=xfrm(40, 300, 200, 140).replace("<a:xfrm", '<a:xfrm flipH="1"', 1)),
        sp("!!thin", (400, 300, 200, 140), geometry="rtTriangle",
           at=xfrm(400, 300, 200, 140).replace("<a:xfrm", '<a:xfrm flipV="1"', 1)),
    ]),
]


def numbered(shapes):
    """The shapes as one tree, each element with an ID of its own."""
    ids = iter(range(2, 1000))
    return re.sub(r"\{id\}", lambda _: str(next(ids)), "".join(shapes))


def write(path, pairs, still=3):
    """The deck of `pairs`, each a name, the morph's option and the shapes of its two slides, with its plan.
    `still` is the most the movie's compression moves a frame at rest, in levels of a thumbnail cell."""
    cases = vrt.paired_slides([(name, option, numbered(before), numbered(after)) for name, option, before, after in pairs])
    rels = relationships(
        ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
        *((f"rIdImage{i}", IMAGE_REL, f"../media/{name}") for i, name in enumerate(NAMES)),
    )
    write_deck(vrt.BASE, path, [Slide(xml, rels, IMAGES) for _, _, _, _, xml in cases])
    with open(re.sub(r"\.pptx$", ".json", path), "w", encoding="utf-8") as f:
        json.dump({
            "slides": [{"name": name, "background": background, "steps": steps, "transition_ms": ms,
                        **({"length_ms": ms} if ms else {} if ms is None else {"transition": "cut"})}
                       for name, background, steps, ms, _ in cases],
            "step_ms": vrt.STEP_MS, "gap_ms": vrt.FILTER_GAP_MS, "transition_ms": vrt.TRANSITION_MS, "still": still,
        }, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    write(sys.argv[1], [(name, "byObject", before, after) for name, before, after in PAIRS])
