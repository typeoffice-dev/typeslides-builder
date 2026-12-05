"""The chart decks of the unprobed-rows probe: `c:crossAx`, the string caches' `c:ptCount`, a
multi-level reference's formula, a series' `c:bubble3D`, chart extensions under every candidate
URI, and the extended chart readings (a series' own fill against its format override, box and
whisker labels and outlier dots). `make_decks.py` writes them; each builder returns a list of
`(description, chart part bytes)`.
"""

import importlib.util
import os

HERE = os.path.dirname(os.path.abspath(__file__))
C_NS = (
    'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:c14="http://schemas.microsoft.com/office/drawing/2007/8/2/chart" '
    'xmlns:c16="http://schemas.microsoft.com/office/drawing/2014/chart"'
)
CATEGORIES = ["Q1", "Q2", "Q3", "Q4", "Q5"]
VALUES = [[18, 30, 12, 26, 20], [8, 14, 22, 6, 12]]
LINE_VALUES = [60, 20, 70, 40, 50]
COLOURS = ["FF0000", "0000FF"]
# Chart extension URIs no published source names with an element; the chart-space flags below
# are written under each.
CANDIDATE_URIS = [
    "{3C2C80D9-4B49-44C2-8194-55CA8864AB3D}", "{6EF5072C-3828-435D-A28F-83A8DC053EBC}",
    "{F5D05F6E-A05E-4728-AFD3-386EB277150F}", "{80E8E020-46F3-4229-B494-540C0E91B70C}",
    "{02939B4E-F6B6-470C-819A-426941589420}", "{C5897E43-82E2-4C41-B96C-FBF1F857EA46}",
    "{56B9EC1D-385E-4148-901F-78D8002777C0}", "{12BF07B7-CECC-457D-90D0-4EC4A377A18A}",
    "{E28EC0CA-F0BB-4C9C-879D-F8772B89E7AC}",
]


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def str_ref(values, count=None, formula="Sheet1!$A$2:$A$6"):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    n = len(values) if count is None else count
    return f'<c:strRef><c:f>{formula}</c:f><c:strCache><c:ptCount val="{n}"/>{pts}</c:strCache></c:strRef>'


def multi_ref(count=None, formula="Sheet1!$A$2:$B$6"):
    """Two levels of category labels: the quarters under two halves."""
    inner = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(CATEGORIES))
    outer = '<c:pt idx="0"><c:v>H1</c:v></c:pt><c:pt idx="3"><c:v>H2</c:v></c:pt>'
    n = len(CATEGORIES) if count is None else count
    return (f'<c:multiLvlStrRef><c:f>{formula}</c:f><c:multiLvlStrCache><c:ptCount val="{n}"/>'
            f'<c:lvl>{inner}</c:lvl><c:lvl>{outer}</c:lvl></c:multiLvlStrCache></c:multiLvlStrRef>')


def num_ref(values, formula="Sheet1!$B$2:$B$6"):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return (f'<c:numRef><c:f>{formula}</c:f><c:numCache><c:formatCode>General</c:formatCode>'
            f'<c:ptCount val="{len(values)}"/>{pts}</c:numCache></c:numRef>')


def space(plot, after=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {C_NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea>'
        f'<c:layout/>{plot}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        f'<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{after}</c:chartSpace>'
    ).encode()


def axis_line(rgb):
    return f'<c:spPr><a:ln w="25400">{solid(rgb)}</a:ln></c:spPr>'


def cat_ax(id_, cross, *, deleted=False, pos="b", orientation="minMax", crosses='<c:crosses val="autoZero"/>',
           tag="catAx", line="000000"):
    tail = ('<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>'
            if tag == "catAx" else '<c:auto val="1"/><c:lblOffset val="100"/><c:baseTimeUnit val="days"/>')
    return (
        f'<c:{tag}><c:axId val="{id_}"/><c:scaling><c:orientation val="{orientation}"/></c:scaling>'
        f'<c:delete val="{int(deleted)}"/><c:axPos val="{pos}"/><c:majorTickMark val="none"/>'
        f'<c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{axis_line(line)}'
        f'<c:crossAx val="{cross}"/>{crosses}{tail}</c:{tag}>'
    )


def val_ax(id_, cross, top, *, pos="l", crosses='<c:crosses val="autoZero"/>', line="808080"):
    return (
        f'<c:valAx><c:axId val="{id_}"/><c:scaling><c:orientation val="minMax"/><c:max val="{top}"/>'
        f'<c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>'
        '<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="out"/>'
        f'<c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{axis_line(line)}<c:crossAx val="{cross}"/>'
        f'{crosses}<c:crossBetween val="between"/><c:majorUnit val="{top // 4}"/></c:valAx>'
    )


def bar_series(cat):
    out = ""
    for i, (rgb, values) in enumerate(zip(COLOURS, VALUES)):
        out += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:spPr>{solid(rgb)}</c:spPr>'
                f'<c:invertIfNegative val="0"/><c:cat>{cat}</c:cat><c:val>{num_ref(values)}</c:val></c:ser>')
    return out


def bar_group(cat=None, axes=(1, 2)):
    cat = str_ref(CATEGORIES) if cat is None else cat
    return (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
            f'{bar_series(cat)}<c:gapWidth val="150"/><c:axId val="{axes[0]}"/><c:axId val="{axes[1]}"/></c:barChart>')


def line_group(axes=(3, 4)):
    return (f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:ser><c:idx val="2"/>'
            f'<c:order val="2"/><c:spPr><a:ln w="38100">{solid("00A000")}</a:ln></c:spPr>'
            f'<c:marker><c:symbol val="none"/></c:marker><c:cat>{str_ref(CATEGORIES)}</c:cat>'
            f'<c:val>{num_ref(LINE_VALUES)}</c:val><c:smooth val="0"/></c:ser><c:marker val="1"/>'
            f'<c:axId val="{axes[0]}"/><c:axId val="{axes[1]}"/></c:lineChart>')


def combo(cat1_cross=2, val4_cross=3, cat_tag="catAx"):
    """Columns on axes 1 and 2 (0 to 40) and a green line on axes 3 and 4 (0 to 80, right). The
    category axis 1 crosses its value axis at 10; the hidden category axis 3 runs from max to min,
    and the value axis 4 crosses its category axis at max. `cat1_cross` and `val4_cross` are the
    `c:crossAx` of axes 1 and 4."""
    plot = (bar_group() + line_group()
            + cat_ax(1, cat1_cross, crosses='<c:crossesAt val="10"/>', tag=cat_tag)
            + val_ax(2, 1, 40)
            + cat_ax(3, 4, deleted=True, orientation="maxMin")
            + val_ax(4, val4_cross, 80, pos="r", crosses='<c:crosses val="max"/>', line="00A000"))
    return space(plot)


def single(cat=None):
    return space(bar_group(cat) + cat_ax(1, 2) + val_ax(2, 1, 40))


def deck_charts():
    return [
        ("combo: axis 1 crosses axis 2 at 10, axis 4 crosses axis 3 (max to min) at max", combo()),
        ("combo: axis 1 names axis 4 as the one it crosses", combo(cat1_cross=4)),
        ("combo: axis 4 names axis 1 as the one it crosses", combo(val4_cross=1)),
        ("combo with a date axis 1 crossing axis 2", combo(cat_tag="dateAx")),
        ("combo with a date axis 1 naming axis 4", combo(cat1_cross=4, cat_tag="dateAx")),
        ("columns, string cache ptCount 5 of 5 points", single()),
        ("columns, string cache ptCount 7 of 5 points", single(str_ref(CATEGORIES, 7))),
        ("columns, string cache ptCount 3 of 5 points", single(str_ref(CATEGORIES, 3))),
        ("columns, two-level categories ptCount 5", single(multi_ref())),
        ("columns, two-level categories ptCount 7", single(multi_ref(7))),
        ("columns, two-level categories, formula pointing elsewhere",
         single(multi_ref(formula="Sheet9!$F$20:$G$24"))),
    ]


def ext_list(elements, uris):
    return "<c:extLst>" + "".join(
        f'<c:ext uri="{uri}">{element}</c:ext>' for element in elements for uri in uris) + "</c:extLst>"


def deck_chart_ext(uris=CANDIDATE_URIS):
    """Slide 1 a column chart; each later slide states one chart-space flag under every candidate
    URI (and `c14:pivotOptions` under the URI MS-ODRAWXML gives it)."""
    sketch = '<c14:sketchOptions><c14:inSketchMode val="1"/><c14:showSketchBtn val="0"/></c14:sketchOptions>'
    literal = '<c16:literalDataChart val="1"/>'
    pivot16 = '<c16:pivotOptions16><c16:showExpandCollapseFieldButtons val="1"/></c16:pivotOptions16>'
    pivot = ('<c:extLst><c:ext uri="{781A3756-C4B2-4CAC-9D66-4F8BD8637D16}"><c14:pivotOptions>'
             '<c14:dropZoneFilter val="1"/><c14:dropZoneCategories val="1"/><c14:dropZoneData val="1"/>'
             '<c14:dropZoneSeries val="1"/><c14:dropZonesVisible val="1"/></c14:pivotOptions></c:ext></c:extLst>')
    plot = bar_group() + cat_ax(1, 2) + val_ax(2, 1, 40)
    return [
        ("base", space(plot)),
        ("c14:sketchOptions in sketch mode, no sketch button", space(plot, ext_list([sketch], uris))),
        ("c16:literalDataChart 1", space(plot, ext_list([literal], uris))),
        ("c16:pivotOptions16 with expand and collapse buttons", space(plot, ext_list([pivot16], uris))),
        ("c14:pivotOptions with every drop zone shown", space(plot, pivot)),
    ]


def bubble(ser_3d=None, fill="4472C4", line="", point_3d=None, alpha=None):
    sp = ""
    if fill:
        colour = f'<a:srgbClr val="{fill}"><a:alpha val="{alpha}"/></a:srgbClr>' if alpha else f'<a:srgbClr val="{fill}"/>'
        sp = f"<a:solidFill>{colour}</a:solidFill>"
    if line:
        sp += f'<a:ln w="25400">{solid(line)}</a:ln>'
    sp = f"<c:spPr>{sp}</c:spPr>" if sp else ""
    dpt = (f'<c:dPt><c:idx val="1"/><c:invertIfNegative val="0"/><c:bubble3D val="{int(point_3d)}"/></c:dPt>'
           if point_3d is not None else "")
    b3 = f'<c:bubble3D val="{int(ser_3d)}"/>' if ser_3d is not None else ""
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{sp}<c:invertIfNegative val="0"/>{dpt}'
           f'<c:xVal>{num_ref([1, 2, 3])}</c:xVal><c:yVal>{num_ref([10, 20, 15])}</c:yVal>'
           f'<c:bubbleSize>{num_ref([4, 9, 6])}</c:bubbleSize>{b3}</c:ser>')
    plot = (f'<c:bubbleChart><c:varyColors val="0"/>{ser}<c:bubbleScale val="100"/>'
            '<c:showNegBubbles val="0"/><c:axId val="1"/><c:axId val="2"/></c:bubbleChart>'
            '<c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/><c:max val="4"/><c:min val="0"/>'
            '</c:scaling><c:delete val="1"/><c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="1"/>'
            '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
            '<c:crossAx val="2"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx>'
            '<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="30"/><c:min val="0"/>'
            '</c:scaling><c:delete val="1"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/>'
            '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
            '<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx>')
    return space(plot)


def deck_bubble_3d():
    return [
        ("blue bubbles, no c:bubble3D", bubble()),
        ("blue bubbles, series c:bubble3D 1", bubble(True)),
        ("red bubbles, series c:bubble3D 1", bubble(True, "FF0000")),
        ("automatic colour, series c:bubble3D 1", bubble(True, None)),
        ("blue bubbles in a 2 pt black line, series c:bubble3D 1", bubble(True, line="000000")),
        ("blue bubbles, point 1 alone c:bubble3D 1", bubble(None, point_3d=True)),
        ("blue bubbles at 50% alpha, series c:bubble3D 1", bubble(True, alpha=50000)),
        ("green bubbles, series c:bubble3D 1", bubble(True, "00B050")),
    ]


def chartex_module():
    path = os.path.join(HERE, "..", "chartex-drawing", "make_decks.py")
    spec = importlib.util.spec_from_file_location("chartex_drawing", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def deck_chartex():
    """Extended charts: `(description, part, frame size in pt)`."""
    cx = chartex_module()
    vis = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    ovr = f'<cx:fmtOvrs><cx:fmtOvr idx="0">{cx.sp_pr("0000FF")}</cx:fmtOvr></cx:fmtOvrs>'
    box_cats = ["Q1"] * 9 + ["Q2"] * 9
    box_values = [8, 11, 12, 14, 15, 17, 19, 24, 41, 9, 12, 14, 16, 18, 19, 22, 27, 35]
    axes = cx.axis(0, '<cx:catScaling gapWidth="1"/>') + cx.axis(1, cx.VAL, major_grid="<cx:majorGridlines/>")

    def box(labels="", inner="0", sppr=""):
        series = (
            f'<cx:series layoutId="boxWhisker">{cx.tx_data("Deals")}{sppr}{labels}<cx:dataId val="0"/><cx:layoutPr>'
            f'<cx:visibility meanLine="0" meanMarker="1" nonoutliers="{inner}" outliers="1"/>'
            '<cx:statistics quartileMethod="exclusive"/></cx:layoutPr></cx:series>'
        )
        return cx.chart(series, axes, data_xml=cx.data(box_cats, box_values, format_code="General"))

    big = (888, 468)
    return [
        ("column, own red fill, blue fmtOvr idx 0, formatIdx 0",
         cx.column(series=cx.column_series(attrs=' formatIdx="0"', sppr=cx.sp_pr("FF0000")), space_after=ovr), big),
        ("column, own red fill, blue fmtOvr idx 0, no formatIdx",
         cx.column(series=cx.column_series(sppr=cx.sp_pr("FF0000")), space_after=ovr), big),
        ("box and whisker, inner points shown, labels r",
         box(f'<cx:dataLabels pos="r">{vis}</cx:dataLabels>', inner="1"), big),
        ("box and whisker, inner points shown, labels with no pos",
         box(f"<cx:dataLabels>{vis}</cx:dataLabels>", inner="1"), big),
        ("box and whisker, labels r with their own numFmt 0.00",
         box(f'<cx:dataLabels pos="r"><cx:numFmt formatCode="0.00" sourceLinked="0"/>{vis}</cx:dataLabels>'), big),
        ("column, labels outEnd with their own numFmt 0.00",
         cx.column(series=cx.column_series(
             labels=f'<cx:dataLabels pos="outEnd"><cx:numFmt formatCode="0.00" sourceLinked="0"/>{vis}</cx:dataLabels>')),
         big),
        ("box and whisker, no labels", box(), big),
        ("box and whisker, no labels, half the frame", box(), (444, 234)),
        ("box and whisker, no labels, series line 3 pt", box(sppr=cx.sp_pr(line="000000", width=38100)), big),
    ]
