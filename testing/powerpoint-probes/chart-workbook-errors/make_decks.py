"""Writes the PowerPoint half of the chart workbook errors probe: one chart per slide whose second
point's cached value is spelled the way a workbook cell that holds an infinity, a NaN or an error
could be (`Infinity`, `INF`, `#NUM!`, `#N/A`, a point left out), so PowerPoint's drawing and its data
labels show how it takes each spelling.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/s<NN>.pptx, one deck per spelling, and <out dir>/slides.json, what each deck states.
"""

import io
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding the fixture the deck is written over (its masters and theme).
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
OUT = sys.argv[1]

CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
NS = (
    'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
# The chart frame, EMU: 36 pt in from the slide's top-left, 648 x 288 pt.
FRAME = (457200, 457200, 8229600, 3657600)
CATEGORIES = ["A", "B", "C", "D"]
# The values of the four points; the second is replaced by the slide's spelling.
VALUES = ["10", None, "30", "20"]
BAR = "4472C4"
LINE = "ED7D31"
MAX = 40


def points(second):
    """The cache points: the second one spelled `second`, or left out when `second` is None."""
    out = ""
    for i, v in enumerate(VALUES):
        v = second if i == 1 else v
        if v is not None:
            out += f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>'
    return out


def chart(kind, second, fixed):
    cats = "".join(f'<c:pt idx="{i}"><c:v>{c}</c:v></c:pt>' for i, c in enumerate(CATEGORIES))
    cat = f'<c:cat><c:strRef><c:f>Sheet1!$A$2:$A$5</c:f><c:strCache><c:ptCount val="4"/>{cats}</c:strCache></c:strRef></c:cat>'
    val = (
        '<c:val><c:numRef><c:f>Sheet1!$B$2:$B$5</c:f><c:numCache><c:formatCode>General</c:formatCode>'
        f'<c:ptCount val="4"/>{points(second)}</c:numCache></c:numRef></c:val>'
    )
    labels = (
        '<c:dLbls><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:showLegendKey val="0"/><c:showVal val="1"/>'
        '<c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>'
    )
    tx = '<c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>S</c:v></c:pt></c:strCache></c:strRef></c:tx>'
    if kind == "bar":
        ser = (
            f'<c:ser><c:idx val="0"/><c:order val="0"/>{tx}<c:spPr><a:solidFill><a:srgbClr val="{BAR}"/></a:solidFill></c:spPr>'
            f'<c:invertIfNegative val="0"/>{labels}{cat}{val}</c:ser>'
        )
        group = (
            '<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
            f'{ser}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>'
        )
    else:
        ser = (
            f'<c:ser><c:idx val="0"/><c:order val="0"/>{tx}'
            f'<c:spPr><a:ln w="38100"><a:solidFill><a:srgbClr val="{LINE}"/></a:solidFill></a:ln></c:spPr>'
            f'<c:marker><c:symbol val="square"/><c:size val="12"/><c:spPr><a:solidFill><a:srgbClr val="{LINE}"/></a:solidFill>'
            f'<a:ln><a:noFill/></a:ln></c:spPr></c:marker>{labels}{cat}{val}<c:smooth val="0"/></c:ser>'
        )
        group = (
            '<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>'
            f'{ser}<c:marker val="1"/><c:axId val="1"/><c:axId val="2"/></c:lineChart>'
        )
    scale = f'<c:max val="{MAX}"/><c:min val="0"/>' if fixed else ""
    cat_ax = (
        '<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
        '<c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        '<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/>'
        '<c:noMultiLvlLbl val="0"/></c:catAx>'
    )
    val_ax = (
        f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/>{scale}</c:scaling><c:delete val="0"/>'
        '<c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/>'
        '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        '<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>'
    )
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>'
        f'{group}{cat_ax}{val_ax}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        "</c:chartSpace>"
    )


def slide_xml():
    x, y, cx, cy = FRAME
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree>'
        '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></p:xfrm>'
        '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
        '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
        "</a:graphicData></a:graphic></p:graphicFrame></p:spTree></p:cSld>"
        "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


# (kind, spelling of the second point or None to leave it out, value axis fixed at 0 to 40)
SPECS = []
for second in ["20", "Infinity", "-Infinity", "INF", "-INF", "inf", "NaN", "#NUM!", "#N/A", "#DIV/0!", None, "1E+308", "1E+400", "0"]:
    SPECS.append(("bar", second, True))
for second in ["20", "Infinity", "#NUM!", "1E+308"]:
    SPECS.append(("bar", second, False))
for second in ["20", "Infinity", "#NUM!", "#N/A", None, "0"]:
    SPECS.append(("line", second, True))

os.makedirs(OUT, exist_ok=True)
base = deck_at(FIXTURES_COMMIT, BASE).getvalue()
for i, (kind, second, fixed) in enumerate(SPECS, 1):
    slide = Slide(
        slide_xml(),
        relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), ("rId2", CHART_REL, "../charts/chart1.xml")),
        parts={"ppt/charts/chart1.xml": (CHART_TYPE, chart(kind, second, fixed).encode())},
    )
    # One deck per slide: a spelling PowerPoint asks to repair must not hide the others.
    write_deck(io.BytesIO(base), os.path.join(OUT, f"s{i:02d}.pptx"), [slide])
with open(os.path.join(OUT, "slides.json"), "w") as f:
    json.dump(
        [{"deck": f"s{i:02d}", "kind": k, "second": s, "fixed_axis": fx} for i, (k, s, fx) in enumerate(SPECS, 1)],
        f,
        indent=1,
        ensure_ascii=False,
    )
print(len(SPECS), "decks")
