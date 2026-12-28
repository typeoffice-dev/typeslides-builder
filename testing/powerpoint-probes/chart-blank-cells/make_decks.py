"""Writes the chart blank cells probe: one chart per slide whose caches leave points out, hold `#N/A`, or
count more points than they hold, in every chart kind and under every `c:dispBlanksAs`, so PowerPoint's
drawing shows where each kind puts a point that has no value.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/blanks.pptx and <out dir>/slides.json, what each slide states.

Every plot area is placed by an inner manual layout (`PLOT`, fractions of the chart frame), so a mark's
place reads back as a category and a value.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

REPO = os.path.abspath(os.path.join(HERE, "../../.."))
BASE = os.path.join(REPO, "testing/consistency/decks/05_charts.pptx")
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
NS = (
    'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
# The chart frame, in points, and the plot area inside it, as fractions of the frame.
FRAME = (36, 36, 648, 333)
PLOT = (0.1, 0.08, 0.8, 0.78)
COLOURS = ["C00000", "0070C0", "00B050"]
NAMES = ["One", "Two", "Three"]
CATEGORIES = ["A", "B", "C", "D", "E", "F", "G", "H", "I"]
# A blank at the start, one alone inside, two together and one at the end.
ONE = [None, 20, 30, None, 10, None, None, 40, None]
TWO = [15, 10, None, 20, 25, 5, None, 10, 20]
NA = "#N/A"


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def points(values):
    return "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values) if v is not None)


def num(tag, values, column, count=None):
    n = len(values) if count is None else count
    return (
        f"<c:{tag}><c:numRef><c:f>Sheet1!${column}$2:${column}${n + 1}</c:f><c:numCache><c:formatCode>General</c:formatCode>"
        f'<c:ptCount val="{n}"/>{points(values)}</c:numCache></c:numRef></c:{tag}>'
    )


def cat(labels):
    if labels is None:
        return ""
    return (
        f'<c:cat><c:strRef><c:f>Sheet1!$A$2:$A${len(labels) + 1}</c:f><c:strCache><c:ptCount val="{len(labels)}"/>'
        f"{points(labels)}</c:strCache></c:strRef></c:cat>"
    )


def title(i):
    column = "BCD"[i]
    return (
        f'<c:tx><c:strRef><c:f>Sheet1!${column}$1</c:f><c:strCache><c:ptCount val="1"/>'
        f'<c:pt idx="0"><c:v>{NAMES[i]}</c:v></c:pt></c:strCache></c:strRef></c:tx>'
    )


def labels(**shown):
    flags = "".join(
        f'<c:{name} val="{int(shown.get(name, False))}"/>'
        for name in ("showLegendKey", "showVal", "showCatName", "showSerName", "showPercent", "showBubbleSize")
    )
    return (
        "<c:dLbls><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr>"
        f'<a:defRPr sz="900"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>{flags}</c:dLbls>'
    )


def marker(rgb):
    return (
        f'<c:marker><c:symbol val="square"/><c:size val="8"/><c:spPr>{solid(rgb)}<a:ln><a:noFill/></a:ln></c:spPr></c:marker>'
    )


def line(rgb, width=28575):
    return f'<c:spPr><a:ln w="{width}">{solid(rgb)}</a:ln></c:spPr>'


def fill(rgb):
    return f"<c:spPr>{solid(rgb)}<a:ln><a:noFill/></a:ln></c:spPr>"


TREND = (
    '<c:trendline><c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="7030A0"/></a:solidFill></a:ln></c:spPr>'
    '<c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="1"/></c:trendline>'
)


def errors(kind, direction=""):
    return (
        f'<c:errBars>{direction}<c:errBarType val="both"/><c:errValType val="{kind}"/><c:noEndCap val="0"/>'
        '<c:val val="1"/><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr></c:errBars>'
    )


def axes(kind, scale, percent):
    span = f'<c:max val="{scale[1]}"/><c:min val="{scale[0]}"/>' if scale else ""
    tail = (
        '<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        '<c:spPr><a:ln w="6350"><a:solidFill><a:srgbClr val="808080"/></a:solidFill></a:ln></c:spPr>'
    )
    code = "0%" if percent else "General"

    def value(id_, cross, pos, limits, between="between"):
        return (
            f'<c:valAx><c:axId val="{id_}"/><c:scaling><c:orientation val="minMax"/>{limits}</c:scaling><c:delete val="0"/>'
            f'<c:axPos val="{pos}"/><c:numFmt formatCode="{code}" sourceLinked="0"/>{tail}<c:crossAx val="{cross}"/>'
            f'<c:crosses val="autoZero"/><c:crossBetween val="{between}"/></c:valAx>'
        )

    if kind in ("scatter", "bubble"):
        return value(1, 2, "b", '<c:max val="10"/><c:min val="0"/>', "midCat") + value(2, 1, "l", span, "midCat")
    category = (
        '<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
        f'<c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="0"/>{tail}<c:crossAx val="2"/>'
        '<c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>'
    )
    out = category + value(2, 1, "l", span, "midCat" if kind in ("area", "surface3D") else "between")
    if kind in ("surface3D", "line3D"):
        out += (
            '<c:serAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
            '<c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
            '<c:crossAx val="1"/><c:crosses val="autoZero"/></c:serAx>'
        )
    return out


def chart(kind, series, blanks, *, cats=CATEGORIES, grouping=None, scale=(0, 50), na_blank=None, extra="",
          smooth=False, trend=False, error=None, radar="marker", xs=None, sizes=None, count=None, table=False, legend=False, label="showVal"):
    percent = grouping == "percentStacked"
    solid_kind = kind.endswith("3D")
    flat = kind.removesuffix("3D")
    body = ""
    for i, values in enumerate(series):
        rgb = COLOURS[i]
        head = f'<c:idx val="{i}"/><c:order val="{i}"/>{title(i)}'
        shown = labels(**{label: True}) if label else ""
        trending = TREND if trend else ""
        c = "BCD"[i]
        if flat in ("bar", "area"):
            invert = '<c:invertIfNegative val="0"/>' if flat == "bar" else ""
            bars = errors(error) if error else ""
            body += f"<c:ser>{head}{fill(rgb)}{invert}{shown}{trending}{bars}{cat(cats)}{num('val', values, c, count)}</c:ser>"
        elif flat in ("line", "stock"):
            bars = errors(error, '<c:errDir val="y"/>') if error else ""
            mark = "" if solid_kind else marker(rgb)
            look = fill(rgb) if solid_kind else line(rgb)
            last = "" if solid_kind else f'<c:smooth val="{int(smooth)}"/>'
            body += f"<c:ser>{head}{look}{mark}{shown}{trending}{bars}{cat(cats)}{num('val', values, c, count)}{last}</c:ser>"
        elif flat == "radar":
            look = fill(rgb) if radar == "filled" else line(rgb) + marker(rgb)
            body += f"<c:ser>{head}{look}{shown}{cat(cats)}{num('val', values, c, count)}</c:ser>"
        elif flat == "scatter":
            bars = errors(error, '<c:errDir val="y"/>') if error else ""
            x = num("xVal", (xs or [list(range(1, len(values) + 1))] * 3)[i], "A")
            body += f"<c:ser>{head}{line(rgb)}{marker(rgb)}{shown}{trending}{bars}{x}{num('yVal', values, c)}<c:smooth val=\"0\"/></c:ser>"
        elif flat == "bubble":
            x = num("xVal", (xs or [list(range(1, len(values) + 1))] * 3)[i], "A")
            size = num("bubbleSize", (sizes or [[4] * len(values)] * 3)[i], "E")
            body += (f'<c:ser>{head}{fill(rgb)}<c:invertIfNegative val="0"/>{shown}{x}{num("yVal", values, c)}{size}'
                     '<c:bubble3D val="0"/></c:ser>')
        elif flat in ("pie", "doughnut", "ofPie"):
            body += f"<c:ser>{head}{shown}{cat(cats)}{num('val', values, c, count)}</c:ser>"
        elif flat == "surface":
            body += f"<c:ser>{head}{cat(cats)}{num('val', values, c, count)}</c:ser>"
    ids = '<c:axId val="1"/><c:axId val="2"/>'
    if flat == "bar":
        stated = grouping or "clustered"
        overlap = "" if stated == "clustered" else '<c:overlap val="100"/>'
        gap = '<c:gapWidth val="50"/>'
        box = '<c:shape val="box"/>' if solid_kind else ""
        ids3 = ids + ('<c:axId val="0"/>' if solid_kind else "")
        group = (f'<c:{kind}Chart><c:barDir val="col"/><c:grouping val="{stated}"/><c:varyColors val="0"/>{body}{gap}{overlap}{box}'
                 f"{ids3}</c:{kind}Chart>")
    elif flat == "line":
        group = (f'<c:{kind}Chart><c:grouping val="{grouping or "standard"}"/><c:varyColors val="0"/>{body}{extra}'
                 + ('<c:gapDepth val="50"/>' if solid_kind else '<c:marker val="1"/>') + ids
                 + ('<c:axId val="3"/>' if solid_kind else "") + f"</c:{kind}Chart>")
    elif flat == "area":
        group = (f'<c:{kind}Chart><c:grouping val="{grouping or "standard"}"/><c:varyColors val="0"/>{body}{extra}{ids}'
                 + ('<c:axId val="0"/>' if solid_kind else "") + f"</c:{kind}Chart>")
    elif flat == "stock":
        group = f"<c:stockChart>{body}{extra}{ids}</c:stockChart>"
    elif flat == "radar":
        group = f'<c:radarChart><c:radarStyle val="{radar}"/><c:varyColors val="0"/>{body}{ids}</c:radarChart>'
    elif flat == "scatter":
        group = f'<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{body}{ids}</c:scatterChart>'
    elif flat == "bubble":
        group = f'<c:bubbleChart><c:varyColors val="0"/>{body}<c:bubbleScale val="30"/><c:showNegBubbles val="0"/>{ids}</c:bubbleChart>'
    elif flat == "pie":
        first = "" if solid_kind else '<c:firstSliceAng val="0"/>'
        group = f'<c:{kind}Chart><c:varyColors val="1"/>{body}{first}</c:{kind}Chart>'
    elif flat == "doughnut":
        group = f'<c:doughnutChart><c:varyColors val="1"/>{body}<c:firstSliceAng val="0"/><c:holeSize val="50"/></c:doughnutChart>'
    elif flat == "ofPie":
        group = (f'<c:ofPieChart><c:ofPieType val="pie"/><c:varyColors val="1"/>{body}<c:gapWidth val="100"/>'
                 '<c:splitType val="pos"/><c:splitPos val="2"/><c:secondPieSize val="75"/></c:ofPieChart>')
    else:
        group = f'<c:{kind}Chart><c:wireframe val="0"/>{body}<c:bandFmts/>{ids}<c:axId val="3"/></c:{kind}Chart>'
    axis = "" if flat in ("pie", "doughnut", "ofPie") else axes("surface3D" if flat == "surface" else kind if solid_kind else flat, scale, percent)
    grid = (
        '<c:dTable><c:showHorzBorder val="1"/><c:showVertBorder val="1"/><c:showOutline val="1"/><c:showKeys val="1"/></c:dTable>'
        if table else ""
    )
    x, y, w, h = PLOT
    layout = (
        '<c:layout><c:manualLayout><c:layoutTarget val="inner"/><c:xMode val="edge"/><c:yMode val="edge"/>'
        f'<c:x val="{x}"/><c:y val="{y}"/><c:w val="{w}"/><c:h val="{h}"/></c:manualLayout></c:layout>'
        if not table and not solid_kind else "<c:layout/>"
    )
    view = '<c:view3D><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="1"/></c:view3D>' if solid_kind else ""
    if solid_kind and flat in ("pie", "surface", "line"):
        view = '<c:view3D><c:rotX val="30"/><c:rotY val="20"/><c:rAngAx val="0"/><c:perspective val="30"/></c:view3D>'
    policy = f'<c:dispBlanksAs val="{blanks}"/>' if blanks else ""
    ext = "" if na_blank is None else (
        '<c:extLst><c:ext uri="{56B9EC1D-385E-4148-901F-78D8002777C0}" '
        'xmlns:c16r3="http://schemas.microsoft.com/office/drawing/2017/03/chart"><c16r3:dataDisplayOptions16>'
        f'<c16r3:dispNaAsBlank val="{int(na_blank)}"/></c16r3:dataDisplayOptions16></c:ext></c:extLst>'
    )
    key = '<c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend>' if legend else ""
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/>{view}<c:plotArea>{layout}'
        f'{group}{axis}{grid}</c:plotArea>{key}<c:plotVisOnly val="1"/>{policy}{ext}</c:chart>'
        '<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1000"/>'
        '</a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr></c:chartSpace>'
    ).encode()


def cases():
    """Every slide's `(name, chart part)`."""
    policies = [None, "gap", "zero", "span"]
    out = []

    def add(name, *args, **kwargs):
        out.append((name, chart(*args, **kwargs)))

    for kind in ("bar", "line", "area", "radar", "scatter"):
        for policy in policies:
            add(f"{kind} {policy}", kind, [ONE], policy)
    # Two series: what a blank does to the series over it.
    for kind in ("bar", "line", "area"):
        for grouping in ("stacked", "percentStacked"):
            for policy in ("gap", "zero", "span"):
                if kind == "bar" and policy == "span":
                    continue
                scale = (0, 1) if grouping == "percentStacked" else (0, 60)
                add(f"{kind} {grouping} {policy}", kind, [ONE, TWO], policy, grouping=grouping, scale=scale, label=None)
    # An error cell, alone and with the option that takes it for a blank.
    held = [None, 20, 30, NA, 10, NA, NA, 40, NA]
    for kind in ("bar", "line", "area", "radar", "scatter"):
        add(f"{kind} #N/A gap", kind, [held], "gap")
    add("line #N/A zero", "line", [held], "zero")
    add("line #N/A gap, as a blank", "line", [held], "gap", na_blank=True)
    add("line #N/A zero, as a blank", "line", [held], "zero", na_blank=True)
    add("line #N/A gap, not as a blank", "line", [held], "gap", na_blank=False)
    add("area #N/A gap, as a blank", "area", [held], "gap", na_blank=True)
    add("area #N/A zero", "area", [held], "zero")
    add("line stacked #N/A gap", "line", [held, TWO], "gap", grouping="stacked", scale=(0, 60), label=None)
    add("area stacked #N/A gap", "area", [held, TWO], "gap", grouping="stacked", scale=(0, 60), label=None)
    # Points of a scatter or a bubble chart with no X, no Y and no size.
    full = [10, 20, 30, 20, 10, 40, 30, 20, 10]
    holed = [1, 2, None, 4, 5, None, 7, 8, 9]
    for policy in ("gap", "zero", "span"):
        add(f"scatter blank x {policy}", "scatter", [full], policy, xs=[holed])
        add(f"bubble blank y {policy}", "bubble", [ONE], policy)
        add(f"bubble blank x {policy}", "bubble", [full], policy, xs=[holed])
        add(f"bubble blank size {policy}", "bubble", [full], policy, sizes=[[4, 4, None, 4, 4, None, 4, 4, 4]])
    add("scatter #N/A x gap", "scatter", [full], "gap", xs=[[1, 2, NA, 4, 5, NA, 7, 8, 9]])
    add("bubble #N/A y gap", "bubble", [held], "gap")
    # Slices.
    for policy in ("gap", "zero"):
        add(f"pie {policy}", "pie", [ONE], policy, legend=True)
        add(f"doughnut {policy}", "doughnut", [ONE, TWO], policy, legend=True)
    add("pie #N/A gap", "pie", [held], "gap", legend=True)
    add("ofPie gap", "ofPie", [[30, 20, None, 10, 5, None, 8]], "gap", cats=CATEGORIES[:7], legend=True)
    # Labels left out, and points counted past the last one held.
    add("bar blank category", "bar", [full], "gap", cats=["A", "B", None, "D", "E", None, "G", "H", None])
    add("bar no categories, counted", "bar", [[None, 20, 30]], "gap", cats=None, count=6)
    add("line no categories, counted", "line", [[None, 20, 30]], "zero", cats=None, count=6)
    # What is worked out from the points.
    for kind in ("bar", "line", "scatter"):
        for policy in ("gap", "zero", "span"):
            add(f"{kind} trendline {policy}", kind, [ONE], policy, trend=True, label=None)
    for error in ("fixedVal", "stdDev", "stdErr"):
        add(f"line error bars {error} gap", "line", [ONE], "gap", error=error, label=None)
        add(f"bar error bars {error} zero", "bar", [ONE], "zero", error=error, label=None)
    high_low = '<c:hiLowLines><c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr></c:hiLowLines>'
    up_down = '<c:upDownBars><c:gapWidth val="150"/><c:upBars/><c:downBars/></c:upDownBars>'
    drop = '<c:dropLines><c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr></c:dropLines>'
    for policy in ("gap", "zero", "span"):
        add(f"line high-low {policy}", "line", [ONE, TWO], policy, extra=high_low, label=None)
        add(f"line up-down {policy}", "line", [ONE, TWO], policy, extra=up_down, label=None)
        add(f"line drop lines {policy}", "line", [ONE], policy, extra=drop, label=None)
        add(f"line smooth {policy}", "line", [ONE], policy, smooth=True, label=None)
    add("stock gap", "stock", [ONE, TWO, full], "gap", extra=high_low, label=None)
    add("line data table gap", "line", [held], "gap", table=True)
    add("line data table zero", "line", [ONE], "zero", table=True)
    # The value axis chooses its own bounds.
    high = [None, 52, 58, None, 55, None, None, 60, None]
    for kind in ("line", "scatter", "bar"):
        for policy in ("gap", "zero"):
            add(f"{kind} automatic axis {policy}", kind, [high], policy, scale=None)
    # In depth.
    for kind in ("bar3D", "line3D", "area3D", "surface3D"):
        for policy in ("gap", "zero", "span"):
            if kind == "bar3D" and policy == "span":
                continue
            add(f"{kind} {policy}", kind, [ONE, TWO] if kind == "surface3D" else [ONE], policy, label=None)
    add("pie3D gap", "pie3D", [ONE], "gap", legend=True)
    # A filled radar.
    for policy in ("gap", "zero", "span"):
        add(f"radar filled {policy}", "radar", [ONE], policy, radar="filled", label=None)
    add("radar filled #N/A gap", "radar", [held], "gap", radar="filled", label=None)
    return out


def frame(name):
    x, y, w, h = FRAME
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="{name.replace("&", "&amp;")}"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(x, y, w, h, "p:xfrm")}<a:graphic>'
        '<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
        '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId2"/>'
        "</a:graphicData></a:graphic></p:graphicFrame>"
    )


def main(out):
    os.makedirs(out, exist_ok=True)
    slides, stated = [], []
    for i, (name, part) in enumerate(cases(), 1):
        slides.append(
            Slide(
                slide_xml(frame(name)),
                relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), ("rId2", CHART_REL, f"../charts/chart{i}.xml")),
                parts={f"ppt/charts/chart{i}.xml": (CHART_TYPE, part)},
            )
        )
        stated.append({"slide": i, "name": name})
    write_deck(BASE, os.path.join(out, "blanks.pptx"), slides)
    with open(os.path.join(out, "slides.json"), "w", encoding="utf-8") as f:
        json.dump(stated, f, indent=1)
    print(f"{len(slides)} slides")


if __name__ == "__main__":
    main(sys.argv[1])
