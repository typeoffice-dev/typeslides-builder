"""Writes the timing-tree probe's base deck: slides of plain boxes and column, pie and line charts
without effects, which measure.applescript then animates through PowerPoint's own `add effect`,
so the timing XML PowerPoint writes for after effects, repeats, triggers and chart builds can be
read (README.md).

Usage: python3 -I make_probe.py <out.pptx>
       python3 -I make_probe.py --shapes <out dir>
The second form writes one deck per timing-tree shape (`shape-<name>.pptx`), each a slide of two
boxes whose one click holds that shape, for the open probe (README.md, 「What PowerPoint keeps」).
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
CHART_NS = (
    'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
SMOOTH = '<c:smooth val="0"/>'
CATEGORIES = ["Q1", "Q2", "Q3", "Q4"]
SERIES = [("North", "4472C4", [18, 24, 21, 30]), ("South", "ED7D31", [12, 9, 15, 11]), ("East", "70AD47", [6, 8, 5, 9])]


def rect(spid, box, rgb):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="box {spid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )


def cache(kind, values):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    fmt = "<c:formatCode>General</c:formatCode>" if kind == "num" else ""
    return f'<c:{kind}Lit>{fmt}<c:ptCount val="{len(values)}"/>{pts}</c:{kind}Lit>'


def chart_part(kind):
    """A chart part of `kind` (`bar`, `pie`, `line`) over SERIES and CATEGORIES, values stated as
    literals so no workbook is needed."""
    series = SERIES[:1] if kind == "pie" else SERIES
    sers = ""
    for i, (name, rgb, values) in enumerate(series):
        look = (
            f'<c:spPr><a:ln w="38100"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>'
            '<c:marker><c:symbol val="circle"/><c:size val="9"/></c:marker>'
            if kind == "line"
            else ("" if kind == "pie" else f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr>')
        )
        sers += (
            f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>{name}</c:v></c:tx>{look}'
            f'<c:cat>{cache("str", CATEGORIES)}</c:cat><c:val>{cache("num", values)}</c:val>'
            f"{SMOOTH if kind == 'line' else ''}</c:ser>"
        )
    axes = (
        '<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
        '<c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        '<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/>'
        '</c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/>'
        '</c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="0"/>'
        '<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/>'
        '<c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>'
    )
    if kind == "bar":
        plot = (
            f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
            f'<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{axes}'
        )
    elif kind == "line":
        plot = (
            f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}<c:marker val="1"/>'
            f'<c:axId val="1"/><c:axId val="2"/></c:lineChart>{axes}'
        )
    else:
        plot = f'<c:pieChart><c:varyColors val="1"/>{sers}<c:firstSliceAng val="0"/></c:pieChart>'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {CHART_NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/>'
        f'<c:plotArea><c:layout/>{plot}</c:plotArea><c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend>'
        '<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        '<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>'
    )


def chart_frame(spid, box):
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{spid}" name="chart {spid}"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(*box, tag="p:xfrm")}<a:graphic><a:graphicData '
        'uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart '
        'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/></a:graphicData></a:graphic>'
        "</p:graphicFrame>"
    )


BOXES = [(2, (120, 170, 200, 200), "4472C4"), (3, (380, 170, 200, 200), "ED7D31"), (4, (640, 170, 200, 200), "70AD47")]
# Box slides first, then one chart slide per kind: (kind, how many slides of it).
BOX_SLIDES = 4
CHARTS = [("bar", 5), ("pie", 1), ("line", 2)]


def main(out):
    layout = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
    slides = []
    for _ in range(BOX_SLIDES):
        tree = "".join(rect(*b) for b in BOXES)
        slides.append(Slide(slide_xml(tree), relationships(layout)))
    n = 0
    for kind, count in CHARTS:
        for _ in range(count):
            n += 1
            name = f"ppt/charts/chart{n}.xml"
            rels = relationships(layout, ("rId2", CHART_REL, f"../charts/chart{n}.xml"))
            tree = chart_frame(2, (80, 60, 800, 420))
            slides.append(Slide(slide_xml(tree), rels, parts={name: (CHART_TYPE, chart_part(kind).encode())}))
    write_deck(BASE, out, slides)


TURN = (
    '<p:animRot by="21600000"><p:cBhvr><p:cTn id="{id}" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="2"/>'
    "</p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"
)


def node(kind, inner, preset=False):
    """A `p:par`, `p:seq` or `p:excl` holding `inner`; `preset` gives it an effect's attributes."""
    attrs = ' presetID="8" presetClass="emph" presetSubtype="0" nodeType="clickEffect"' if preset else ""
    return (
        f'<p:{kind}><p:cTn id="{{id}}"{attrs} fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
        f"<p:childTnLst>{inner}</p:childTnLst></p:cTn></p:{kind}>"
    )


def numbered(xml):
    """`xml` with each `{id}` given the next time node id from 4."""
    parts = xml.split("{id}")
    return "".join(p + (str(4 + i) if i < len(parts) - 1 else "") for i, p in enumerate(parts))


def effect_tree(click_body, beside=""):
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
        '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
        f'<p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst>'
        f"{numbered(click_body)}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:seq>{beside}"
        "</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
    )


# (name, click body, what sits beside the main sequence): the shapes PowerPoint 16.114 was opened with.
SHAPES = [
    ("control", node("par", node("par", TURN, preset=True)), ""),
    ("effect-in-click", node("par", TURN, preset=True), ""),
    ("effect-without-preset", node("par", node("par", TURN)), ""),
    ("excl-beside-main", node("par", node("par", TURN, preset=True)),
     '<p:excl><p:cTn id="90" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn></p:excl>'),
    ("par-holds-effect", node("par", node("par", node("par", TURN, preset=True))), ""),
    ("par-in-effect", node("par", node("par", node("par", TURN), preset=True)), ""),
    ("seq-in-effect", node("par", node("par", node("seq", TURN), preset=True)), ""),
    ("excl-in-effect", node("par", node("par", node("excl", TURN), preset=True)), ""),
    ("excl-holds-effect", node("par", node("excl", node("par", TURN, preset=True))), ""),
]


def shapes(out):
    layout = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
    for name, body, beside in SHAPES:
        tree = "".join(rect(*b) for b in BOXES[:2])
        xml = slide_xml(tree).replace("</p:clrMapOvr>", "</p:clrMapOvr>" + effect_tree(body, beside))
        write_deck(BASE, os.path.join(out, f"shape-{name}.pptx"), [Slide(xml, relationships(layout))])


if __name__ == "__main__":
    if sys.argv[1] == "--shapes":
        shapes(sys.argv[2])
    else:
        main(sys.argv[1])
