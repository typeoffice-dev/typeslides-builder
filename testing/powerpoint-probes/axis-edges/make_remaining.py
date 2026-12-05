"""Writes the third outline-kind probe: the outline kinds the second one (make_outlines.py) left
unread.

Usage: python3 -I make_remaining.py <out dir>
Writes <out dir>/remaining.pptx and <out dir>/remaining.json (every probe shape in pixels at 96 dpi).

Every slide holds one group of the slide's size with a white slide-sized rectangle, saved as a
picture on the slide's pixel grid (330 dpi). Each row holds ten copies of one shape, the n-th
moved by n tenths of a pixel on both axes:
- slide 1: arrows' shafts: right arrows unfilled and filled, a left arrow and an up arrow
  unfilled, and an open path that is the right arrow's shaft side alone;
- slide 2: layered presets, unfilled: cube, can, bevel and folded corner;
- slide 3: connectors: flat straight connectors with an arrowhead, with none and with compound
  lines, a bent connector with an arrowhead and turned by 90, 180 and 270 degrees, a flat straight
  connector turned upright, and flat curved connectors at even and odd widths;
- slide 4: compound inset lines, inset lines on a shape with a 3D scene, and the same lines
  centred;
- slide 5: dashed rectangles, read on all four sides, a dashed open path and open paths whose
  middle segment is read;
- slide 6: pictures (`p:pic`) with a line and rounded-rectangle, ellipse and triangle geometry,
  beside an upright one.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

from make_outlines import (  # noqa: E402
    BASE, EMU_PER_PX, FIXTURES_COMMIT, PHASES, POINT, D255, cxn, device, emu, line,
    pic, slide, sp, xfrm,
)
from probe_deck import deck_at, write_deck  # noqa: E402

TWO_POINT = 25400 / EMU_PER_PX
GREY = '<a:solidFill><a:srgbClr val="CCCCCC"/></a:solidFill>'
NO_FILL = "<a:noFill/>"
SCENE = ('<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/>'
         '</a:scene3d><a:sp3d/>')


def ln(width, inset=False, dash=None, cmpd=None, head=None, tail=None):
    """A black line; `cmpd` a compound kind, `head` and `tail` arrowhead kinds."""
    out = line(width, inset, dash)
    if cmpd:
        out = out.replace("<a:ln ", f'<a:ln cmpd="{cmpd}" ', 1)
    ends = "".join(f'<a:{tag} type="{kind}"/>' for tag, kind in (("headEnd", head), ("tailEnd", tail))
                   if kind)
    return out.replace("</a:ln>", f"{ends}</a:ln>")


def turned(shape, rot):
    return shape.replace("<a:xfrm>", f'<a:xfrm rot="{rot * 60000}">', 1)


def custom(n, box, points, ln_xml, fill=NO_FILL):
    """A shape whose custom geometry is one open path through `points`, fractions of the box."""
    _, _, w, h = box
    pts = [(round(fx * w), round(fy * h)) for fx, fy in points]
    path = f'<a:moveTo><a:pt x="{pts[0][0]}" y="{pts[0][1]}"/></a:moveTo>' + "".join(
        f'<a:lnTo><a:pt x="{x}" y="{y}"/></a:lnTo>' for x, y in pts[1:])
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{n}" name="s{n}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(*box)}<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/>'
        f'<a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="{w}" h="{h}" fill="none">{path}'
        f"</a:path></a:pathLst></a:custGeom>{fill}{ln_xml}</p:spPr></p:sp>"
    )


def with_scene(shape):
    return shape.replace("</p:spPr>", f"{SCENE}</p:spPr>", 1)


def rows_of(slide_no, rows, boxes, pitch=55, top=20):
    """Ten shapes a row, one per phase. Each row is (kind, width, (w, h), make, extra fields);
    `make(n, box)` writes one shape in the EMU box; the first row's box starts `top` px down."""
    shapes, n = [], 2
    for row, (kind, width, (w, h), make, extra) in enumerate(rows):
        for col, phase in enumerate(PHASES):
            x, y = 30 + col * 90 + phase, top + row * pitch + phase
            shapes.append(make(n, (emu(x), emu(y), emu(w), emu(h))))
            boxes.append({"slide": slide_no, "kind": kind, "row": row, "phase": phase,
                          "line": emu(width) / EMU_PER_PX, "x": emu(x) / EMU_PER_PX,
                          "y": emu(y) / EMU_PER_PX, "w": emu(w) / EMU_PER_PX,
                          "h": emu(h) / EMU_PER_PX, **extra})
            n += 1
    return shapes


ARROW = (60, 30)


def slide_one(boxes):
    rows = []
    for width in (POINT, TWO_POINT, D255):
        rows.append(("rightArrow-open", width, ARROW, lambda n, b, w=width: sp(n, b, "rightArrow", NO_FILL, ln(w)), {}))
    for width in (POINT, TWO_POINT):
        rows.append(("rightArrow-filled", width, ARROW, lambda n, b, w=width: sp(n, b, "rightArrow", GREY, ln(w)), {}))
    rows.append(("leftArrow-open", TWO_POINT, ARROW, lambda n, b: sp(n, b, "leftArrow", NO_FILL, ln(TWO_POINT)), {}))
    rows.append(("upArrow-open", TWO_POINT, (30, 44), lambda n, b: sp(n, b, "upArrow", NO_FILL, ln(TWO_POINT)), {}))
    # The right arrow's shaft side alone: its default shaft is half the height, centred.
    for width in (POINT, TWO_POINT):
        rows.append(("shaft-path", width, ARROW,
                     lambda n, b, w=width: custom(n, b, [(0, 0.25), (0.75, 0.25)], ln(w)), {}))
    rows.append(("shaft-closed", TWO_POINT, ARROW,
                 lambda n, b: custom(n, b, [(0, 0.25), (0.75, 0.25), (0.75, 0.75), (0, 0.75), (0, 0.25)],
                                     ln(TWO_POINT)), {}))
    return slide(rows_of(1, rows, boxes))


def slide_two(boxes):
    rows = []
    for prst in ("cube", "can", "bevel", "foldedCorner"):
        for width in (POINT, TWO_POINT):
            rows.append((prst, width, (48, 40), lambda n, b, p=prst, w=width: sp(n, b, p, NO_FILL, ln(w)), {}))
    return slide(rows_of(2, rows, boxes, pitch=60))


FLAT = (40, 0)


def slide_three(boxes):
    rows = [
        ("straight-tail", POINT, FLAT, lambda n, b: cxn(n, b, "straightConnector1", ln(POINT, tail="triangle")), {}),
        ("straight-tail", D255, FLAT, lambda n, b: cxn(n, b, "straightConnector1", ln(D255, tail="triangle")), {}),
        ("straight-both", POINT, FLAT,
         lambda n, b: cxn(n, b, "straightConnector1", ln(POINT, head="arrow", tail="stealth")), {}),
        ("straight", POINT, FLAT, lambda n, b: cxn(n, b, "straightConnector1", ln(POINT)), {}),
        ("straight-dbl", device(6), FLAT, lambda n, b: cxn(n, b, "straightConnector1", ln(device(6), cmpd="dbl")), {}),
        ("straight-thickThin", device(7), FLAT,
         lambda n, b: cxn(n, b, "straightConnector1", ln(device(7), cmpd="thickThin")), {}),
        ("bent3-tail", POINT, (40, 24), lambda n, b: cxn(n, b, "bentConnector3", ln(POINT, tail="triangle")), {}),
    ]
    for rot in (90, 180, 270):
        rows.append((f"bent3-rot{rot}", POINT, (40, 24),
                     lambda n, b, r=rot: turned(cxn(n, b, "bentConnector3", ln(POINT)), r), {"rot": rot}))
    rows.append(("straight-rot90", POINT, FLAT,
                 lambda n, b: turned(cxn(n, b, "straightConnector1", ln(POINT)), 90), {"rot": 90}))
    for width in (device(2), device(4), POINT):
        rows.append(("curved-flat", width, FLAT, lambda n, b, w=width: cxn(n, b, "curvedConnector3", ln(w)), {}))
    return slide(rows_of(3, rows, boxes, pitch=50))


INSET_BOX = (60, 24)


def slide_four(boxes):
    rows = [
        ("inset-dbl", device(6), INSET_BOX,
         lambda n, b: sp(n, b, "rect", NO_FILL, ln(device(6), inset=True, cmpd="dbl")), {}),
        ("inset-thickThin", device(7), INSET_BOX,
         lambda n, b: sp(n, b, "rect", NO_FILL, ln(device(7), inset=True, cmpd="thickThin")), {}),
        ("centre-dbl", device(6), INSET_BOX, lambda n, b: sp(n, b, "rect", NO_FILL, ln(device(6), cmpd="dbl")), {}),
    ]
    for d in (3.0, 4.0):
        rows.append(("inset-3d", device(d), INSET_BOX,
                     lambda n, b, w=device(d): with_scene(sp(n, b, "rect", GREY, ln(w, inset=True))), {}))
        rows.append(("centre-3d", device(d), INSET_BOX,
                     lambda n, b, w=device(d): with_scene(sp(n, b, "rect", GREY, ln(w))), {}))
        rows.append(("inset-flat", device(d), INSET_BOX,
                     lambda n, b, w=device(d): sp(n, b, "rect", GREY, ln(w, inset=True)), {}))
    return slide(rows_of(4, rows, boxes))


def slide_five(boxes):
    rows = []
    for dash, width in (("dash", POINT), ("dash", D255), ("dash", device(4)), ("sysDash", POINT),
                        ("lgDashDot", POINT)):
        rows.append(("dashed", width, INSET_BOX,
                     lambda n, b, w=width, d=dash: sp(n, b, "rect", NO_FILL, ln(w, dash=d)), {"dash": dash}))
    bent = [(0, 0), (0.5, 0), (0.5, 1), (1, 1)]
    rows.append(("open-dashed", POINT, (40, 24), lambda n, b: custom(n, b, bent, ln(POINT, dash="dash")),
                 {"dash": "dash"}))
    for width in (POINT, device(4), device(3), D255):
        rows.append(("open-path", width, (40, 24), lambda n, b, w=width: custom(n, b, bent, ln(w)), {}))
    rows.append(("open-path-wide", POINT, (41, 24),
                 lambda n, b: custom(n, b, bent, ln(POINT)), {}))
    return slide(rows_of(5, rows, boxes))


def slide_six(boxes):
    rows = [("pic", POINT, INSET_BOX, lambda n, b: pic(n, b, "rect", ln(POINT)), {})]
    for prst in ("roundRect", "ellipse", "triangle"):
        for width in (POINT, D255, device(4)):
            rows.append((f"pic-{prst}", width, INSET_BOX if prst == "roundRect" else (40, 40),
                         lambda n, b, p=prst, w=width: pic(n, b, p, ln(w)), {}))
    return slide(rows_of(6, rows, boxes, pitch=52), picture="white-6.png")


def main(out):
    boxes = []
    slides = [slide_one(boxes), slide_two(boxes), slide_three(boxes), slide_four(boxes),
              slide_five(boxes), slide_six(boxes)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "remaining.pptx"), slides)
    with open(os.path.join(out, "remaining.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
