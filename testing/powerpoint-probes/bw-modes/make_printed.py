"""Writes the decks PowerPoint prints for this probe: what its print path makes of a deck's own print
settings (`p:prnPr`), of every `bwMode` and of the objects a slide holds, and where a slide stands on
the paper.

Usage: python3 -I make_printed.py <out dir>
Writes into <out dir>:
- colours-clr.pptx, colours-gray.pptx, colours-bw.pptx: the same slides (960 x 540 pt) under each
  `p:prnPr@clrMode`: the seven of make_decks.py, then texts, fills and effects, charts, a table, groups
  and backgrounds;
- frames-gray.pptx, frames-bw.pptx: charts and tables whose `p:graphicFrame` states each `bwMode`, in
  decks of their own, since PowerPoint may offer to repair them;
- paper-<case>.pptx: three slides, the second one hidden, whose whole ground is C00000 with a white
  field 40 pt in from every edge, under the cases of PAPERS (`scaleToFitPaper`, `frameSlides`,
  `hiddenSlides`, the slide's size);
- content-<case>.pptx: the first two of those slides under the cases of CONTENTS (`prnWhat` with a
  `clrMode`);
- printed.json: the slides of the colour and the frame decks, each with its items' boxes in points, and
  the cases of the other decks;
- jobs.tsv: the print jobs in the order they are to be made, one a line: the output, the deck, the PDF.
"""

import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "chart-3d"))
sys.path.insert(0, HERE)

from chart_parts import cat_ax, series, space, val_ax  # noqa: E402
from make_decks import (  # noqa: E402
    BASE, BG, BW_SLIDES, FIXTURES_COMMIT, IMAGE_REL, LAYOUT_REL, QUADS, SLIDES, attr)
from probe_deck import PML_NS, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
LINK_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
LAYOUT = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
PICTURE = ("rId3", IMAGE_REL, "../media/quads.png")
WIDE = (960, 540)
SHAPE_URI = "http://schemas.openxmlformats.org/drawingml/2006"


def solid(rgb, alpha=None):
    inner = f'<a:alpha val="{alpha}"/>' if alpha is not None else ""
    return f'<a:solidFill><a:srgbClr val="{rgb}">{inner}</a:srgbClr></a:solidFill>'


def line(rgb, points, extra=""):
    return f'<a:ln w="{round(points * 12700)}">{solid(rgb)}{extra}</a:ln>'


NO_LINE = "<a:ln><a:noFill/></a:ln>"


def paragraph(run_properties, text="Text", attributes="", paragraph_properties=""):
    return (f'<a:p><a:pPr algn="ctr">{paragraph_properties}</a:pPr><a:r><a:rPr lang="en-US" sz="3200" b="1"{attributes}>'
            f'{run_properties}<a:latin typeface="Arial"/></a:rPr><a:t>{text}</a:t></a:r></a:p>')


def shape(sid, box, look="", text="", mode=None, geometry="rect"):
    body = (f'<p:txBody><a:bodyPr anchor="ctr" lIns="0" tIns="0" rIns="0" bIns="0"/><a:lstStyle/>{text}</p:txBody>'
            if text else "")
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Item {sid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr{attr(mode)}>{xfrm(*box)}<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom>{look}</p:spPr>'
            f'{body}</p:sp>')


def grid(i, columns, size, gap, origin=(20, 20)):
    return (origin[0] + (i % columns) * (size[0] + gap[0]), origin[1] + (i // columns) * (size[1] + gap[1]), *size)


def slide_of(name, items, tree=None, rels=(), bg="", parts=None, ns=PML_NS):
    """A slide and its entry in printed.json: `items` maps each item's name to its box and markup."""
    markup = "".join(xml for _, _, xml in items) if tree is None else tree
    return (Slide(slide_xml(markup, bg=bg, ns=ns), relationships(LAYOUT, *rels), parts=parts or {}),
            {"slide": name, "items": [{"item": item, "box": box} for item, box, _ in items]})


def texts():
    dark = solid("1F3864") + NO_LINE
    cases = [
        ("red", "", paragraph(solid("FF0000"))),
        ("grey 808080", "", paragraph(solid("808080"))),
        ("white on 1F3864", dark, paragraph(solid("FFFFFF"))),
        ("the theme's text colour", "", paragraph("")),
        ("blue under a yellow highlight", "",
         paragraph(solid("0000FF") + '<a:highlight><a:srgbClr val="FFFF00"/></a:highlight>')),
        ("a red outline and no fill", "", paragraph(line("FF0000", 1.5) + "<a:noFill/>")),
        ("a gradient of C00000 to 0070C0", "", paragraph(
            '<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="C00000"/></a:gs><a:gs pos="100000">'
            '<a:srgbClr val="0070C0"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>')),
        ("green with a red shadow", "", paragraph(
            solid("00B050") + '<a:effectLst><a:outerShdw blurRad="0" dist="50800" dir="2700000"><a:srgbClr val="FF0000"/>'
            '</a:outerShdw></a:effectLst>')),
        ("a link", "", '<a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="3200" b="1"><a:latin typeface="Arial"/>'
         '<a:hlinkClick r:id="rId4"/></a:rPr><a:t>Text</a:t></a:r></a:p>'),
        ("a green bullet before red text", "", paragraph(
            solid("FF0000"), paragraph_properties='<a:buClr><a:srgbClr val="00B050"/></a:buClr><a:buFont typeface="Arial"/>'
            '<a:buChar char="&#9632;"/>')),
        ("half transparent red", "", paragraph(solid("FF0000", 50000))),
        ("yellow on yellow", solid("FFFF00") + NO_LINE, paragraph(solid("FFC000"))),
        ("white on FFC000", solid("FFC000") + NO_LINE, paragraph(solid("FFFFFF"))),
        ("black on black", solid("000000") + NO_LINE, paragraph(solid("000000"))),
        ("a red underline", "", paragraph(solid("0070C0") + f'<a:uFill>{solid("FF0000")}</a:uFill>', attributes=' u="heavy"')),
        ("white without a fill", "", paragraph(solid("FFFFFF"))),
    ]
    items = [(name, grid(i, 4, (210, 100), (20, 30)), None) for i, (name, _, _) in enumerate(cases)]
    items = [(name, box, shape(i + 2, box, cases[i][1] or "<a:noFill/>" + NO_LINE, cases[i][2]))
             for i, (name, box, _) in enumerate(items)]
    return slide_of("texts", items, rels=(("rId4", LINK_REL + '" TargetMode="External', "https://example.com/"),))


def looks():
    blue = solid("4472C4") + NO_LINE

    def effect(xml):
        return blue + f"<a:effectLst>{xml}</a:effectLst>"

    pattern = ('<a:pattFill prst="pct50"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFF00"/></a:bgClr>'
               '</a:pattFill>')
    cases = [
        ("an outer shadow of C00000", effect('<a:outerShdw blurRad="50800" dist="127000" dir="2700000"><a:srgbClr val="C00000"/>'
                                             '</a:outerShdw>')),
        ("an inner shadow of C00000", effect('<a:innerShdw blurRad="63500" dist="63500" dir="2700000"><a:srgbClr val="C00000"/>'
                                             '</a:innerShdw>')),
        ("a glow of 00B050", effect('<a:glow rad="127000"><a:srgbClr val="00B050"/></a:glow>')),
        ("a soft edge", effect('<a:softEdge rad="127000"/>')),
        ("a reflection", effect('<a:reflection stA="80000" endPos="40000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>')),
        ("a bevel", blue + '<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>'
         '<a:sp3d><a:bevelT w="190500" h="190500"/></a:sp3d>'),
        ("half transparent ED7D31", solid("ED7D31", 50000) + NO_LINE),
        ("pct50 of FF0000 on FFFF00", pattern + NO_LINE),
        ("a picture as fill", '<a:blipFill><a:blip r:embed="rId3"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>' + NO_LINE),
        ("a gradient line", "<a:noFill/>" + '<a:ln w="127000"><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="C00000"/></a:gs>'
         '<a:gs pos="100000"><a:srgbClr val="0070C0"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill></a:ln>'),
        ("a dashed line of ED7D31", "<a:noFill/>" + line("ED7D31", 6, '<a:prstDash val="dash"/>')),
        ("FFF2CC with a line of BFBFBF", solid("FFF2CC") + line("BFBFBF", 3)),
        ("white with a white line", solid("FFFFFF") + line("FFFFFF", 3)),
        ("no fill with a red line", "<a:noFill/>" + line("FF0000", 3)),
        ("1F3864 with a line of FFC000", solid("1F3864") + line("FFC000", 6)),
        ("a pattern line", solid("FFFFFF") + '<a:ln w="127000">' + pattern + "</a:ln>"),
    ]
    items = [(name, grid(i, 4, (190, 90), (40, 40), (30, 20)), look) for i, (name, look) in enumerate(cases)]
    items = [(name, box, shape(i + 2, box, look)) for i, (name, box, look) in enumerate(items)]
    return slide_of("looks", items, rels=(PICTURE,))


def frame(sid, box, inner, kind, mode=None):
    return (f'<p:graphicFrame{attr(mode)}><p:nvGraphicFramePr><p:cNvPr id="{sid}" name="Item {sid}"/><p:cNvGraphicFramePr/><p:nvPr/>'
            f'</p:nvGraphicFramePr>{xfrm(*box, tag="p:xfrm")}<a:graphic><a:graphicData uri="{SHAPE_URI}/{kind}">{inner}'
            '</a:graphicData></a:graphic></p:graphicFrame>')


FRAME_MODES = [None, "auto", "gray", "white", "blackWhite", "hidden"]


AXES = '<c:axId val="1"/><c:axId val="2"/>'
COLUMNS = ('<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
           f'{series(2)}<c:gapWidth val="80"/>{AXES}</c:barChart>{cat_ax()}{val_ax()}')
LINES = ('<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>'
         f'{series(3, kind="line")}{AXES}</c:lineChart>{cat_ax()}{val_ax()}')
PIE = f'<c:pieChart><c:varyColors val="1"/>{series(1, kind="pie")}<c:firstSliceAng val="0"/></c:pieChart>'


def charts(name, cases):
    """A slide of charts: each case is its name, its plot and its frame's mode."""
    items, parts, rels = [], {}, []
    legend = '<c:legend><c:legendPos val="b"/><c:overlay val="0"/></c:legend>'
    for i, (item, plot, mode) in enumerate(cases):
        box = grid(i, 3, (290, 230), (20, 20))
        part = f"{name.replace(' ', '-')}-{i + 1}.xml"
        parts[f"ppt/charts/{part}"] = (CHART_TYPE, space(plot, view="", walls="", legend=legend))
        rels.append((f"rId{i + 10}", CHART_REL, f"../charts/{part}"))
        inner = ('<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
                 f'r:id="rId{i + 10}"/>')
        items.append((item, box, frame(i + 2, box, inner, "chart", mode)))
    return slide_of(name, items, rels=rels, parts=parts)


def tables(name, modes):
    """A slide of one table a mode of `modes`."""
    def cell(text, fill, colour):
        border = "".join(f'<a:{side} w="38100">{solid(rgb)}</a:{side}>' for side, rgb in
                         (("lnL", "FF0000"), ("lnR", "FF0000"), ("lnT", "00B050"), ("lnB", "00B050")))
        return (f'<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="2000" b="1">{solid(colour)}'
                f'<a:latin typeface="Arial"/></a:rPr><a:t>{text}</a:t></a:r></a:p></a:txBody><a:tcPr>{border}{fill}</a:tcPr></a:tc>')

    def row(cells):
        return f'<a:tr h="{round(70 * 12700)}">{"".join(cells)}</a:tr>'

    table = ("<a:tbl><a:tblPr/><a:tblGrid>" + f'<a:gridCol w="{round(145 * 12700)}"/>' * 2 + "</a:tblGrid>"
             + row([cell("Head", solid("4472C4"), "FFFFFF"), cell("Head", solid("1F3864"), "FFFFFF")])
             + row([cell("Cell", solid("CFD5EA"), "FF0000"), cell("Cell", "<a:noFill/>", "0000FF")])
             + row([cell("Cell", solid("FFFFFF"), "000000"), cell("Cell", solid("C00000"), "FFC000")]) + "</a:tbl>")
    items = []
    for i, mode in enumerate(modes):
        box = grid(i, 3, (290, 210), (20, 40))
        items.append((f"a table, {mode or 'no mode'}", box, frame(i + 2, box, table, "table", mode)))
    return slide_of(name, items)


GROUP_MODES = [None, "auto", "clr", "gray", "white", "black", "blackWhite", "hidden"]
CHILD_MODES = [None, "auto", "gray", "black"]


def groups():
    items, tree = [], ""
    for row, mode in enumerate(GROUP_MODES):
        children = ""
        for column, child in enumerate(CHILD_MODES):
            box = (30 + column * 230, 16 + row * 64, 200, 48)
            sid = 100 + row * 10 + column
            children += shape(sid, box, solid("ED7D31") + line("4472C4", 6), paragraph(solid("70AD47")), child)
            items.append((f"in a group of {mode or 'no mode'}, {child or 'no mode'}", box, ""))
        box = (30, 16 + row * 64, 890, 48)
        inner = xfrm(*box).replace("</a:xfrm>", "") + "".join(
            f'<a:{tag} {a}="{round(box[k] * 12700)}" {b}="{round(box[k + 1] * 12700)}"/>'
            for tag, a, b, k in (("chOff", "x", "y", 0), ("chExt", "cx", "cy", 2))) + "</a:xfrm>"
        tree += (f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{row + 2}" name="Group {row + 2}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
                 f'<p:grpSpPr{attr(mode)}>{inner}</p:grpSpPr>{children}</p:grpSp>')
    return slide_of("groups", items, tree=tree)


GRADIENT_BG = ('<p:bg><p:bgPr><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="C00000"/></a:gs><a:gs pos="100000">'
               '<a:srgbClr val="0070C0"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill><a:effectLst/></p:bgPr></p:bg>')
PICTURE_BG = ('<p:bg><p:bgPr><a:blipFill><a:blip r:embed="rId3"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:effectLst/>'
              "</p:bgPr></p:bg>")
STYLE_BG = '<p:bg><p:bgRef idx="1001"><a:schemeClr val="accent2"/></p:bgRef></p:bg>'


def backgrounds():
    cases = [(f"5B9BD5, {mode}", BG.replace("<p:bg>", f"<p:bg{attr(mode)}>"))
             for mode in ("clr", "auto", "gray", "ltGray", "white", "blackWhite", "black", "hidden")]
    cases += [("a gradient, no mode", GRADIENT_BG), ("a picture, no mode", PICTURE_BG), ("the theme's fill 1001 of accent2", STYLE_BG)]
    out = []
    for name, bg in cases:
        boxes = [("the ground", (20, 20, 120, 120), ""),
                 ("a shape", (380, 200, 200, 140), solid("ED7D31") + line("4472C4", 6)),
                 ("a text", (640, 200, 200, 140), "<a:noFill/>" + NO_LINE)]
        tree = (shape(2, boxes[1][1], boxes[1][2], paragraph(solid("70AD47")))
                + shape(3, boxes[2][1], boxes[2][2], paragraph("")))
        out.append(slide_of(f"a background of {name}", boxes, tree=tree, rels=(PICTURE,), bg=bg))
    return out


def ground(number, hidden=False):
    """A slide whose extent on the paper is seen: C00000 to every edge and a white field inside."""
    def slide(size):
        w, h = size
        tree = (shape(2, (0, 0, w, h), solid("C00000") + NO_LINE) + shape(3, (40, 40, w - 80, h - 80), solid("FFFFFF") + NO_LINE)
                + shape(4, (w / 2 - 60, h / 2 - 40, 120, 80), "<a:noFill/>" + NO_LINE, paragraph(solid("0070C0"), str(number))))
        xml = slide_xml(tree)
        return Slide(xml.replace("<p:sld ", '<p:sld show="0" ', 1) if hidden else xml, relationships(LAYOUT))
    return slide


GROUNDS = [ground(1), ground(2, hidden=True), ground(3)]

# name: the attributes of p:prnPr and the slide's size.
PAPERS = {
    "none": (None, WIDE),
    "plain": ("", WIDE),
    "fit": ('scaleToFitPaper="1"', WIDE),
    "frame": ('frameSlides="1"', WIDE),
    "fit-frame": ('scaleToFitPaper="1" frameSlides="1"', WIDE),
    "no-hidden": ('hiddenSlides="0"', WIDE),
    "hidden": ('hiddenSlides="1"', WIDE),
    "4x3": ("", (720, 540)),
    "tall": ("", (540, 960)),
    "tall-fit": ('scaleToFitPaper="1"', (540, 960)),
    "small": ("", (360, 270)),
    "small-fit": ('scaleToFitPaper="1"', (360, 270)),
}

CONTENTS = {
    "notes-gray": 'prnWhat="notes" clrMode="gray"',
    "notes-bw": 'prnWhat="notes" clrMode="bw"',
    "handouts1": 'prnWhat="handouts1"',
    "handouts1-frame": 'prnWhat="handouts1" frameSlides="1"',
    "handouts6-gray": 'prnWhat="handouts6" clrMode="gray"',
    "handouts6-bw": 'prnWhat="handouts6" clrMode="bw" frameSlides="1"',
    "outline": 'prnWhat="outline"',
}


def write(path, slides, settings, size=WIDE):
    """The deck of `slides` whose p:prnPr holds `settings` (none at all for None)."""
    printed = f"<p:prnPr {settings}/>".replace(" />", "/>") if settings is not None else ""
    base = deck_at(FIXTURES_COMMIT, BASE)
    presentation = zipfile.ZipFile(base).read("ppt/presentation.xml").decode()
    old = '<p:sldSz cx="9144000" cy="5143500"/>'
    assert presentation.count(old) == 1
    new = f'<p:sldSz cx="{size[0] * 12700}" cy="{size[1] * 12700}"/>'
    base.seek(0)
    write_deck(base, path, slides, replace={
        "ppt/presentation.xml": presentation.replace(old, new).encode(),
        "ppt/presProps.xml": ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
                              f"<p:presentationPr {PML_NS}>{printed}</p:presentationPr>").encode()})


def main(out):
    os.makedirs(out, exist_ok=True)
    made = [texts(), looks(), charts("charts", [("columns", COLUMNS, None), ("lines", LINES, None), ("a pie", PIE, None)]),
            tables("a table", [None]), groups(), *backgrounds()]
    framed = [charts("charts by mode", [(f"columns, {mode or 'no mode'}", COLUMNS, mode) for mode in FRAME_MODES]),
              tables("tables by mode", FRAME_MODES)]
    slides = [*BW_SLIDES, *(slide for slide, _ in made)]
    # The pictures are in the first slide's media.
    entries = [{"slide": name} for name in SLIDES] + [entry for _, entry in made]
    jobs = []
    for mode in ("clr", "gray", "bw"):
        write(os.path.join(out, f"colours-{mode}.pptx"), slides, f'clrMode="{mode}"')
        jobs.append(("stated", f"colours-{mode}"))
    jobs.insert(1, ("slides-black-and-white", "colours-clr"))
    for name, (settings, size) in PAPERS.items():
        write(os.path.join(out, f"paper-{name}.pptx"), [make(size) for make in GROUNDS], settings, size)
        jobs.append(("stated", f"paper-{name}"))
    for name, settings in CONTENTS.items():
        write(os.path.join(out, f"content-{name}.pptx"), [make(WIDE) for make in GROUNDS[:2]], settings)
        jobs.append(("stated", f"content-{name}"))
    for mode in ("gray", "bw"):
        write(os.path.join(out, f"frames-{mode}.pptx"), [slide for slide, _ in framed], f'clrMode="{mode}"')
        jobs.append(("stated", f"frames-{mode}"))
    with open(os.path.join(out, "printed.json"), "w") as f:
        json.dump({"size": WIDE, "slides": entries, "frames": [entry for _, entry in framed],
                   "papers": {name: {"settings": settings, "size": size} for name, (settings, size) in PAPERS.items()},
                   "contents": CONTENTS}, f, indent=1)
    with open(os.path.join(out, "jobs.tsv"), "w") as f:
        for output, deck in jobs:
            pdf = f"{deck}.pdf" if output == "stated" else f"{deck}-{output}.pdf"
            f.write(f"{output}\t{deck}.pptx\t{pdf}\n")


if __name__ == "__main__":
    main(sys.argv[1])
