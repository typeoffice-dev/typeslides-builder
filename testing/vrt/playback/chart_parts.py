"""Chart parts for the playback-graphics deck (make_deck.py --graphics): one small chart of each
classic kind, its values stated as references with their caches, so no workbook is needed. The
axes, gridlines and legend are grey on no fill, so the slide's background shows through the chart,
and the series are white, black and red, far from every slide background.
"""

NS = (
    'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
)
CATEGORIES = ["Q1", "Q2", "Q3", "Q4"]
SERIES = [("North", "FFFFFF", [18, 24, 21, 30]), ("South", "000000", [12, 9, 15, 11]),
          ("East", "C00000", [6, 8, 5, 9])]
# A stock chart's high, low and close.
STOCK = [("High", "FFFFFF", [30, 28, 34, 36]), ("Low", "000000", [12, 14, 10, 18]),
         ("Close", "C00000", [24, 20, 26, 30])]
SLICES = ["FFFFFF", "000000", "C00000", "00B050"]

GREY = '<c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="7F7F7F"/></a:solidFill></a:ln></c:spPr>'
TEXT = ('<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800"><a:solidFill><a:srgbClr val="7F7F7F"/>'
        '</a:solidFill><a:latin typeface="Calibri"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>')


def literal(kind, values, ref="Sheet1!$A$1"):
    """`values` as a reference with its cache (`c:strRef`, `c:numRef`): PowerPoint and the render
    draw from the cache, and no workbook is needed."""
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    fmt = "<c:formatCode>General</c:formatCode>" if kind == "num" else ""
    return (f'<c:{kind}Ref><c:f>{ref}</c:f><c:{kind}Cache>{fmt}<c:ptCount val="{len(values)}"/>{pts}'
            f'</c:{kind}Cache></c:{kind}Ref>')


def solid(rgb):
    return f'<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>'


def stroke(rgb):
    return f'<c:spPr><a:ln w="57150"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>'


def marker(rgb, symbol="square"):
    return (f'<c:marker><c:symbol val="{symbol}"/><c:size val="12"/><c:spPr><a:solidFill><a:srgbClr val="{rgb}"/>'
            '</a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:marker>')


def no_marker():
    return '<c:marker><c:symbol val="none"/></c:marker>'


def points(categories):
    return "".join(
        f'<c:dPt><c:idx val="{j}"/><c:bubble3D val="0"/>{solid(c)}</c:dPt>' for j, c in enumerate(SLICES[:categories])
    )


def cat_axis(ax, cross, pos="b"):
    return (
        f'<c:catAx><c:axId val="{ax}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
        f'<c:axPos val="{pos}"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        f'{GREY}{TEXT}<c:crossAx val="{cross}"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/>'
        '<c:lblOffset val="100"/></c:catAx>'
    )


def val_axis(ax, cross, pos="l", grid=True, top=40):
    lines = f"<c:majorGridlines>{GREY}</c:majorGridlines>" if grid else ""
    return (
        f'<c:valAx><c:axId val="{ax}"/><c:scaling><c:orientation val="minMax"/><c:max val="{top}"/><c:min val="0"/>'
        f'</c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>{lines}<c:numFmt formatCode="General" sourceLinked="0"/>'
        '<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        f'<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>{TEXT}<c:crossAx val="{cross}"/><c:crosses val="autoZero"/>'
        '<c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>'
    )


def ser_axis(ax, cross):
    return (
        f'<c:serAx><c:axId val="{ax}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/>'
        f'<c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>'
        f'<c:crossAx val="{cross}"/><c:crosses val="autoZero"/></c:serAx>'
    )


def head(i, name, idx=None):
    return f'<c:idx val="{i if idx is None else idx}"/><c:order val="{i}"/><c:tx><c:v>{name}</c:v></c:tx>'


def cat_val(values, categories):
    return f'<c:cat>{literal("str", CATEGORIES[:categories])}</c:cat><c:val>{literal("num", values[:categories])}</c:val>'


def xy(values, categories):
    xs = [1, 2, 3, 4][:categories]
    return f'<c:xVal>{literal("num", xs)}</c:xVal><c:yVal>{literal("num", values[:categories])}</c:yVal>'


def series_xml(kind, series, categories, indices):
    """The series of a chart of `kind`."""
    chosen = STOCK if kind == "stock" else SERIES[:1] if kind in ("pie", "ofPie") else SERIES[:series]
    out = ""
    for i, (name, rgb, values) in enumerate(chosen):
        h = head(i, name, indices[i] if indices else None)
        if kind == "bar":
            out += f'<c:ser>{h}{solid(rgb)}<c:invertIfNegative val="0"/>{cat_val(values, categories)}</c:ser>'
        elif kind in ("line", "radar"):
            out += f'<c:ser>{h}{stroke(rgb)}{marker(rgb)}{cat_val(values, categories)}'
            out += ('<c:smooth val="0"/>' if kind == "line" else "") + "</c:ser>"
        elif kind == "stock":
            out += f'<c:ser>{h}<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>{marker(rgb, "dash")}{cat_val(values, categories)}'
            out += '<c:smooth val="0"/></c:ser>'
        elif kind in ("pie", "ofPie", "doughnut"):
            out += f'<c:ser>{h}{points(categories) if i == 0 else ""}{cat_val(values, categories)}</c:ser>'
        elif kind in ("area", "surface"):
            out += f'<c:ser>{h}{solid(rgb)}{cat_val(values, categories)}</c:ser>'
        elif kind == "scatter":
            out += f'<c:ser>{h}{stroke(rgb)}{marker(rgb)}{xy(values, categories)}<c:smooth val="0"/></c:ser>'
        elif kind == "bubble":
            sizes = f'<c:bubbleSize>{literal("num", [3, 5, 4, 6][:categories])}</c:bubbleSize>'
            out += (f'<c:ser>{h}{solid(rgb)}<c:invertIfNegative val="0"/>{xy(values, categories)}{sizes}'
                    '<c:bubble3D val="0"/></c:ser>')
        else:
            raise ValueError(kind)
    return out


def plot_xml(kind, sers):
    axes = cat_axis(1, 2) + val_axis(2, 1)
    xy_axes = val_axis(1, 2, "b", grid=False, top=5) + val_axis(2, 1)
    return {
        "bar": f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}'
               f'<c:gapWidth val="100"/><c:axId val="1"/><c:axId val="2"/></c:barChart>{axes}',
        "line": f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}<c:marker val="1"/>'
                f'<c:axId val="1"/><c:axId val="2"/></c:lineChart>{axes}',
        "area": f'<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}'
                f'<c:axId val="1"/><c:axId val="2"/></c:areaChart>{axes}',
        "radar": f'<c:radarChart><c:radarStyle val="marker"/><c:varyColors val="0"/>{sers}'
                 f'<c:axId val="1"/><c:axId val="2"/></c:radarChart>{axes}',
        "stock": f'<c:stockChart>{sers}<c:hiLowLines>{GREY}</c:hiLowLines><c:axId val="1"/><c:axId val="2"/>'
                 f'</c:stockChart>{axes}',
        "surface": f'<c:surfaceChart><c:wireframe val="0"/>{sers}<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/>'
                   f'</c:surfaceChart>{cat_axis(1, 2)}{val_axis(2, 1)}{ser_axis(3, 2)}',
        "scatter": f'<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{sers}'
                   f'<c:axId val="1"/><c:axId val="2"/></c:scatterChart>{xy_axes}',
        "bubble": f'<c:bubbleChart><c:varyColors val="0"/>{sers}<c:bubbleScale val="100"/>'
                  f'<c:showNegBubbles val="0"/><c:axId val="1"/><c:axId val="2"/></c:bubbleChart>{xy_axes}',
        "pie": f'<c:pieChart><c:varyColors val="1"/>{sers}<c:firstSliceAng val="0"/></c:pieChart>',
        "doughnut": f'<c:doughnutChart><c:varyColors val="1"/>{sers}<c:firstSliceAng val="0"/>'
                    '<c:holeSize val="50"/></c:doughnutChart>',
        "ofPie": f'<c:ofPieChart><c:ofPieType val="pie"/><c:varyColors val="1"/>{sers}<c:gapWidth val="100"/>'
                 '<c:splitType val="pos"/><c:splitPos val="2"/><c:secondPieSize val="75"/></c:ofPieChart>',
    }[kind]


def chart_part(kind, series=3, categories=4, indices=None):
    """The chart part of `kind`: `bar` (clustered columns), `line`, `area`, `radar`, `stock`
    (high, low, close), `surface`, `scatter`, `bubble`, `pie`, `doughnut`, `ofPie`, or `combo`
    (the first two series as columns, the third as a line), over the first `series` of SERIES and
    `categories` of CATEGORIES; `indices` gives each series' `c:idx` where it differs from its
    order."""
    if kind == "combo":
        bars = series_xml("bar", 2, categories, None)
        name, rgb, values = SERIES[2]
        line = (f'<c:ser>{head(2, name)}{stroke(rgb)}{marker(rgb)}{cat_val(values, categories)}'
                '<c:smooth val="0"/></c:ser>')
        plot = (
            f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{bars}'
            '<c:gapWidth val="100"/><c:axId val="1"/><c:axId val="2"/></c:barChart>'
            f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{line}<c:marker val="1"/>'
            f'<c:axId val="1"/><c:axId val="2"/></c:lineChart>{cat_axis(1, 2)}{val_axis(2, 1)}'
        )
    else:
        plot = plot_xml(kind, series_xml(kind, series, categories, indices))
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/>'
        f'<c:plotArea><c:layout/>{plot}<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:plotArea>'
        f'<c:legend><c:legendPos val="r"/><c:overlay val="0"/>{TEXT}</c:legend>'
        '<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        '<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>'
    )
