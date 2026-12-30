"""Writes the decks of the chartex drawing probe into <work-dir> and lists what each slide states in
<work-dir>/cases.json ({deck: [slide description, ...]}).

Usage: python3 -I make_decks.py <work-dir>

Every deck is written over the masters of testing/corpus/decks/first-product/chartex-waterfall.pptx,
one extended chart per slide in the frame the corpus decks use, each chart with its own copy of
that deck's chart style and colour parts. The chart parts are written in the element order of
the published chartex schema (crates/typecore-model/src/schema/cx).

- axes: a column chart (clusteredColumn with aggregation) with axis titles, tick marks, minor
  gridlines, the spPr of axes and gridlines, and number formats linked to the source.
- units: the value axis in each `cx:ST_AxisUnit`, with and without a units label.
- units-percentage: the value axis in the `percentage` unit, with and without an empty units label,
  over the values of `units` and over fractions, with data labels and with a number format.
- boxes: the spPr of the chart title, the legend, the plot area, the plot surface, the data labels
  and one data label; the title and the legend at each `cx:ST_PosAlign`.
- labels: data labels at each `cx:ST_DataLabelPos` on columns, a waterfall, a funnel and a box and
  whisker chart.
- same: slide 1 a column chart, every later slide the same chart stating one row more
  (formulas, level names, series identifiers, axisId, format overrides, chart space attributes,
  intervalClosed); the slides PowerPoint draws alike draw nothing for their row.
- colours: the chart space's `cx:clrMapOvr` and a format override named by `formatIdx`.
- dims: a column chart whose values are a numeric dimension of type `x` or `y`, and a binned
  histogram at each `intervalClosed`.
- titles: axis titles and units labels whose text is a cell's value (`cx:txData`) at three sizes,
  with and without a box, and rich titles whose run or `cx:txPr` states a size.
- external: the chart's `cx:externalData` naming a workbook embedded beside it.
- lines: a column chart whose outlines, gridlines and axis lines are 0 to 1.5 pt wide, and a box and whisker chart of
  lines of three of the widths.
- risky-offset, risky-version, risky-fallback: an axis title's `cx:offset`, the chart space's
  `version` and `featureList`, and its `fallbackImg`, which the Open XML SDK's schemas refuse, each
  beside the slide without it.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from probe_deck import LAYOUT_REL, Slide, relationships, write_deck  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "first-product", "chartex-waterfall.pptx")
STYLE = "ppt/charts/style-waterfall-plain.xml"
COLORS = "ppt/charts/colors-waterfall-plain.xml"
CHARTEX_REL = "http://schemas.microsoft.com/office/2014/relationships/chartEx"
STYLE_REL = "http://schemas.microsoft.com/office/2011/relationships/chartStyle"
COLORS_REL = "http://schemas.microsoft.com/office/2011/relationships/chartColorStyle"
CHARTEX_TYPE = "application/vnd.ms-office.chartex+xml"
STYLE_TYPE = "application/vnd.ms-office.chartstyle+xml"
COLORS_TYPE = "application/vnd.ms-office.chartcolorstyle+xml"
RELS_TYPE = "application/vnd.openxmlformats-package.relationships+xml"
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"'
)

CATEGORIES = ["A", "B", "C", "D", "E"]
VALUES = [10, 25, 40, 15, 30]


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def sp_pr(fill=None, line=None, width=12700):
    inner = solid(fill) if fill else ""
    if line:
        inner += f'<a:ln w="{width}">{solid(line)}</a:ln>'
    return f"<cx:spPr>{inner}</cx:spPr>"


def tx_pr(size=None, color=None):
    attrs = f' sz="{size}"' if size else ""
    fill = solid(color) if color else ""
    return (
        '<cx:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr>'
        f"<a:defRPr{attrs}>{fill}</a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></cx:txPr>"
    )


def rich(text):
    return (
        "<cx:tx><cx:rich><a:bodyPr/><a:lstStyle/>"
        f'<a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></cx:rich></cx:tx>'
    )


def tx_data(text, formula=""):
    return f"<cx:tx><cx:txData>{formula}<cx:v>{text}</cx:v></cx:txData></cx:tx>"


def data(categories=None, values=None, num_type="val", str_extra="", num_extra="", str_name="",
         num_name="", format_code="General"):
    categories = CATEGORIES if categories is None else categories
    values = VALUES if values is None else values
    out = '<cx:chartData><cx:data id="0">'
    if categories:
        pts = "".join(f'<cx:pt idx="{i}">{c}</cx:pt>' for i, c in enumerate(categories))
        out += f'<cx:strDim type="cat">{str_extra}<cx:lvl ptCount="{len(categories)}"{str_name}>{pts}</cx:lvl></cx:strDim>'
    pts = "".join(f'<cx:pt idx="{i}">{v}</cx:pt>' for i, v in enumerate(values))
    out += (
        f'<cx:numDim type="{num_type}">{num_extra}<cx:lvl ptCount="{len(values)}" '
        f'formatCode="{format_code}"{num_name}>{pts}</cx:lvl></cx:numDim>'
    )
    return out + "</cx:data></cx:chartData>"


def axis(id_, scaling, title="", units="", major_grid="", minor_grid="", major_ticks="",
         minor_ticks="", tick_labels=True, num_fmt="", sppr="", txpr=""):
    return (
        f'<cx:axis id="{id_}">{scaling}{title}{units}{major_grid}{minor_grid}{major_ticks}'
        f'{minor_ticks}{"<cx:tickLabels/>" if tick_labels else ""}{num_fmt}{sppr}{txpr}</cx:axis>'
    )


CAT = '<cx:catScaling gapWidth="0.5"/>'
VAL = "<cx:valScaling/>"


def column_series(attrs="", tx=None, sppr="", labels="", extra_after=""):
    tx = tx_data("Series") if tx is None else tx
    return (
        f'<cx:series layoutId="clusteredColumn"{attrs}>{tx}{sppr}{labels}<cx:dataId val="0"/>'
        f"<cx:layoutPr><cx:aggregation/></cx:layoutPr>{extra_after}</cx:series>"
    )


def chart(series, axes, data_xml=None, title="", legend="", plot_surface="", plot_sppr="",
          space_attrs="", space_after=""):
    data_xml = data() if data_xml is None else data_xml
    return (
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"
        f"<cx:chartSpace {NS}{space_attrs}>{data_xml}<cx:chart>{title}<cx:plotArea><cx:plotAreaRegion>"
        f"{plot_surface}{series}</cx:plotAreaRegion>{axes}{plot_sppr}</cx:plotArea>{legend}</cx:chart>"
        f"{space_after}</cx:chartSpace>"
    )


def column(series=None, cat_axis=None, val_axis=None, **kw):
    series = column_series() if series is None else series
    cat_axis = axis(0, CAT) if cat_axis is None else cat_axis
    val_axis = axis(1, VAL, major_grid="<cx:majorGridlines/>") if val_axis is None else val_axis
    return chart(series, cat_axis + val_axis, **kw)


def title_xml(text="Chart Title", attrs=' pos="t" align="ctr" overlay="0"', inner=""):
    return f"<cx:title{attrs}>{tx_data(text)}{inner}</cx:title>"


def axis_title(text, inner=""):
    return f"<cx:title>{rich(text)}{inner}</cx:title>"


def ticks(kind, which="major"):
    return f'<cx:{which}TickMarks type="{kind}"/>'


def deck_axes():
    grid = "<cx:majorGridlines/>"
    out = [
        ("base: category and value axis, no title", column()),
        ("axis titles on both axes", column(
            cat_axis=axis(0, CAT, title=axis_title("Category Title")),
            val_axis=axis(1, VAL, title=axis_title("Value Title"), major_grid=grid))),
        ("axis titles 18 pt red, yellow fill, blue 1 pt outline", column(
            cat_axis=axis(0, CAT, title=axis_title("Category Title", sp_pr("FFFF00", "0000FF") + tx_pr(1800, "FF0000"))),
            val_axis=axis(1, VAL, title=axis_title("Value Title", sp_pr("FFFF00", "0000FF") + tx_pr(1800, "FF0000")),
                          major_grid=grid))),
        ("axis title text from txData", column(
            cat_axis=axis(0, CAT, title=f"<cx:title>{tx_data('Data Title')}</cx:title>"),
            val_axis=axis(1, VAL, major_grid=grid))),
    ]
    for kind in ("out", "in", "cross", "none"):
        out.append((f"major tick marks {kind} on both axes", column(
            cat_axis=axis(0, CAT, major_ticks=ticks(kind)),
            val_axis=axis(1, VAL, major_grid=grid, major_ticks=ticks(kind)))))
    for kind in ("out", "in", "cross"):
        out.append((f"minor tick marks {kind} on both axes, no major", column(
            cat_axis=axis(0, CAT, minor_ticks=ticks(kind, "minor")),
            val_axis=axis(1, VAL, major_grid=grid, minor_ticks=ticks(kind, "minor")))))
    out += [
        ("major out and minor cross tick marks on the value axis, red 2.25 pt value axis line", column(
            val_axis=axis(1, VAL, major_grid=grid, major_ticks=ticks("out"), minor_ticks=ticks("cross", "minor"),
                          sppr=sp_pr(None, "FF0000", 28575)))),
        ("minor gridlines on the value axis", column(
            val_axis=axis(1, VAL, major_grid=grid, minor_grid="<cx:minorGridlines/>"))),
        ("minor gridlines alone, value minorUnit 2", column(
            val_axis=axis(1, '<cx:valScaling minorUnit="2"/>', minor_grid="<cx:minorGridlines/>"))),
        ("major gridlines red 2.25 pt, minor gridlines green 0.75 pt", column(
            val_axis=axis(1, VAL, major_grid=f"<cx:majorGridlines>{sp_pr(None, 'FF0000', 28575)}</cx:majorGridlines>",
                          minor_grid=f"<cx:minorGridlines>{sp_pr(None, '00B050', 9525)}</cx:minorGridlines>"))),
        ("category axis gridlines", column(
            cat_axis=axis(0, CAT, major_grid="<cx:majorGridlines/>"))),
        ("category axis line red 3 pt, value axis line blue 3 pt", column(
            cat_axis=axis(0, CAT, sppr=sp_pr(None, "FF0000", 38100)),
            val_axis=axis(1, VAL, major_grid=grid, sppr=sp_pr(None, "0000FF", 38100)))),
        ("category axis line no fill", column(
            cat_axis=axis(0, CAT, sppr="<cx:spPr><a:ln><a:noFill/></a:ln></cx:spPr>"))),
        ("value axis numFmt 0.00 sourceLinked 0 over a 0.0 level", column(
            data_xml=data(format_code="0.0"),
            val_axis=axis(1, VAL, major_grid=grid, num_fmt='<cx:numFmt formatCode="0.00" sourceLinked="0"/>'))),
        ("value axis numFmt 0.00 sourceLinked 1 over a 0.0 level", column(
            data_xml=data(format_code="0.0"),
            val_axis=axis(1, VAL, major_grid=grid, num_fmt='<cx:numFmt formatCode="0.00" sourceLinked="1"/>'))),
        ("data labels numFmt 0.00 sourceLinked 1 over a 0.0 level", column(
            data_xml=data(format_code="0.0"),
            series=column_series(labels='<cx:dataLabels pos="outEnd"><cx:numFmt formatCode="0.00" sourceLinked="1"/>'
                                        '<cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels>'))),
        ("data labels numFmt 0.00 sourceLinked 0 over a 0.0 level", column(
            data_xml=data(format_code="0.0"),
            series=column_series(labels='<cx:dataLabels pos="outEnd"><cx:numFmt formatCode="0.00" sourceLinked="0"/>'
                                        '<cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels>'))),
        ("axis titles with a chart title and a right legend", column(
            title=title_xml(),
            legend='<cx:legend pos="r" align="ctr" overlay="0"/>',
            cat_axis=axis(0, CAT, title=axis_title("Category Title")),
            val_axis=axis(1, VAL, title=axis_title("Value Title"), major_grid=grid))),
    ]
    return out


UNITS = {
    "hundreds": 1e2, "thousands": 1e3, "tenThousands": 1e4, "hundredThousands": 1e5, "millions": 1e6,
    "tenMillions": 1e7, "hundredMillions": 1e8, "billions": 1e9, "trillions": 1e12,
}


def deck_units():
    grid = "<cx:majorGridlines/>"
    out = []
    for unit, size in UNITS.items():
        values = [f"{v * size:.0f}" for v in VALUES]
        out.append((f"units {unit}, no units label", column(
            data_xml=data(values=values),
            val_axis=axis(1, VAL, units=f'<cx:units unit="{unit}"/>', major_grid=grid))))
        out.append((f"units {unit}, empty units label", column(
            data_xml=data(values=values),
            val_axis=axis(1, VAL, units=f'<cx:units unit="{unit}"><cx:unitsLabel/></cx:units>', major_grid=grid))))
    values = [f"{v * 1000:.0f}" for v in VALUES]
    out += [
        ("units thousands, label text K units, red 14 pt, yellow fill, blue outline", column(
            data_xml=data(values=values),
            val_axis=axis(1, VAL, units='<cx:units unit="thousands"><cx:unitsLabel>' + rich("K units")
                          + sp_pr("FFFF00", "0000FF") + tx_pr(1400, "FF0000") + "</cx:unitsLabel></cx:units>",
                          major_grid=grid))),
        ("units thousands with an empty label and a value axis title", column(
            data_xml=data(values=values),
            val_axis=axis(1, VAL, title=axis_title("Value Title"),
                          units='<cx:units unit="thousands"><cx:unitsLabel/></cx:units>', major_grid=grid))),
        ("units thousands with an empty label, value numFmt 0.0", column(
            data_xml=data(values=values),
            val_axis=axis(1, VAL, units='<cx:units unit="thousands"><cx:unitsLabel/></cx:units>', major_grid=grid,
                          num_fmt='<cx:numFmt formatCode="0.0"/>'))),
        ("units thousands, data labels shown", column(
            data_xml=data(values=values),
            series=column_series(labels='<cx:dataLabels pos="outEnd"><cx:visibility seriesName="0" categoryName="0" '
                                        'value="1"/></cx:dataLabels>'),
            val_axis=axis(1, VAL, units='<cx:units unit="thousands"><cx:unitsLabel/></cx:units>', major_grid=grid))),
    ]
    return out


def deck_units_percentage():
    grid = "<cx:majorGridlines/>"
    out = []
    for label, values in (("values", VALUES), ("fractions", [v / 100 for v in VALUES])):
        shown = [f"{v:g}" for v in values]
        out.append((f"units percentage, no units label, {label}", column(
            data_xml=data(values=shown),
            val_axis=axis(1, VAL, units='<cx:units unit="percentage"/>', major_grid=grid))))
        out.append((f"units percentage, empty units label, {label}", column(
            data_xml=data(values=shown),
            val_axis=axis(1, VAL, units='<cx:units unit="percentage"><cx:unitsLabel/></cx:units>', major_grid=grid))))
    shown = [f"{v / 100:g}" for v in VALUES]
    out += [
        ("units percentage, data labels shown, fractions", column(
            data_xml=data(values=shown),
            series=column_series(labels='<cx:dataLabels pos="outEnd"><cx:visibility seriesName="0" categoryName="0" '
                                        'value="1"/></cx:dataLabels>'),
            val_axis=axis(1, VAL, units='<cx:units unit="percentage"><cx:unitsLabel/></cx:units>', major_grid=grid))),
        ("units percentage, value numFmt 0.0, fractions", column(
            data_xml=data(values=shown),
            val_axis=axis(1, VAL, units='<cx:units unit="percentage"><cx:unitsLabel/></cx:units>', major_grid=grid,
                          num_fmt='<cx:numFmt formatCode="0.0"/>'))),
    ]
    return out


def deck_boxes():
    labels = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    out = [
        ("chart title yellow fill, blue outline", column(
            title=title_xml(inner=sp_pr("FFFF00", "0000FF")))),
        ("legend right, yellow fill, blue outline", column(
            legend=f'<cx:legend pos="r" align="ctr" overlay="0">{sp_pr("FFFF00", "0000FF")}</cx:legend>')),
        ("plot area yellow fill, blue outline", column(plot_sppr=sp_pr("FFFF00", "0000FF"))),
        ("plot surface cyan fill, red outline", column(
            plot_surface=f'<cx:plotSurface>{sp_pr("00FFFF", "FF0000")}</cx:plotSurface>')),
        ("plot area yellow and plot surface cyan, title and right legend", column(
            title=title_xml(), legend='<cx:legend pos="r" align="ctr" overlay="0"/>',
            plot_sppr=sp_pr("FFFF00", "0000FF"),
            plot_surface=f'<cx:plotSurface>{sp_pr("00FFFF", "FF0000")}</cx:plotSurface>')),
        ("data labels yellow fill, blue outline", column(
            series=column_series(labels=f'<cx:dataLabels pos="outEnd">{sp_pr("FFFF00", "0000FF")}{labels}</cx:dataLabels>'))),
        ("data label of point 2 green fill, red outline, series labels plain", column(
            series=column_series(labels=f'<cx:dataLabels pos="outEnd">{labels}<cx:dataLabel idx="2">'
                                        f'{sp_pr("00B050", "FF0000")}{labels}</cx:dataLabel></cx:dataLabels>'))),
        ("chart space red fill", column(space_after=sp_pr("FFC7CE"))),
    ]
    for align in ("min", "ctr", "max"):
        out.append((f"title top align {align}", column(title=title_xml(attrs=f' pos="t" align="{align}" overlay="0"'))))
    for align in ("min", "max"):
        out.append((f"title bottom align {align}", column(title=title_xml(attrs=f' pos="b" align="{align}" overlay="0"'))))
    for pos in ("r", "b"):
        for align in ("min", "ctr", "max"):
            out.append((f"legend {pos} align {align}", column(
                legend=f'<cx:legend pos="{pos}" align="{align}" overlay="0"/>')))
    return out


LABEL_TOKENS = ["outEnd", "inEnd", "ctr", "inBase", "t", "b", "l", "r", "bestFit"]


def deck_labels():
    vis = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    out = [("columns, labels with no pos", column(
        series=column_series(labels=f"<cx:dataLabels>{vis}</cx:dataLabels>")))]
    for pos in LABEL_TOKENS:
        out.append((f"columns, labels {pos}", column(
            series=column_series(labels=f'<cx:dataLabels pos="{pos}">{vis}</cx:dataLabels>'))))
    out.append(("columns, labels outEnd, point 1 inBase", column(
        series=column_series(labels=f'<cx:dataLabels pos="outEnd">{vis}<cx:dataLabel idx="1" pos="inBase">{vis}'
                                    "</cx:dataLabel></cx:dataLabels>"))))
    wf_values = [50, 20, -15, 30, -10, 75]
    wf_cats = ["Start", "Up", "Down", "Up 2", "Down 2", "End"]
    for pos in [None] + LABEL_TOKENS[:4]:
        attr = f' pos="{pos}"' if pos else ""
        series = (
            '<cx:series layoutId="waterfall">' + tx_data("Value")
            + f"<cx:dataLabels{attr}>{vis}</cx:dataLabels>"
            + '<cx:dataId val="0"/><cx:layoutPr><cx:subtotals><cx:idx val="0"/><cx:idx val="5"/></cx:subtotals>'
            "</cx:layoutPr></cx:series>"
        )
        out.append((f"waterfall, labels {pos or 'with no pos'}", chart(
            series, axis(0, CAT) + axis(1, VAL, major_grid="<cx:majorGridlines/>"),
            data_xml=data(wf_cats, wf_values))))
    for pos in [None] + LABEL_TOKENS[:4]:
        attr = f' pos="{pos}"' if pos else ""
        series = (
            '<cx:series layoutId="funnel">' + tx_data("Value") + f"<cx:dataLabels{attr}>{vis}</cx:dataLabels>"
            '<cx:dataId val="0"/></cx:series>'
        )
        out.append((f"funnel, labels {pos or 'with no pos'}", chart(
            series, axis(0, '<cx:catScaling gapWidth="0.06"/>'), data_xml=data(CATEGORIES, [100, 80, 55, 40, 20]))))
    box_cats = ["Q1"] * 9 + ["Q2"] * 9
    box_values = [8, 11, 12, 14, 15, 17, 19, 24, 41, 9, 12, 14, 16, 18, 19, 22, 27, 35]
    for pos in [None, "t", "b", "l", "r", "ctr"]:
        attr = f' pos="{pos}"' if pos else ""
        series = (
            '<cx:series layoutId="boxWhisker">' + tx_data("Deals") + f"<cx:dataLabels{attr}>{vis}</cx:dataLabels>"
            '<cx:dataId val="0"/><cx:layoutPr><cx:visibility meanLine="0" meanMarker="1" nonoutliers="0" '
            'outliers="1"/><cx:statistics quartileMethod="exclusive"/></cx:layoutPr></cx:series>'
        )
        out.append((f"box and whisker, labels {pos or 'with no pos'}", chart(
            series, axis(0, '<cx:catScaling gapWidth="1"/>') + axis(1, VAL, major_grid="<cx:majorGridlines/>"),
            data_xml=data(box_cats, box_values))))
    return out


def deck_same():
    vis = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    labels = f'<cx:dataLabels pos="outEnd">{vis}</cx:dataLabels>'
    base_series = column_series(labels=labels)
    f_num = '<cx:f dir="col">Sheet1!$B$2:$B$6</cx:f>'
    f_str = '<cx:f dir="col">Sheet1!$A$2:$A$6</cx:f>'
    return [
        ("base", column(series=base_series)),
        ("series formatIdx 0 and uniqueId", column(
            series=column_series(attrs=' uniqueId="{4D1E2C1A-0000-4000-8000-000000000001}" formatIdx="0"',
                                 labels=labels))),
        ("series formatIdx 5", column(series=column_series(attrs=' formatIdx="5"', labels=labels))),
        ("series axisId 0 and 1", column(
            series=column_series(labels=labels, extra_after='<cx:axisId val="0"/><cx:axisId val="1"/>'))),
        ("value and category formulas, dir col", column(
            series=base_series, data_xml=data(str_extra=f_str, num_extra=f_num))),
        ("value and category formulas pointing at other cells, dir row", column(
            series=base_series,
            data_xml=data(str_extra='<cx:f dir="row">Sheet1!$C$9:$G$9</cx:f>',
                          num_extra='<cx:f dir="row">Sheet1!$C$10:$G$10</cx:f>'))),
        ("value and category nf formulas", column(
            series=base_series,
            data_xml=data(str_extra=f_str + '<cx:nf dir="col">Sheet1!$A$1</cx:nf>',
                          num_extra=f_num + '<cx:nf dir="col">Sheet1!$B$1</cx:nf>'))),
        ("series name formula", column(
            series=column_series(tx=tx_data("Series", '<cx:f dir="row">Sheet1!$B$1</cx:f>'), labels=labels))),
        ("level names", column(series=base_series,
                               data_xml=data(str_name=' name="Category"', num_name=' name="Value"'))),
    ]


def deck_colours():
    vis = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    labels = f'<cx:dataLabels pos="outEnd">{vis}</cx:dataLabels>'
    ovr = f'<cx:fmtOvrs><cx:fmtOvr idx="0">{sp_pr("FF0000")}</cx:fmtOvr></cx:fmtOvrs>'
    clr = (
        '<cx:clrMapOvr bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent3" accent2="accent4" '
        'accent3="accent5" accent4="accent6" accent5="accent1" accent6="accent2" hlink="hlink" '
        'folHlink="folHlink"/>'
    )
    wf_series = (
        '<cx:series layoutId="waterfall">' + tx_data("Value")
        + f"<cx:dataLabels>{vis}</cx:dataLabels>"
        + '<cx:dataId val="0"/><cx:layoutPr><cx:subtotals><cx:idx val="0"/><cx:idx val="5"/></cx:subtotals>'
        "</cx:layoutPr></cx:series>"
    )
    wf = dict(data_xml=data(["Start", "Up", "Down", "Up 2", "Down 2", "End"], [50, 20, -15, 30, -10, 75]))
    wf_axes = axis(0, CAT) + axis(1, VAL, major_grid="<cx:majorGridlines/>")
    return [
        ("base", column(series=column_series(labels=labels))),
        ("clrMapOvr accent1 to accent3", column(series=column_series(labels=labels), space_after=clr)),
        ("formatIdx 0 with a red fmtOvr idx 0", column(
            series=column_series(attrs=' formatIdx="0"', labels=labels), space_after=ovr)),
        ("red fmtOvr idx 0, series with no formatIdx", column(series=column_series(labels=labels), space_after=ovr)),
        ("formatIdx 1 with a red fmtOvr idx 0", column(
            series=column_series(attrs=' formatIdx="1"', labels=labels), space_after=ovr)),
        ("waterfall base", chart(wf_series, wf_axes, **wf)),
        ("waterfall clrMapOvr", chart(wf_series, wf_axes, space_after=clr, **wf)),
    ]


def deck_dims():
    vis = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    labels = f'<cx:dataLabels pos="outEnd">{vis}</cx:dataLabels>'
    return [
        ("val", column(series=column_series(labels=labels))),
        ("x", column(series=column_series(labels=labels), data_xml=data(num_type="x"))),
        ("y", column(series=column_series(labels=labels), data_xml=data(num_type="y"))),
        ("histogram binned, intervalClosed r", column(
            series='<cx:series layoutId="clusteredColumn">' + tx_data("Days")
            + f'{labels}<cx:dataId val="0"/><cx:layoutPr><cx:binning intervalClosed="r"><cx:binSize val="10"/>'
            "</cx:binning></cx:layoutPr></cx:series>",
            data_xml=data([], [10, 20, 20, 25, 30, 40, 41, 50]))),
        ("histogram binned, intervalClosed l", column(
            series='<cx:series layoutId="clusteredColumn">' + tx_data("Days")
            + f'{labels}<cx:dataId val="0"/><cx:layoutPr><cx:binning intervalClosed="l"><cx:binSize val="10"/>'
            "</cx:binning></cx:layoutPr></cx:series>",
            data_xml=data([], [10, 20, 20, 25, 30, 40, 41, 50]))),
        ("histogram binned, intervalClosed unstated", column(
            series='<cx:series layoutId="clusteredColumn">' + tx_data("Days")
            + f'{labels}<cx:dataId val="0"/><cx:layoutPr><cx:binning><cx:binSize val="10"/>'
            "</cx:binning></cx:layoutPr></cx:series>",
            data_xml=data([], [10, 20, 20, 25, 30, 40, 41, 50]))),
    ]


def data_title(text, size=None, box=False):
    inner = (sp_pr("FFFF00", "0000FF") if box else "") + (tx_pr(size) if size else "")
    return f"<cx:title>{tx_data(text)}{inner}</cx:title>"


def deck_titles():
    grid = "<cx:majorGridlines/>"
    out = []
    for size in (None, 1200, 2400):
        for box in (False, True):
            label = f"{size // 100} pt" if size else "unstated size"
            out.append((f"txData axis titles, {label}{', yellow box' if box else ''}", column(
                cat_axis=axis(0, CAT, title=data_title("Category Title", size, box)),
                val_axis=axis(1, VAL, title=data_title("Value Title", size, box), major_grid=grid))))
    values = [f"{v * 1000:.0f}" for v in VALUES]
    out += [
        ("txData value title 12 pt and an empty units label", column(
            data_xml=data(values=values),
            val_axis=axis(1, VAL, title=data_title("Value Title", 1200),
                          units='<cx:units unit="thousands"><cx:unitsLabel/></cx:units>', major_grid=grid))),
        ("units label 14 pt from txPr, yellow box", column(
            data_xml=data(values=values),
            val_axis=axis(1, VAL, units='<cx:units unit="thousands"><cx:unitsLabel>' + sp_pr("FFFF00", "0000FF")
                          + tx_pr(1400) + "</cx:unitsLabel></cx:units>", major_grid=grid))),
        ("units label txData text", column(
            data_xml=data(values=values),
            val_axis=axis(1, VAL, units='<cx:units unit="thousands"><cx:unitsLabel>' + tx_data("Kilo")
                          + "</cx:unitsLabel></cx:units>", major_grid=grid))),
        ("rich axis titles whose run states 12 pt", column(
            cat_axis=axis(0, CAT, title="<cx:title><cx:tx><cx:rich><a:bodyPr/><a:lstStyle/><a:p><a:r>"
                          '<a:rPr lang="en-US" sz="1200"/><a:t>Category Title</a:t></a:r></a:p></cx:rich></cx:tx>'
                          "</cx:title>"),
            val_axis=axis(1, VAL, major_grid=grid))),
        ("rich axis title with txPr 12 pt", column(
            cat_axis=axis(0, CAT, title=axis_title("Category Title", tx_pr(1200))),
            val_axis=axis(1, VAL, major_grid=grid))),
    ]
    return out


def deck_lines():
    out = []

    def grid(width):
        return f"<cx:majorGridlines>{sp_pr(line='000000', width=width)}</cx:majorGridlines>"

    for width in (0, 500, 3175, 9525, 12700, 19050):
        line = sp_pr(line="000000", width=width)
        out.append((f"columns, every line w {width}", column(
            series=column_series(sppr=sp_pr("FFFFFF", "000000", width)),
            cat_axis=axis(0, CAT, sppr=line), val_axis=axis(1, VAL, major_grid=grid(width), sppr=line))))
    for width in (500, 9525, 19050):
        series = (
            '<cx:series layoutId="boxWhisker">' + tx_data("Deals") + sp_pr("FFFFFF", "000000", width)
            + '<cx:dataId val="0"/><cx:layoutPr><cx:visibility meanLine="0" meanMarker="1" nonoutliers="0" '
            'outliers="1"/><cx:statistics quartileMethod="exclusive"/></cx:layoutPr></cx:series>'
        )
        out.append((f"box and whisker, every line w {width}", chart(
            series, axis(0, '<cx:catScaling gapWidth="1"/>') + axis(1, VAL, major_grid=grid(width)),
            data_xml=data(["Q1"] * 9 + ["Q2"] * 9, [8, 11, 12, 14, 15, 17, 19, 24, 41, 9, 12, 14, 16, 18, 19, 22, 27, 35]))))
    return out


def deck_risky_offset():
    """An axis title's `cx:offset`, which the Open XML SDK's schemas refuse."""
    grid = "<cx:majorGridlines/>"
    return [
        ("txData axis titles", column(
            cat_axis=axis(0, CAT, title=data_title("Category Title")),
            val_axis=axis(1, VAL, title=data_title("Value Title"), major_grid=grid))),
        ("txData axis titles with offset left 0.5 top 0.5", column(
            cat_axis=axis(0, CAT, title=f"<cx:title>{tx_data('Category Title')}"
                          '<cx:offset top="0.5" left="0.5"/></cx:title>'),
            val_axis=axis(1, VAL, title=f"<cx:title>{tx_data('Value Title')}"
                          '<cx:offset top="0.5" left="0.5"/></cx:title>', major_grid=grid))),
    ]


def deck_risky_version():
    """The chart space's `version` and `featureList`, which the Open XML SDK's schemas refuse."""
    vis = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    labels = f'<cx:dataLabels pos="outEnd">{vis}</cx:dataLabels>'
    return [
        ("base with labels", column(series=column_series(labels=labels))),
        ("chart space attributes version, featureList", column(
            series=column_series(labels=labels), space_attrs=' version="1" featureList="regionMap"')),
    ]


def deck_risky_fallback():
    """The chart space's `fallbackImg`, which the Open XML SDK's schemas refuse."""
    vis = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    labels = f'<cx:dataLabels pos="outEnd">{vis}</cx:dataLabels>'
    return [
        ("base with labels", column(series=column_series(labels=labels))),
        ("chart space attribute fallbackImg", column(
            series=column_series(labels=labels), space_attrs=' fallbackImg="1"')),
    ]


PACKAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package"
XLSX_TYPE = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"


def workbook():
    """A workbook holding the column chart's categories and values, as a chart embeds one."""
    import io

    import openpyxl

    book = openpyxl.Workbook()
    sheet = book.active
    sheet.title = "Sheet1"
    sheet.append(["", "Series"])
    for c, v in zip(CATEGORIES, VALUES):
        sheet.append([c, v])
    out = io.BytesIO()
    book.save(out)
    return out.getvalue()


def deck_external():
    """A chart's `cx:externalData` naming the workbook embedded beside it. A case is
    `(description, part, workbook)` where the chart relates a workbook."""
    vis = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    labels = f'<cx:dataLabels pos="outEnd">{vis}</cx:dataLabels>'
    linked = data().replace(
        "<cx:chartData>", '<cx:chartData><cx:externalData r:id="rId1" cx:autoUpdate="0"/>')
    return [
        ("base with labels", column(series=column_series(labels=labels))),
        ("externalData naming an embedded workbook", column(series=column_series(labels=labels), data_xml=linked),
         workbook()),
    ]


DECKS = {
    "axes": deck_axes,
    "units": deck_units,
    "units-percentage": deck_units_percentage,
    "boxes": deck_boxes,
    "labels": deck_labels,
    "same": deck_same,
    "colours": deck_colours,
    "dims": deck_dims,
    "titles": deck_titles,
    "lines": deck_lines,
    "risky-offset": deck_risky_offset,
    "risky-version": deck_risky_version,
    "risky-fallback": deck_risky_fallback,
    "external": deck_external,
}


def frame(n):
    return (
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"
        '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">'
        "<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"
        '<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/>'
        '<a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>'
        '<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">'
        '<mc:Choice xmlns:cx1="http://schemas.microsoft.com/office/drawing/2015/9/8/chartex" Requires="cx1">'
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Chart {n}"/><p:cNvGraphicFramePr/><p:nvPr/>'
        '</p:nvGraphicFramePr><p:xfrm><a:off x="457200" y="457200"/><a:ext cx="11277600" cy="5943600"/></p:xfrm>'
        '<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2014/chartex">'
        '<cx:chart xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex" r:id="rId10"/>'
        "</a:graphicData></a:graphic></p:graphicFrame></mc:Choice><mc:Fallback/></mc:AlternateContent>"
        "</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


def main():
    import zipfile

    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    base = zipfile.ZipFile(BASE)
    style, colors = base.read(STYLE), base.read(COLORS)
    cases = {}
    for name, build in DECKS.items():
        slides = []
        for n, (description, part, *book) in enumerate(build(), start=1):
            rels = relationships(
                ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                ("rId10", CHARTEX_REL, f"../charts/chartEx{n}.xml"),
            )
            chart_rel_list = [("rId2", STYLE_REL, f"style{n}.xml"), ("rId3", COLORS_REL, f"colors{n}.xml")]
            parts = {
                f"ppt/charts/chartEx{n}.xml": (CHARTEX_TYPE, part.encode()),
                f"ppt/charts/style{n}.xml": (STYLE_TYPE, style),
                f"ppt/charts/colors{n}.xml": (COLORS_TYPE, colors),
            }
            if book:
                chart_rel_list.insert(0, ("rId1", PACKAGE_REL, f"../embeddings/Microsoft_Excel_Worksheet{n}.xlsx"))
                parts[f"ppt/embeddings/Microsoft_Excel_Worksheet{n}.xlsx"] = (XLSX_TYPE, book[0])
            chart_rels = relationships(*chart_rel_list)
            parts[f"ppt/charts/_rels/chartEx{n}.xml.rels"] = (RELS_TYPE, chart_rels.encode())
            slides.append(Slide(frame(n), rels, parts=parts))
            cases.setdefault(name, []).append(description)
        write_deck(BASE, os.path.join(out, f"{name}.pptx"), slides)
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(cases, f, indent=1)


if __name__ == "__main__":
    main()
