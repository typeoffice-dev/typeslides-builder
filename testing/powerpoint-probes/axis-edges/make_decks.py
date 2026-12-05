"""Writes the axis-aligned edge probe: rectangles at fractional pixel positions and sizes, for
reading how PowerPoint covers the pixels an axis-aligned edge cuts, in its own PNG export and in
its PDF.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/edges.pptx and <out dir>/boxes.json (each rectangle in pixels at 96 dpi).
Slides 1 to 3 hold the rectangles on the slide; slides 4 to 6 the same inside one group each.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding the fixture the deck takes its masters from (a 4:3 slide, 960 by 720
# pixels at 96 dpi).
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/path-fill-modes.pptx"
EMU_PER_PX = 9525
# The fraction of a pixel each column moves its rectangle by, on both axes.
PHASES = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]
# The rectangles' sides in pixels, one row each: the 7.68 px bar of plan 03 T12, sides a quarter,
# a half and three quarters past a whole pixel, and sides under four pixels.
SIDES = [7.68, 20.25, 20.5, 20.75, 3.3, 1.4, 0.6]
# Outline widths in pixels for the outlined slide: 1/3 px, 1 px and 1 pt, and the widths that are
# 2, 4 and 6 pixels in PowerPoint's 330 dpi picture of the grouped slide.
OUTLINES = [3175 / EMU_PER_PX, 1.0, 12700 / EMU_PER_PX] + [n * 96 / 330 for n in (2, 4, 6)]

NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)


def emu(px):
    return round(px * EMU_PER_PX)


def slide(shapes, grouped=False):
    if grouped:
        # One group of the slide's size holding a white slide-sized rectangle and the probe's
        # shapes, its child space the slide's: PowerPoint saves a shape, not a slide, as a
        # picture, and the group's picture keeps every rectangle's phase against the slide.
        w, h = 960 * EMU_PER_PX, 720 * EMU_PER_PX
        page = shape(1000, 0, 0, w, h, PRESET, '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>', NO_LINE)
        shapes = [
            '<p:grpSp><p:nvGrpSpPr><p:cNvPr id="999" name="probe"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
            f'<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="0" y="0"/>'
            f'<a:chExt cx="{w}" cy="{h}"/></a:xfrm></p:grpSpPr>{page}{"".join(shapes)}</p:grpSp>'
        ]
    xml = (
        f"<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<p:sld {NS}><p:cSld><p:spTree>"
        '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
        f"{''.join(shapes)}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
    return Slide(xml, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml")))


def shape(n, x, y, w, h, geometry, fill, line):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{n}" name="r{n}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>{geometry}{fill}{line}'
        "</p:spPr></p:sp>"
    )


PRESET = '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
CUSTOM = (
    '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>'
    '<a:pathLst><a:path w="1000" h="1000"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>'
    '<a:lnTo><a:pt x="1000" y="0"/></a:lnTo><a:lnTo><a:pt x="1000" y="1000"/></a:lnTo>'
    '<a:lnTo><a:pt x="0" y="1000"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>'
)
BLACK = '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
NO_LINE = "<a:ln><a:noFill/></a:ln>"


def filled_grid(geometry, slide_no, boxes, grouped=False):
    shapes = []
    n = 2
    for row, side in enumerate(SIDES):
        for col, phase in enumerate(PHASES):
            x, y, s = emu(30 + col * 60 + phase), emu(30 + row * 60 + phase), emu(side)
            shapes.append(shape(n, x, y, s, s, geometry, BLACK, NO_LINE))
            boxes.append({"slide": slide_no, "kind": "fill", "side": side, "phase": phase,
                          "x": x / EMU_PER_PX, "y": y / EMU_PER_PX, "w": s / EMU_PER_PX, "h": s / EMU_PER_PX})
            n += 1
    return slide(shapes, grouped)


def outlined_grid(slide_no, boxes, grouped=False):
    shapes = []
    n = 2
    for row, width in enumerate(OUTLINES):
        for col, phase in enumerate(PHASES):
            x, y, s = emu(30 + col * 60 + phase), emu(30 + row * 60 + phase), emu(40)
            line = f'<a:ln w="{emu(width)}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>'
            shapes.append(shape(n, x, y, s, s, PRESET, "<a:noFill/>", line))
            boxes.append({"slide": slide_no, "kind": "outline", "line": emu(width) / EMU_PER_PX, "phase": phase,
                          "x": x / EMU_PER_PX, "y": y / EMU_PER_PX, "w": s / EMU_PER_PX, "h": s / EMU_PER_PX})
            n += 1
    # Abutting pairs: a blue rectangle and a red one sharing an edge at the column's phase, the
    # seam a renderer covering each edge partly lets the white page show through.
    for col, phase in enumerate(PHASES):
        x0, x1, x2 = emu(30 + col * 60), emu(30 + col * 60 + 20 + phase), emu(30 + col * 60 + 40)
        y, h = emu(400), emu(40)
        shapes.append(shape(n, x0, y, x1 - x0, h, PRESET, '<a:solidFill><a:srgbClr val="0000FF"/></a:solidFill>', NO_LINE))
        shapes.append(shape(n + 1, x1, y, x2 - x1, h, PRESET, '<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>', NO_LINE))
        boxes.append({"slide": slide_no, "kind": "seam", "phase": phase, "x": x0 / EMU_PER_PX,
                      "seam": x1 / EMU_PER_PX, "x2": x2 / EMU_PER_PX, "y": y / EMU_PER_PX, "h": h / EMU_PER_PX})
        n += 2
    return slide(shapes, grouped)


def main(out):
    boxes = []
    slides = [filled_grid(PRESET, 1, boxes), filled_grid(CUSTOM, 2, boxes), outlined_grid(3, boxes)]
    # Slides 4 to 6 repeat 1 to 3 as one group each, the shape PowerPoint saves as a picture.
    boxes += [dict(b, slide=b["slide"] + 3) for b in boxes]
    slides += [filled_grid(PRESET, 4, [], True), filled_grid(CUSTOM, 5, [], True), outlined_grid(6, [], True)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "edges.pptx"), slides)
    with open(os.path.join(out, "boxes.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
