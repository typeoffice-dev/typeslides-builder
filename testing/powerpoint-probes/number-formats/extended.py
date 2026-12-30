"""Extended charts (`cx:`): columns whose labels and value axis state one code each, and the bins of histograms."""

from xml.sax.saxutils import escape, quoteattr

from axes import ACCOUNTING

NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"'
)
VALUES = ("1234.567", "-5", "0", "2500")
CODES = (
    None, "General", "0", "0.0", "#,##0", ACCOUNTING, '_("₽"* #,##0_)', "#,##0_);[Red](#,##0)", "0;;", ";;;", '0;-0;"nil"', "[>=1000]0.0,\"K\";0", "0%", "0.0%", "0.0E+0", "# ?/?", "m/d/yyyy", "mmm-yy", "[h]:mm", "h:mm AM/PM", "[$-412]mmmm", "aaaa",
    "@", 'General"x"', "General\\%", "[$€-407]#,##0", "* 0", "_W0_W", "[Red]0", "[DBNum1]General", "[$-F800]dddd, mmmm dd, yyyy", "[$-411]ggge",
)
# Codes the other charts write through General, or as nothing: PowerPoint may refuse a part that states one.
REFUSED = ('"abc', "0 units", "0;0;0;0")
EMPTY = ("",)


def look(size, language="en-US"):
    return f'<cx:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr lang="{language}" sz="{size * 100}"/></a:pPr><a:endParaRPr lang="{language}"/></a:p></cx:txPr>'


def number_format(code, linked):
    return "" if code is None else f'<cx:numFmt formatCode={quoteattr(code)} sourceLinked="{int(linked)}"/>'


def chart(code, linked=False, cells="General", layout="clusteredColumn", inside="<cx:aggregation/>"):
    names = "".join(f'<cx:pt idx="{i}">{"abde"[i]}</cx:pt>' for i in range(len(VALUES)))
    values = "".join(f'<cx:pt idx="{i}">{escape(value)}</cx:pt>' for i, value in enumerate(VALUES))
    shown = '<cx:visibility seriesName="0" categoryName="0" value="1"/>'
    spot = "" if layout == "funnel" else ' pos="outEnd"'
    axes = (
        '<cx:axis id="0"><cx:catScaling gapWidth="0.5"/><cx:tickLabels/></cx:axis>'
        f'<cx:axis id="1"><cx:valScaling min="-1000" max="3000" majorUnit="1000"/><cx:tickLabels/>{number_format(code, linked)}{look(12)}</cx:axis>'
    )
    return space(
        f'<cx:strDim type="cat"><cx:lvl ptCount="{len(VALUES)}">{names}</cx:lvl></cx:strDim>'
        f'<cx:numDim type="val"><cx:lvl ptCount="{len(VALUES)}" formatCode={quoteattr(cells)}>{values}</cx:lvl></cx:numDim>',
        f'<cx:series layoutId="{layout}"><cx:tx><cx:txData><cx:v>First</cx:v></cx:txData></cx:tx>'
        f'<cx:dataLabels{spot}>{number_format(code, linked)}{look(12)}{shown}</cx:dataLabels><cx:dataId val="0"/><cx:layoutPr>{inside}</cx:layoutPr></cx:series>',
        axes,
    )


def space(data, series, axes):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<cx:chartSpace {NS}><cx:chartData><cx:data id="0">{data}</cx:data></cx:chartData>'
        f"<cx:chart><cx:plotArea><cx:plotAreaRegion>{series}</cx:plotAreaRegion>{axes}</cx:plotArea></cx:chart></cx:chartSpace>"
    )


HELD = ("0.25", "1.5", "1.75", "2.25", "3.5", "3.75", "4.25", "6")


def histogram(code, linked, cells):
    """Eight numbers in bins of 2.5, whose axis of bins states `code`."""
    values = "".join(f'<cx:pt idx="{i}">{value}</cx:pt>' for i, value in enumerate(HELD))
    return space(
        f'<cx:numDim type="val"><cx:lvl ptCount="{len(HELD)}" formatCode={quoteattr(cells)}>{values}</cx:lvl></cx:numDim>',
        '<cx:series layoutId="clusteredColumn"><cx:tx><cx:txData><cx:v>First</cx:v></cx:txData></cx:tx><cx:dataId val="0"/><cx:layoutPr><cx:binning intervalClosed="r"><cx:binSize val="2.5"/></cx:binning></cx:layoutPr></cx:series>',
        f'<cx:axis id="0"><cx:catScaling gapWidth="0"/><cx:tickLabels/>{number_format(code, linked)}{look(12)}</cx:axis><cx:axis id="1"><cx:valScaling/><cx:tickLabels/></cx:axis>',
    )


def treemap(code, linked, cells):
    """Four areas whose labels write a name and a value."""
    names = "".join(f'<cx:pt idx="{i}">{name}</cx:pt>' for i, name in enumerate("abde"))
    sizes = "".join(f'<cx:pt idx="{i}">{value}</cx:pt>' for i, value in enumerate(("1234.567", "900", "700", "500")))
    return space(
        f'<cx:strDim type="cat"><cx:lvl ptCount="4">{names}</cx:lvl></cx:strDim><cx:numDim type="size"><cx:lvl ptCount="4" formatCode={quoteattr(cells)}>{sizes}</cx:lvl></cx:numDim>',
        f'<cx:series layoutId="treemap"><cx:tx><cx:txData><cx:v>First</cx:v></cx:txData></cx:tx><cx:dataLabels pos="inEnd">{number_format(code, linked)}'
        '<cx:visibility seriesName="0" categoryName="1" value="1"/><cx:separator>, </cx:separator></cx:dataLabels><cx:dataId val="0"/></cx:series>',
        "",
    )


def charts():
    for code in CODES:
        yield {"place": "extended", "code": code, "values": VALUES}, chart(code)
    for code, linked in (('0.0"a"', True), ('0.0"a"', False), (None, False), ("General", True), ("General", False)):
        yield {"place": "extended", "code": code, "linked": linked, "cells": '0.00"c"', "values": VALUES}, chart(code, linked, '0.00"c"')
    for layout, inside in (("waterfall", "<cx:subtotals/>"), ("funnel", "")):
        yield {"place": "extended", "layout": layout, "code": ACCOUNTING, "values": VALUES}, chart(ACCOUNTING, layout=layout, inside=inside)
    for code, linked, cells in (('0.0"s"', False, "General"), ('0.0"s"', True, '0.00"c"'), (None, False, '0.00"c"'), ("General", False, '0.00"c"'), (None, False, "General")):
        yield {"place": "bins", "code": code, "linked": linked, "cells": cells, "values": HELD}, histogram(code, linked, cells)
    for code, linked, cells in (('0.0"s"', False, '0.00"c"'), ('0.0"s"', True, '0.00"c"'), (None, False, '0.00"c"'), ("General", False, '0.00"c"')):
        yield {"place": "treemap", "code": code, "linked": linked, "cells": cells}, treemap(code, linked, cells)


def refused(codes):
    for code in codes:
        yield {"place": "extended", "code": code, "values": VALUES}, chart(code)
