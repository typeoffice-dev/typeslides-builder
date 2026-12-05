"""Writes the shape-editing probe decks into <out dir>, with manifest.json naming each slide's case.

- written-custgeom.pptx: one shape per slide whose `a:custGeom` is written as
  `EditPath::to_custom_geometry` (typecore-model `geometry::written`) writes an edited path: a
  guide pair `csX<i>`/`csY<i>` and a connection site at angle 0 for every point a command ends on,
  no adjust values or handles, the text rectangle the whole shape, one `a:path` per path with its
  size, `a:moveTo`, `a:lnTo`, `a:cubicBezTo` and `a:close` in whole EMU. PowerPoint saves
  a copy; the copy's geometry is compared with what was written.
    - ellipse-edited: an ellipse's four quarter cubics with its top vertex moved up 200000 EMU,
      its handles with it;
    - rect-curved: a rectangle whose top segment is a curve with one handle pulled out;
    - open-line: an open path stating no fill, a line and a curve;
    - hole: an outer square and an inner square drawn the other way, one path;
    - outside-box: a triangle with one vertex left of and one below the box;
    - path-size: a path written against 1000 by 500 in a box of another size.
- crop.pptx: a 200 by 100 pt picture of a 400 by 400 px image on each slide, its `a:srcRect`
  stating l="25000" r="25000" (slide 1), l="-25000" r="-25000" (slide 2), nothing (slides 3 and
  4). crop.applescript reads slides 1 and 2's crop through PowerPoint's AppleScript (points), sets
  slide 3's crop left to 20 pt and slide 4's to -20 pt, and saves a copy whose `a:srcRect` is read.

Usage: python3 -I make_decks.py <out dir>
"""

import json
import math
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, deck_at, png, relationships, slide_xml, write_deck  # noqa: E402

# The base deck's masters, as emf-pen and frames-and-pictures use them.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/vector-metafile.pptx"
EMU_PER_PT = 12700


def box_xfrm(x, y, cx, cy):
    return f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>'


def pt(p):
    return f'<a:pt x="{round(p[0])}" y="{round(p[1])}"/>'


def path_xml(w, h, contours, fill=None):
    """`contours`: each `(start, segments, closed)`, a segment `("L", end)` or `("C", c1, c2, end)`.
    Answers the path and the points its commands end on, in order."""
    body, ends = [], []
    for start, segments, closed in contours:
        body.append(f"<a:moveTo>{pt(start)}</a:moveTo>")
        ends.append(start)
        for seg in segments:
            if seg[0] == "L":
                body.append(f"<a:lnTo>{pt(seg[1])}</a:lnTo>")
            else:
                body.append(f"<a:cubicBezTo>{pt(seg[1])}{pt(seg[2])}{pt(seg[3])}</a:cubicBezTo>")
            ends.append(seg[-1])
        if closed:
            body.append("<a:close/>")
    attrs = f' fill="{fill}"' if fill else ""
    return f'<a:path w="{w}" h="{h}"{attrs}>{"".join(body)}</a:path>', ends


def cust_geom(paths):
    """A custom geometry as `EditPath::to_custom_geometry` writes one: a guide pair and a
    connection site for every point a command ends on, against the first path's size."""
    xml = [p for p, _ in paths]
    ends = [e for _, es in paths for e in es]
    w, h = re.search(r'w="(\d+)" h="(\d+)"', xml[0]).groups()
    gd = "".join(
        f'<a:gd name="csX{i}" fmla="*/ {round(x)} w {w}"/><a:gd name="csY{i}" fmla="*/ {round(y)} h {h}"/>'
        for i, (x, y) in enumerate(ends)
    )
    cxn = "".join(f'<a:cxn ang="0"><a:pos x="csX{i}" y="csY{i}"/></a:cxn>' for i in range(len(ends)))
    return (
        f'<a:custGeom><a:avLst/><a:gdLst>{gd}</a:gdLst><a:ahLst/><a:cxnLst>{cxn}</a:cxnLst>'
        f'<a:rect l="l" t="t" r="r" b="b"/><a:pathLst>{"".join(xml)}</a:pathLst></a:custGeom>'
    )


def shape(sid, name, xfrm, geometry):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm}{geometry}<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill>'
        '<a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr></p:sp>'
    )


def ellipse_edited(w, h):
    k = 4.0 / 3.0 * math.tan(math.pi / 8.0)
    rx, ry = w / 2, h / 2
    left, top, right, bottom = (0, ry), (rx, 0), (w, ry), (rx, h)
    segs = [
        ("C", (0, ry - k * ry), (rx - k * rx, 0), top),
        ("C", (rx + k * rx, 0), (w, ry - k * ry), right),
        ("C", (w, ry + k * ry), (rx + k * rx, h), bottom),
        ("C", (rx - k * rx, h), (0, ry + k * ry), left),
    ]
    dy = -200000
    moved = []
    for i, s in enumerate(segs):
        s = list(s)
        if i == 0:
            s[2] = (s[2][0], s[2][1] + dy)
            s[3] = (s[3][0], s[3][1] + dy)
        if i == 1:
            s[1] = (s[1][0], s[1][1] + dy)
        moved.append(tuple(s))
    return [path_xml(w, h, [(left, moved, True)])]


def written_cases():
    w, h = 2000000, 1000000
    return [
        ("ellipse-edited", (w, h), ellipse_edited(w, h)),
        (
            "rect-curved",
            (w, h),
            [path_xml(w, h, [((0, 0), [("C", (666667, -300000), (1333333, 0), (w, 0)), ("L", (w, h)), ("L", (0, h)), ("L", (0, 0))], True)])],
        ),
        (
            "open-line",
            (w, h),
            [path_xml(w, h, [((0, h), [("L", (w / 2, 0)), ("C", (w * 0.75, 0), (w, h / 2), (w, h))], False)], fill="none")],
        ),
        (
            "hole",
            (w, h),
            [path_xml(w, h, [
                ((0, 0), [("L", (w, 0)), ("L", (w, h)), ("L", (0, h)), ("L", (0, 0))], True),
                ((500000, 250000), [("L", (500000, 750000)), ("L", (1500000, 750000)), ("L", (1500000, 250000)), ("L", (500000, 250000))], True),
            ])],
        ),
        (
            "outside-box",
            (w, h),
            [path_xml(w, h, [((-400000, 500000), [("L", (w, 0)), ("L", (1000000, 1300000)), ("L", (-400000, 500000))], True)])],
        ),
        (
            "path-size",
            (w, h),
            [path_xml(1000, 500, [((0, 500), [("L", (500, 0)), ("C", (750, 0), (1000, 250), (1000, 500)), ("L", (0, 500))], True)])],
        ),
    ]


def written_deck(out):
    slides, cases = [], []
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"))
    for i, (name, (cx, cy), paths) in enumerate(written_cases()):
        sp = shape(2, name, box_xfrm(1524000, 1524000, cx, cy), cust_geom(paths))
        slides.append(Slide(slide_xml(sp), rels))
        cases.append({"deck": "written-custgeom", "slide": i + 1, "case": name, "geometry": cust_geom(paths)})
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "written-custgeom.pptx"), slides)
    return cases


CROP_CASES = [
    ("cropped-in", 'l="25000" r="25000"'),
    ("cropped-out", 'l="-25000" r="-25000"'),
    ("set-left-20", ""),
    ("set-left-minus-20", ""),
]


def crop_deck(out):
    image = png(400, 400, lambda x, y: (255 * x // 399, 255 * y // 399, 0))
    rels = relationships(
        ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml"),
        ("rIdPicture", IMAGE_REL, "../media/coded.png"),
    )
    slides, cases = [], []
    for i, (name, src) in enumerate(CROP_CASES):
        src_rect = f"<a:srcRect {src}/>" if src else "<a:srcRect/>"
        pic = (
            f'<p:pic><p:nvPicPr><p:cNvPr id="2" name="{name}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
            f'<p:blipFill><a:blip r:embed="rIdPicture"/>{src_rect}<a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f'<p:spPr>{box_xfrm(100 * EMU_PER_PT, 100 * EMU_PER_PT, 200 * EMU_PER_PT, 100 * EMU_PER_PT)}'
            '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
        )
        slides.append(Slide(slide_xml(pic), rels, {"coded.png": image}))
        cases.append({"deck": "crop", "slide": i + 1, "case": name, "src_rect": src})
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "crop.pptx"), slides)
    return cases


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    cases = written_deck(out) + crop_deck(out)
    with open(os.path.join(out, "manifest.json"), "w") as f:
        json.dump(cases, f, indent=1)


if __name__ == "__main__":
    main()
