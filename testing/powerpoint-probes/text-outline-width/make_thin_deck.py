"""Writes thin-outlines.pptx, plain-outlines.pptx, other-outlines.pptx, solid-outlines.pptx, solid-sizes.pptx and
thin-outlines.json into <out-dir>: how wide PowerPoint draws the outline of letters, and the line of a shape, that is stated very thin.

One width a slide on a 720 x 405 pt slide, from none and 0 over 1 EMU to 2 pt, and six things in it beside
each other: a 100 pt Arial `H` without a fill, one with a reflection, a yellow one, a yellow one with a
reflection, a square without a fill, and one with a reflection. PowerPoint keeps a reflection in the PDF it
saves as a picture of what is reflected, 300 pixels to the inch, which holds the outline as it is drawn.
plain-outlines.pptx holds the `H` and the square without a fill alone, to be saved as pictures one by one;
other-outlines.pptx holds, to be saved so too, an `H` in a box turned by 30 degrees, a square turned by 30 degrees,
a slanted connector with an arrowhead, a dashed square, the borders of a table and the lines of a chart.
solid-outlines.pptx holds, to be saved so too, a 3-D column, pie, area and line chart a slide, their series, axes and
gridlines in a line of the width.
solid-sizes.pptx holds six 3-D charts of one kind a slide in boxes of six sizes, their lines 1 and 2 pt wide: column charts in
four views, then pies.
thin-outlines.json holds the width of each slide of each deck in EMU, `null` where none is stated.

Usage: python3 -I make_thin_deck.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
WIDTHS = [None, 0, 1, 100, 500, 1000, 1270, 2000, 3175, 4763, 6350, 7938, 9525, 12700, 19050, 25400]
SOLID_WIDTHS = [None, 0, 500, 3175, 9525, 12700, 19050, 25400]
YELLOW = '<a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill>'
REFLECTION = (
    '<a:effectLst><a:reflection stA="100000" endA="100000" endPos="100000" dir="5400000" sy="-100000" algn="bl" '
    'rotWithShape="0"/></a:effectLst>'
)


def outline(width, more="", name="a:ln"):
    stated = "" if width is None else f' w="{width}"'
    return f'<{name}{stated}><a:solidFill><a:srgbClr val="000000"/></a:solidFill>{more}</{name}>'


def turned(at, angle):
    return at.replace("<a:xfrm>", f'<a:xfrm rot="{angle * 60000}">') if angle else at


def letters(ident, x, width, fill, effects="", angle=0):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="letters {ident}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{turned(xfrm(x, 50, 100, 120), angle)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        '<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0"/><a:lstStyle/><a:p><a:r>'
        f'<a:rPr lang="en-US" sz="10000">{outline(width)}{fill}{effects}<a:latin typeface="Arial"/></a:rPr><a:t>H</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def square(ident, x, width, effects="", angle=0, more=""):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="square {ident}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'{turned(xfrm(x, 80, 80, 80), angle)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>{outline(width, more)}{effects}</p:spPr></p:sp>'
    )


def connector(ident, width):
    return (
        f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{ident}" name="connector {ident}"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>'
        f'{xfrm(300, 80, 90, 60)}<a:prstGeom prst="line"><a:avLst/></a:prstGeom>{outline(width, """<a:tailEnd type="triangle"/>""")}</p:spPr></p:cxnSp>'
    )


def frame(ident, name, place, uri, inside):
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{ident}" name="{name}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(*place, "p:xfrm")}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/{uri}">{inside}</a:graphicData></a:graphic></p:graphicFrame>'
    )


def table(ident, width):
    borders = "".join(outline(width, name=f"a:{side}") for side in ("lnL", "lnR", "lnT", "lnB"))
    cell = f"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody><a:tcPr>{borders}<a:noFill/></a:tcPr></a:tc>"
    row = f'<a:tr h="{40 * 12700}">{cell * 2}</a:tr>'
    grid = f'<a:gridCol w="{60 * 12700}"/>' * 2
    return frame(ident, "table", (40, 260, 120, 80), "table", f"<a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{row * 2}</a:tbl>")


def points(values):
    return "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))


def series(i, name, look, values):
    return (
        f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:spPr>{look}</c:spPr>{name}'
        f'<c:cat><c:strRef><c:f>Sheet1!$A$2:$A$4</c:f><c:strCache><c:ptCount val="3"/>{points("ABC")}</c:strCache></c:strRef></c:cat>'
        f'<c:val><c:numRef><c:f>Sheet1!${"BC"[i]}$2:${"BC"[i]}$4</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="3"/>'
        f"{points(values)}</c:numCache></c:numRef></c:val>"
    )


def chart_part(width):
    """Columns without a fill and a line over them, their axes and gridlines, every line `width` wide."""
    line = outline(width)
    axes = '<c:axId val="1"/><c:axId val="2"/>'
    scale = '<c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
    ticks = '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="none"/>'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/>'
        "<c:plotArea><c:layout/>"
        f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
        f"""{series(0, '<c:invertIfNegative val="0"/>', f"<a:noFill/>{line}", [10, 20, 15])}</c:ser><c:gapWidth val="100"/>{axes}</c:barChart>"""
        f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>'
        f"""{series(1, '<c:marker><c:symbol val="none"/></c:marker>', line, [18, 8, 12])}<c:smooth val="0"/></c:ser><c:marker val="1"/>{axes}</c:lineChart>"""
        f'<c:catAx><c:axId val="1"/>{scale}<c:axPos val="b"/>{ticks}<c:spPr>{line}</c:spPr><c:crossAx val="2"/><c:crosses val="autoZero"/>'
        '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
        f'<c:valAx><c:axId val="2"/>{scale}<c:axPos val="l"/><c:majorGridlines><c:spPr>{line}</c:spPr></c:majorGridlines><c:numFmt formatCode="General" sourceLinked="1"/>'
        f'{ticks}<c:spPr>{line}</c:spPr><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>'
        '</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>'
    ).encode()


def solid_chart_part(kind, width, view=None):
    """A 3-D chart of `kind` with one series of white bodies, every line `width` wide, seen as `view`, the content of its `c:view3D`, states."""
    line = outline(width)
    look = f'<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>{line}'
    axes = "" if kind == "pie" else '<c:axId val="1"/><c:axId val="2"/>' + ('<c:axId val="3"/>' if kind == "line" else '<c:axId val="0"/>')
    scale = '<c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
    ticks = '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="none"/>'
    grouping = '<c:grouping val="standard"/><c:varyColors val="0"/>'
    start, name, end = {
        "bar": ('<c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>', '<c:invertIfNegative val="0"/>', '<c:gapWidth val="100"/><c:shape val="box"/>'),
        "pie": ('<c:varyColors val="0"/>', "", ""),
        "area": (grouping, "", ""),
        "line": (grouping, "", ""),
    }[kind]
    group = f"<c:{kind}3DChart>{start}{series(0, name, look, [10, 20, 15])}</c:ser>{end}{axes}</c:{kind}3DChart>"
    plot = "" if kind == "pie" else (
        f'<c:catAx><c:axId val="1"/>{scale}<c:axPos val="b"/>{ticks}<c:spPr>{line}</c:spPr><c:crossAx val="2"/><c:crosses val="autoZero"/>'
        '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
        f'<c:valAx><c:axId val="2"/>{scale}<c:axPos val="l"/><c:majorGridlines><c:spPr>{line}</c:spPr></c:majorGridlines><c:numFmt formatCode="General" sourceLinked="1"/>'
        f'{ticks}<c:spPr>{line}</c:spPr><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>'
    )
    if kind == "line":
        plot += f'<c:serAx><c:axId val="3"/>{scale}<c:axPos val="b"/>{ticks}<c:spPr>{line}</c:spPr><c:crossAx val="1"/><c:crosses val="autoZero"/></c:serAx>'
    turned_by = view or '<c:rotX val="30"/><c:rotY val="0"/><c:rAngAx val="0"/>' if kind == "pie" or view else '<c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="1"/>'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/>'
        f"<c:view3D>{turned_by}</c:view3D><c:plotArea><c:layout/>{group}{plot}</c:plotArea>"
        '<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>'
    ).encode()


def solids(i, width):
    """The slide of `width`, the `i`-th, with its four 3-D charts."""
    kinds = ("bar", "pie", "area", "line")
    names = [f"chart{i * len(kinds) + n + 1}.xml" for n in range(len(kinds))]
    tree = "".join(
        frame(n + 2, kind, (15 + n % 2 * 350, 10 + n // 2 * 195, 340, 185), "chart",
              f'<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId{n + 2}"/>')
        for n, kind in enumerate(kinds)
    )
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), *((f"rId{n + 2}", CHART_REL, f"../charts/{name}") for n, name in enumerate(names)))
    return Slide(slide_xml(tree), rels, parts={f"ppt/charts/{name}": (CHART_TYPE, solid_chart_part(kind, width)) for name, kind in zip(names, kinds)})


# Where the charts of a slide of `solid_sizes` stand, in points.
PLACES = ((5, 5, 120, 80), (130, 5, 200, 130), (335, 5, 380, 240), (5, 140, 325, 260), (335, 250, 180, 150), (520, 250, 195, 60))
VIEWS = {
    "square to the page": '<c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="1"/>',
    "in perspective": '<c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="0"/><c:perspective val="30"/>',
    "from far": '<c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="0"/><c:perspective val="0"/>',
    "from above": '<c:rotX val="60"/><c:rotY val="45"/><c:rAngAx val="0"/><c:perspective val="100"/>',
}


def solid_sizes(i, kind, width, view):
    """A slide of 3-D charts of one kind in boxes of six sizes."""
    names = [f"chart{i * len(PLACES) + n + 1}.xml" for n in range(len(PLACES))]
    tree = "".join(
        frame(n + 2, kind, place, "chart", f'<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId{n + 2}"/>')
        for n, place in enumerate(PLACES)
    )
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), *((f"rId{n + 2}", CHART_REL, f"../charts/{name}") for n, name in enumerate(names)))
    return Slide(slide_xml(tree), rels, parts={f"ppt/charts/{name}": (CHART_TYPE, solid_chart_part(kind, width, view)) for name in names})


def other(i, width):
    """The slide of `width`, the `i`-th, with its chart."""
    tree = (
        letters(2, 20, width, "<a:noFill/>", angle=30)
        + square(3, 170, width, angle=30)
        + connector(4, width)
        + square(5, 430, width, more='<a:prstDash val="dash"/>')
        + table(6, width)
        + frame(7, "chart", (300, 200, 300, 180), "chart",
                '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>')
    )
    name = f"chart{i + 1}.xml"
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), ("rId2", CHART_REL, f"../charts/{name}"))
    return Slide(slide_xml(tree), rels, parts={f"ppt/charts/{name}": (CHART_TYPE, chart_part(width))})


def slide(width):
    return (
        letters(2, 20, width, "<a:noFill/>")
        + letters(3, 135, width, "<a:noFill/>", REFLECTION)
        + letters(4, 250, width, YELLOW)
        + letters(5, 365, width, YELLOW, REFLECTION)
        + square(6, 490, width)
        + square(7, 605, width, REFLECTION)
    )


def plain(width):
    return letters(2, 20, width, "<a:noFill/>") + square(3, 490, width)


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    for name, tree in (("thin-outlines", slide), ("plain-outlines", plain)):
        write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, f"{name}.pptx"), [Slide(slide_xml(tree(w)), rels) for w in WIDTHS])
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "other-outlines.pptx"), [other(i, w) for i, w in enumerate(WIDTHS)])
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "solid-outlines.pptx"), [solids(i, w) for i, w in enumerate(SOLID_WIDTHS)])
    sizes = [("bar", width, view) for view in VIEWS.values() for width in (12700, 25400)] + [("pie", width, None) for width in (12700, 25400)]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "solid-sizes.pptx"), [solid_sizes(i, *case) for i, case in enumerate(sizes)])
    with open(os.path.join(out, "thin-outlines.json"), "w") as f:
        json.dump({**{name: WIDTHS for name in ("thin-outlines", "plain-outlines", "other-outlines")}, "solid-outlines": SOLID_WIDTHS}, f)
    print(len(WIDTHS), "and", len(SOLID_WIDTHS), "slides")


if __name__ == "__main__":
    main()
