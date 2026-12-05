"""Writes the outline-kind probe: the shape kinds PowerPoint's crisp outline rule might cover, and
the single shapes PowerPoint saves as pictures alone.

Usage: python3 -I make_kinds.py <out dir>
Writes <out dir>/kinds.pptx and <out dir>/kinds.json (every probe shape in pixels at 96 dpi).

Slides 1 and 2 hold one group of the slide's size with a white slide-sized rectangle each, the
shape PowerPoint saves as a picture with the slide's pixel grid:
- slide 1: rounded rectangles, rectangles turned by 90, 180 and 30 degrees, and plain
  rectangles at widths either side of 1.5 device pixels;
- slide 2: horizontal, vertical and diagonal connectors, and metafile pictures stroking one
  horizontal and one vertical line with a hairline pen and with a one-pixel pen.
Slide 3 holds tables, each cell edged at one width, beside plain outlined rectangles of the same
widths; slide 4 holds single shapes, each saved as a picture alone.
"""

import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding the fixture the deck takes its masters from (a 4:3 slide, 960 by 720
# pixels at 96 dpi, whose content types cover metafiles).
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/vector-metafile.pptx"
EMU_PER_PX = 9525
# PowerPoint's picture of a grouped slide: 330 dpi, 3.4375 device pixels a slide pixel.
DEVICE_PER_PX = 330 / 96
PHASES = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]


def device(n):
    """A line width in slide pixels that is `n` device pixels in the grouped picture."""
    return n / DEVICE_PER_PX


# 1/3 px and 1 pt, and widths a twentieth of a device pixel either side of 2.5 and 1.5.
THIN, POINT = 3175 / EMU_PER_PX, 12700 / EMU_PER_PX
NEAR_TIES = [device(1.45), device(1.55), device(2.45), device(2.55)]

NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
BLACK = '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
NO_LINE = "<a:ln><a:noFill/></a:ln>"


def emu(px):
    return round(px * EMU_PER_PX)


def line(width):
    return f'<a:ln w="{emu(width)}">{BLACK}</a:ln>'


def xfrm(x, y, w, h, rot=0, tag="a:xfrm"):
    r = f' rot="{rot * 60000}"' if rot else ""
    return f'<{tag}{r}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></{tag}>'


def sp(n, x, y, w, h, prst, fill, ln, rot=0):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{n}" name="s{n}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(x, y, w, h, rot)}<a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom>{fill}{ln}'
        "</p:spPr></p:sp>"
    )


def cxn(n, x, y, w, h, ln, flip_v=False):
    flip = ' flipV="1"' if flip_v else ""
    return (
        f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{n}" name="c{n}"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
        f'<p:spPr><a:xfrm{flip}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
        f'<a:prstGeom prst="line"><a:avLst/></a:prstGeom>{ln}</p:spPr></p:cxnSp>'
    )


def pic(n, x, y, w, h, rel):
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{n}" name="p{n}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="{rel}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(x, y, w, h)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


def group(shapes, n=999):
    w, h = 960 * EMU_PER_PX, 720 * EMU_PER_PX
    page = sp(1000, 0, 0, w, h, "rect", '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>', NO_LINE)
    return (
        f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{n}" name="probe"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f'<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="0" y="0"/>'
        f'<a:chExt cx="{w}" cy="{h}"/></a:xfrm></p:grpSpPr>{page}{"".join(shapes)}</p:grpSp>'
    )


def slide(shapes, *rels, media=None):
    xml = (
        f"<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<p:sld {NS}><p:cSld><p:spTree>"
        '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
        f"{''.join(shapes)}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"), *rels)
    return Slide(xml, rels, media or {})


def metafile(pen):
    """A 40 by 40 pixel metafile (96 dpi, MM_TEXT) stroking a horizontal line at y 20 and a
    vertical one at x 20, from 4 to 36, with a black pen `pen` logical units wide (0 is the
    hairline)."""
    def record(kind, payload):
        return struct.pack("<II", kind, 8 + len(payload)) + payload

    body = [
        record(17, struct.pack("<I", 1)),
        record(38, struct.pack("<IIiiI", 1, 0, pen, 0, 0)),
        record(37, struct.pack("<I", 1)),
        record(27, struct.pack("<ii", 4, 20)),
        record(54, struct.pack("<ii", 36, 20)),
        record(27, struct.pack("<ii", 20, 4)),
        record(54, struct.pack("<ii", 20, 36)),
        record(37, struct.pack("<I", 0x80000007)),
        record(40, struct.pack("<I", 1)),
        record(14, struct.pack("<III", 0, 16, 20)),
    ]
    size = 88 + sum(len(r) for r in body)
    header = struct.pack(
        "<II4i4iIIIIHHIII2i2i",
        1, 88, 0, 0, 39, 39, 0, 0, 1058, 1058,
        0x464D4520, 0x10000, size, len(body) + 1, 2, 0, 0, 0, 0,
        40, 40, 11, 11,
    )
    return header + b"".join(body)


def grid_row(row, top, make, boxes, ids, **entry):
    """One row of ten probe shapes, one per phase, each moved by its phase on both axes."""
    shapes = []
    for col, phase in enumerate(PHASES):
        x, y = 30 + col * 60 + phase, top + phase
        shapes.append(make(ids[0], x, y))
        boxes.append(dict(entry, row=row, phase=phase, x=emu(x) / EMU_PER_PX, y=emu(y) / EMU_PER_PX))
        ids[0] += 1
    return shapes


def slide_one(boxes):
    rows = [("roundRect", w, 0) for w in [THIN, POINT] + NEAR_TIES[2:]]
    rows += [("rect", w, rot) for rot in (90, 180) for w in (THIN, POINT)]
    rows += [("rect", POINT, 30)] + [("rect", w, 0) for w in NEAR_TIES[:2]]
    shapes, ids = [], [2]
    for row, (prst, width, rot) in enumerate(rows):
        # 40 by 24 pixels, so a quarter turn moves the sides.
        w, h = 40, 24

        def make(n, x, y, prst=prst, width=width, rot=rot):
            return sp(n, emu(x), emu(y), emu(w), emu(h), prst, "<a:noFill/>", line(width), rot)

        shapes += grid_row(row, 20 + row * 55, make, boxes, ids, slide=1, kind=prst, rot=rot,
                           line=emu(width) / EMU_PER_PX, w=emu(w) / EMU_PER_PX, h=emu(h) / EMU_PER_PX)
    return slide([group(shapes)])


def slide_two(boxes):
    shapes, ids, row = [], [2], 0
    for kind in ("hline", "vline"):
        for width in [THIN, POINT] + NEAR_TIES[2:]:
            w, h = (40, 0) if kind == "hline" else (0, 40)

            def make(n, x, y, w=w, h=h, width=width):
                return cxn(n, emu(x), emu(y), emu(w), emu(h), line(width))

            shapes += grid_row(row, 20 + row * 55, make, boxes, ids, slide=2, kind=kind,
                               line=emu(width) / EMU_PER_PX, w=w, h=h)
            row += 1

    def diagonal(n, x, y):
        return cxn(n, emu(x), emu(y), emu(40), emu(30), line(POINT))

    shapes += grid_row(row, 20 + row * 55, diagonal, boxes, ids, slide=2, kind="diagonal",
                       line=emu(POINT) / EMU_PER_PX, w=40, h=30)
    row += 1
    for pen, rel in ((0, "rIdHair"), (1, "rIdPen")):
        def make(n, x, y, rel=rel):
            return pic(n, emu(x), emu(y), emu(40), emu(40), rel)

        shapes += grid_row(row, 20 + row * 55, make, boxes, ids, slide=2, kind="metafile", pen=pen,
                           w=40, h=40)
        row += 1
    media = {"hair.emf": metafile(0), "pen.emf": metafile(1)}
    return slide([group(shapes)], ("rIdHair", IMAGE_REL, "../media/hair.emf"),
                 ("rIdPen", IMAGE_REL, "../media/pen.emf"), media=media)


def table(n, x, y, width, cols=2, rows=2, cell=40):
    edge = "".join(f'<a:{side} w="{emu(width)}">{BLACK}</a:{side}>' for side in ("lnL", "lnR", "lnT", "lnB"))
    tc = (
        '<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US" sz="100"/></a:p>'
        f'</a:txBody><a:tcPr marL="0" marR="0" marT="0" marB="0">{edge}<a:noFill/></a:tcPr></a:tc>'
    )
    grid = "".join(f'<a:gridCol w="{emu(cell)}"/>' for _ in range(cols))
    trs = "".join(f'<a:tr h="{emu(cell)}">{tc * cols}</a:tr>' for _ in range(rows))
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{n}" name="t{n}"/><p:cNvGraphicFramePr>'
        '<a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(emu(x), emu(y), emu(cols * cell), emu(rows * cell), tag="p:xfrm")}'
        '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">'
        f'<a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{trs}</a:tbl></a:graphicData></a:graphic>'
        "</p:graphicFrame>"
    )


def slide_three(boxes):
    """Tables and plain outlined rectangles of the same widths and phases, read in the window
    and in pictures of each shape alone."""
    shapes, n = [], 2
    for row, width in enumerate([THIN, POINT, 2.0]):
        for col, phase in enumerate((0.0, 0.3, 0.5, 0.8)):
            x, y = 30 + col * 200 + phase, 30 + row * 120 + phase
            shapes.append(table(n, x, y, width))
            boxes.append({"slide": 3, "kind": "table", "name": f"t{n}", "line": emu(width) / EMU_PER_PX,
                          "phase": phase, "x": emu(x) / EMU_PER_PX, "y": emu(y) / EMU_PER_PX, "w": 80, "h": 80})
            x2 = x + 100
            shapes.append(sp(n + 1, emu(x2), emu(y), emu(80), emu(80), "rect", "<a:noFill/>", line(width)))
            boxes.append({"slide": 3, "kind": "rect", "name": f"s{n + 1}", "line": emu(width) / EMU_PER_PX,
                          "phase": phase, "x": emu(x2) / EMU_PER_PX, "y": emu(y) / EMU_PER_PX, "w": 80, "h": 80})
            n += 2
    return slide(shapes)


def slide_four(boxes):
    """Single shapes saved as pictures alone: filled squares at whole and fractional positions and
    sides, an outlined rectangle, and a group holding one square."""
    shapes, n = [], 2
    singles = [(30.3, 30.3, 7.68), (90.0, 30.0, 7.68), (150.0, 30.0, 8.0), (210.3, 30.3, 100.3),
               (350.0, 30.0, 100.0), (500.0, 30.0, 96.0)]
    for x, y, s in singles:
        shapes.append(sp(n, emu(x), emu(y), emu(s), emu(s), "rect", BLACK, NO_LINE))
        boxes.append({"slide": 4, "kind": "single-fill", "name": f"s{n}", "x": emu(x) / EMU_PER_PX,
                      "y": emu(y) / EMU_PER_PX, "w": emu(s) / EMU_PER_PX, "h": emu(s) / EMU_PER_PX})
        n += 1
    shapes.append(sp(n, emu(30.3), emu(200.3), emu(80), emu(80), "rect", "<a:noFill/>", line(POINT)))
    boxes.append({"slide": 4, "kind": "single-outline", "name": f"s{n}", "x": emu(30.3) / EMU_PER_PX,
                  "y": emu(200.3) / EMU_PER_PX, "w": 80, "h": 80, "line": emu(POINT) / EMU_PER_PX})
    n += 1
    inner = sp(n + 1, emu(150.3), emu(200.3), emu(7.68), emu(7.68), "rect", BLACK, NO_LINE)
    g = emu(150.3), emu(200.3), emu(7.68), emu(7.68)
    shapes.append(
        f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{n}" name="g{n}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f'<p:grpSpPr><a:xfrm><a:off x="{g[0]}" y="{g[1]}"/><a:ext cx="{g[2]}" cy="{g[3]}"/>'
        f'<a:chOff x="{g[0]}" y="{g[1]}"/><a:chExt cx="{g[2]}" cy="{g[3]}"/></a:xfrm></p:grpSpPr>{inner}</p:grpSp>'
    )
    boxes.append({"slide": 4, "kind": "single-group", "name": f"g{n}", "x": g[0] / EMU_PER_PX,
                  "y": g[1] / EMU_PER_PX, "w": g[2] / EMU_PER_PX, "h": g[3] / EMU_PER_PX})
    return slide(shapes)


def main(out):
    boxes = []
    slides = [slide_one(boxes), slide_two(boxes), slide_three(boxes), slide_four(boxes)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "kinds.pptx"), slides)
    with open(os.path.join(out, "kinds.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
