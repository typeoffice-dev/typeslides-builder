"""Writes the second outline-kind probe: the outline kinds the first one (make_kinds.py) left
unread.

Usage: python3 -I make_outlines.py <out dir>
Writes <out dir>/outlines.pptx and <out dir>/outlines.json (every probe shape in pixels at 96 dpi).

Every slide holds one group of the slide's size with a white slide-sized rectangle, the shape
PowerPoint saves as a picture on the slide's pixel grid (330 dpi). Each row holds ten copies of
one shape, the n-th moved by n tenths of a pixel on both axes:
- slide 1: pictures (`p:pic`, a white picture) with a line, upright and with rounded-rectangle
  geometry, and rectangles filled with the same picture (`a:blipFill`) with a line;
- slide 2: bent and curved connectors;
- slide 3: presets with straight sides: right triangle, pentagon arrow, snipped rectangle,
  process box, triangle and parallelogram;
- slide 4: inset lines (`algn="in"`) and dashed lines on rectangles;
- slide 5: line widths on curves and slanted sides: rounded rectangles round enough to be
  circles, ellipses and rectangles turned by 30 degrees, at widths either side of a device
  pixel's half;
- slide 6: open paths: a shape with bent-connector geometry, a shape with the same path as
  custom geometry, bent connectors flipped horizontally and vertically, and diagonal straight
  connectors;
- slide 7: pictures with a line and inset lines at whole device-pixel widths 3, 4 and 6.
"""

import io
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, png, relationships, write_deck  # noqa: E402

# The fixture the first kinds probe takes its masters from (a 4:3 slide, 960 by 720 pixels at
# 96 dpi, whose content types cover JPEG pictures).
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/vector-metafile.pptx"
EMU_PER_PX = 9525
DEVICE_PER_PX = 330 / 96
PHASES = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]


def device(n):
    """A line width in slide pixels that is `n` device pixels in the grouped picture."""
    return n / DEVICE_PER_PX


THIN, POINT = 3175 / EMU_PER_PX, 12700 / EMU_PER_PX
D245, D255 = device(2.45), device(2.55)

NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
BLACK = '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
NO_LINE = "<a:ln><a:noFill/></a:ln>"
PICTURE = "rIdWhite"


def emu(px):
    return round(px * EMU_PER_PX)


def line(width, inset=False, dash=None):
    algn = ' algn="in"' if inset else ""
    d = f'<a:prstDash val="{dash}"/>' if dash else ""
    return f'<a:ln w="{emu(width)}"{algn}>{BLACK}{d}</a:ln>'


def xfrm(x, y, w, h, rot=0):
    r = f' rot="{rot * 60000}"' if rot else ""
    return f'<a:xfrm{r}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'


def geom(prst, adj=None):
    av = f'<a:gd name="adj" fmla="val {adj}"/>' if adj is not None else ""
    return f'<a:prstGeom prst="{prst}"><a:avLst>{av}</a:avLst></a:prstGeom>'


def sp(n, box, prst, fill, ln, rot=0, adj=None):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{n}" name="s{n}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(*box, rot)}{geom(prst, adj)}{fill}{ln}</p:spPr></p:sp>'
    )


def blip_fill(tag):
    return (f'<{tag}><a:blip r:embed="{PICTURE}"/><a:stretch><a:fillRect/></a:stretch></{tag}>')


def pic(n, box, prst, ln):
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{n}" name="p{n}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'{blip_fill("p:blipFill")}<p:spPr>{xfrm(*box)}{geom(prst)}{ln}</p:spPr></p:pic>'
    )


def cxn(n, box, prst, ln):
    return (
        f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{n}" name="c{n}"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
        f'<p:spPr>{xfrm(*box)}{geom(prst)}{ln}</p:spPr></p:cxnSp>'
    )


def group(shapes, n=999):
    w, h = 960 * EMU_PER_PX, 720 * EMU_PER_PX
    page = sp(1000, (0, 0, w, h), "rect", '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>', NO_LINE)
    return (
        f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{n}" name="probe"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f'<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="0" y="0"/>'
        f'<a:chExt cx="{w}" cy="{h}"/></a:xfrm></p:grpSpPr>{page}{"".join(shapes)}</p:grpSp>'
    )


def white_jpeg():
    from PIL import Image

    buf = io.BytesIO()
    Image.new("RGB", (16, 16), (255, 255, 255)).save(buf, "JPEG", quality=100)
    return buf.getvalue()


def slide(shapes, picture=None):
    """A slide of one group; `picture` names the slide's white picture part, which each slide
    holds under its own name."""
    xml = (
        f"<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<p:sld {NS}><p:cSld><p:spTree>"
        '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
        f"{group(shapes)}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
    rels = [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml")]
    media = {}
    if picture:
        rels.append((PICTURE, IMAGE_REL, f"../media/{picture}"))
        # A PNG picture needs no image library to write.
        media[picture] = png(16, 16, lambda x, y: (255, 255, 255)) if picture.endswith(".png") else white_jpeg()
    return Slide(xml, relationships(*rels), media)


def rows_of(slide_no, rows, boxes, pitch=55, size=(40, 24)):
    """Ten shapes a row, one per phase. Each row is (kind, width, make, extra entry fields);
    `make(n, box)` writes one shape in the EMU box."""
    shapes, n = [], 2
    w, h = size
    for row, (kind, width, make, extra) in enumerate(rows):
        for col, phase in enumerate(PHASES):
            x, y = 30 + col * 70 + phase, 20 + row * pitch + phase
            shapes.append(make(n, (emu(x), emu(y), emu(w), emu(h))))
            boxes.append({"slide": slide_no, "kind": kind, "row": row, "phase": phase,
                          "line": emu(width) / EMU_PER_PX, "x": emu(x) / EMU_PER_PX,
                          "y": emu(y) / EMU_PER_PX, "w": emu(w) / EMU_PER_PX,
                          "h": emu(h) / EMU_PER_PX, **extra})
            n += 1
    return shapes


def slide_one(boxes):
    rows = []
    for width in (THIN, POINT, D245, D255):
        rows.append(("pic", width, lambda n, b, w=width: pic(n, b, "rect", line(w)), {}))
    for width in (THIN, POINT, D245, D255):
        rows.append(("blip-rect", width,
                     lambda n, b, w=width: sp(n, b, "rect", blip_fill("a:blipFill"), line(w)), {}))
    for width in (POINT, D255):
        rows.append(("pic-roundRect", width, lambda n, b, w=width: pic(n, b, "roundRect", line(w)), {}))
    return slide(rows_of(1, rows, boxes), picture="white-1.jpeg")


def slide_two(boxes):
    rows = []
    for prst in ("bentConnector3", "bentConnector2", "curvedConnector3"):
        for width in (POINT, D245, D255):
            rows.append((prst, width, lambda n, b, p=prst, w=width: cxn(n, b, p, line(w)), {}))
    return slide(rows_of(2, rows, boxes))


PRESETS = ("rtTriangle", "homePlate", "snip1Rect", "flowChartProcess", "triangle", "parallelogram")


def slide_three(boxes):
    rows = []
    for prst in PRESETS:
        for width in (POINT, D255):
            rows.append((prst, width, lambda n, b, p=prst, w=width: sp(n, b, p, "<a:noFill/>", line(w)), {}))
    return slide(rows_of(3, rows, boxes, pitch=52))


def slide_four(boxes):
    rows = []
    for width in (THIN, POINT, D245, D255):
        rows.append(("inset", width,
                     lambda n, b, w=width: sp(n, b, "rect", "<a:noFill/>", line(w, inset=True)), {}))
    for dash, width in (("dash", POINT), ("dash", D245), ("dash", D255), ("sysDot", D255)):
        rows.append(("dashed", width,
                     lambda n, b, w=width, d=dash: sp(n, b, "rect", "<a:noFill/>", line(w, dash=d)),
                     {"dash": dash}))
    return slide(rows_of(4, rows, boxes, size=(60, 24)))


def slide_five(boxes):
    rows = []
    for width in (device(1.2), D245, D255, device(3.3)):
        rows.append(("circle-roundRect", width,
                     lambda n, b, w=width: sp(n, b, "roundRect", "<a:noFill/>", line(w), adj=50000), {}))
    for width in (D245, D255):
        rows.append(("ellipse", width, lambda n, b, w=width: sp(n, b, "ellipse", "<a:noFill/>", line(w)), {}))
    for width in (D245, D255):
        rows.append(("rect-30", width,
                     lambda n, b, w=width: sp(n, b, "rect", "<a:noFill/>", line(w), rot=30), {"rot": 30}))
    return slide(rows_of(5, rows, boxes, pitch=72, size=(48, 48)))


def open_path(n, box, ln):
    """A shape whose custom geometry is the bent connector's path: right, down, right."""
    x, y, w, h = box
    path = (f'<a:path w="{w}" h="{h}" fill="none"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>'
            f'<a:lnTo><a:pt x="{w // 2}" y="0"/></a:lnTo><a:lnTo><a:pt x="{w // 2}" y="{h}"/></a:lnTo>'
            f'<a:lnTo><a:pt x="{w}" y="{h}"/></a:lnTo></a:path>')
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{n}" name="s{n}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{xfrm(*box)}<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/>'
        f'<a:rect l="0" t="0" r="r" b="b"/><a:pathLst>{path}</a:pathLst></a:custGeom><a:noFill/>{ln}'
        "</p:spPr></p:sp>"
    )


def flipped(n, box, ln, flip):
    return cxn(n, box, "bentConnector3", ln).replace("<a:xfrm>", f'<a:xfrm {flip}="1">', 1)


def slide_six(boxes):
    rows = []
    for width in (POINT, D255):
        rows.append(("sp-bentConnector3", width,
                     lambda n, b, w=width: sp(n, b, "bentConnector3", "<a:noFill/>", line(w)), {}))
    rows.append(("open-path", POINT, lambda n, b: open_path(n, b, line(POINT)), {}))
    for width in (POINT, D255):
        rows.append(("bent3-flipH", width, lambda n, b, w=width: flipped(n, b, line(w), "flipH"), {}))
    rows.append(("bent3-flipV", POINT, lambda n, b: flipped(n, b, line(POINT), "flipV"), {}))
    for width in (POINT, D255):
        rows.append(("diagonal", width, lambda n, b, w=width: cxn(n, b, "line", line(w)), {}))
    return slide(rows_of(6, rows, boxes))


def slide_seven(boxes):
    rows = []
    for d in (3.0, 4.0, 6.0):
        rows.append(("pic", device(d), lambda n, b, w=device(d): pic(n, b, "rect", line(w)), {}))
    for d in (3.0, 4.0, 6.0):
        rows.append(("inset", device(d),
                     lambda n, b, w=device(d): sp(n, b, "rect", "<a:noFill/>", line(w, inset=True)), {}))
    return slide(rows_of(7, rows, boxes, size=(60, 24)), picture="white-7.jpeg")


def main(out):
    boxes = []
    slides = [slide_one(boxes), slide_two(boxes), slide_three(boxes), slide_four(boxes), slide_five(boxes),
              slide_six(boxes), slide_seven(boxes)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "outlines.pptx"), slides)
    with open(os.path.join(out, "outlines.json"), "w") as f:
        json.dump(boxes, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
