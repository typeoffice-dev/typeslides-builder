"""Charts that write numbers in data tables, the equations of trendlines, the fields of labels, percent labels, and labels whose code
stands at several levels."""

from axes import ACCOUNTING
from chart_xml import (
    AXIS_IDS, NAMES_REST, UNSEEN, UNSEEN_NAMES, UNSEEN_VALUES, VALUES_REST, axis, bars, chart_space, inner, number_format, numbers, scaling, series, shown, text_look, words,
)

SIZE = 9
LABELS_URI = "{CE6537A1-D6FC-4f65-9D91-7224C49458BB}"
CROSSED = axis("valAx", 1, "b", scaling(), deleted=True, rest='<c:crossBetween val="midCat"/>') + axis(
    "valAx", 2, "l", scaling(), deleted=True, rest='<c:crossBetween val="midCat"/>'
)
CELLS, OWN, LABEL = '0.00"c"', '0.000"p"', '0.0"s"'


# ── data tables ──
TABLE = (
    '<c:dTable><c:showHorzBorder val="0"/><c:showVertBorder val="0"/><c:showOutline val="0"/><c:showKeys val="0"/>'
    + text_look(SIZE) + "</c:dTable>"
)
TABLE_VALUES = ("1234.567", "-5", "0")


def table(cells, own=None, code="General", linked=False, second=None, label=None):
    labels = f"<c:dLbls>{number_format(label)}{UNSEEN}{text_look(SIZE)}{shown('val')}</c:dLbls>" if label else ""
    body = f'{UNSEEN}<c:invertIfNegative val="0"/>{labels}<c:cat>{words(("a", "b", "d"))}</c:cat><c:val>'
    held = series(f"{body}{numbers(TABLE_VALUES, cells, own)}</c:val>", 0, "First")
    if second:
        held += series(f'{body}{numbers(TABLE_VALUES, second, column="C")}</c:val>', 1, "Second")
    names = axis("catAx", 1, "b", scaling(), look=text_look(SIZE), rest='<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>')
    values = axis("valAx", 2, "l", scaling(), deleted=True, code=code, linked=linked, rest=VALUES_REST)
    return chart_space(bars(held) + names + values + TABLE, size=SIZE)


def tables():
    cases = (
        {"cells": "General"}, {"cells": CELLS}, {"cells": CELLS, "own": {1: OWN}}, {"cells": "General", "own": {0: OWN, 2: "m/d/yyyy"}}, {"cells": None}, {"cells": None, "own": {0: OWN}}, {"cells": ACCOUNTING}, {"cells": "[Red]0"},
        {"cells": "General", "code": '0.0"a"'}, {"cells": CELLS, "code": '0.0"a"'}, {"cells": CELLS, "code": '0.0"a"', "linked": True}, {"cells": "m/d/yyyy"}, {"cells": "@"}, {"cells": ";;;"}, {"cells": "0.0%"}, {"cells": "* 0"},
        {"cells": CELLS, "second": '0.0"d"'}, {"cells": "General", "label": LABEL}, {"cells": '"abc'}, {"cells": '#,##0;[Red]-#,##0;"nil"'},
    )
    for case in cases:
        yield {"place": "table", "values": TABLE_VALUES, **case}, table(**case)


# ── trendlines ──
CURVES = {
    "linear": ("1232.067", "1229.567", "1227.067", "1224.567"),
    "poly": ("9.5", "8", "7.5", "8"),
    "steep": ("0.0000125", "0.0000275", "0.0000425", "0.0000575"),
    "huge": ("12500000", "27500000", "42500000", "57500000"),
}


def trendline(code, linked=False, curve="linear", cells="General", language="en-US"):
    ys = CURVES[curve]
    kind = '<c:trendlineType val="poly"/><c:order val="2"/>' if curve == "poly" else '<c:trendlineType val="linear"/>'
    said = f"<c:trendlineLbl><c:layout/>{number_format(code, linked)}{UNSEEN}{text_look(SIZE, language)}</c:trendlineLbl>"
    line = f'<c:trendline>{UNSEEN}{kind}<c:dispRSqr val="1"/><c:dispEq val="1"/>{said}</c:trendline>'
    held = series(f'{UNSEEN}<c:marker><c:symbol val="none"/></c:marker>{line}<c:xVal>{numbers((1, 2, 3, 4), column="A")}</c:xVal><c:yVal>{numbers(ys, cells)}</c:yVal><c:smooth val="0"/>')
    plot = f'<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{held}{AXIS_IDS}</c:scatterChart>{CROSSED}'
    return chart_space(plot, size=SIZE)


def trendlines():
    codes = (
        None, "General", "0.00", "0", "#,##0.000", "0.0E+00", "0%", "0.0;(0.0)", "0.0;(0.0);\"nil\"", "+0.0;-0.0", "[Red]0.0", "m/d/yyyy", "mmmm", "@", ";;;", '0.0"x"', '"x"', "# ?/?", ACCOUNTING, "* 0.0", "_W0.0", "General\\%", "abc", "", "0.00000000000000", "$#,##0.00",
    )
    for code in codes:
        yield {"place": "trendline", "code": code, "curve": "linear"}, trendline(code)
    for curve in ("poly", "steep", "huge"):
        for code in (None, "General", "0.00", "0.0;(0.0)", "0.0E+00"):
            yield {"place": "trendline", "code": code, "curve": curve}, trendline(code, curve=curve)
    for code, linked in (("0.0\"a\"", True), ("General", True), (None, False)):
        yield {"place": "trendline", "code": code, "linked": linked, "cells": CELLS, "curve": "linear"}, trendline(code, linked=linked, cells=CELLS)


# ── fields ──
def field(kind, place):
    return f'<a:fld id="{{0F0E0D0C-0000-4000-8000-{place:012d}}}" type="{kind}"><a:rPr lang="en-US"/><a:t>[{kind}]</a:t></a:fld>'


def said(text):
    return f'<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r>'


def rich(place, runs, code, linked, spot, parts=("val",)):
    extension = f'<c:extLst><c:ext uri="{LABELS_URI}"><c15:dlblFieldTable/><c15:showDataLabelsRange val="0"/></c:ext></c:extLst>'
    where = f'<c:dLblPos val="{spot}"/>' if spot else ""
    return (
        f'<c:dLbl><c:idx val="{place}"/><c:tx><c:rich><a:bodyPr wrap="none"/><a:lstStyle/><a:p>{runs}</a:p></c:rich></c:tx>'
        f"{number_format(code, linked)}{UNSEEN}{where}{shown(*parts)}{extension}</c:dLbl>"
    )


SPOTS = {"bar": "inBase", "scatter": "r", "bubble": "r", "pie": "bestFit", "doughnut": ""}
XS, YS, SIZES, SHARES = ("1.5", "2.5", "3.5"), ("1234.567", "-5", "0"), ("5.25", "7", "9"), ("1", "2", "4")


def labelled(chart, labels, cells=CELLS, own=None):
    """A chart of three points with `labels`, the `c:dLbls` of its one series: `bar`, `pie`, `doughnut`, `scatter` or `bubble`. Its
    names and values are numbers with a code of their own each."""
    round_one = chart in ("pie", "doughnut")
    names, values = numbers(XS, '0.00"x"', column="A"), numbers(SHARES if round_one else YS, cells, own)
    named = f"<c:cat>{names}</c:cat><c:val>{values}</c:val>"
    placed = f"<c:xVal>{names}</c:xVal><c:yVal>{values}</c:yVal>"
    invert, plain = '<c:invertIfNegative val="0"/>', '<c:varyColors val="0"/>'
    if chart == "bar":
        plot = bars(series(f"{UNSEEN}{invert}{labels}{named}", name="First")) + UNSEEN_NAMES + UNSEEN_VALUES
    elif round_one:
        hole = '<c:holeSize val="50"/>' if chart == "doughnut" else ""
        plot = f'<c:{chart}Chart>{plain}{series(f"{UNSEEN}{labels}{named}", name="First")}<c:firstSliceAng val="0"/>{hole}</c:{chart}Chart>'
    elif chart == "scatter":
        held = series(f'{UNSEEN}<c:marker><c:symbol val="none"/></c:marker>{labels}{placed}<c:smooth val="0"/>', name="First")
        plot = f'<c:scatterChart><c:scatterStyle val="lineMarker"/>{plain}{held}{AXIS_IDS}</c:scatterChart>{CROSSED}'
    else:
        size = numbers(SIZES, '0.000"b"', column="C")
        held = series(f"{UNSEEN}{invert}{labels}{placed}<c:bubbleSize>{size}</c:bubbleSize>", name="First")
        plot = f'<c:bubbleChart>{plain}{held}<c:bubbleScale val="20"/>{AXIS_IDS}</c:bubbleChart>{CROSSED}'
    return chart_space(plot, size=SIZE)


def with_fields(chart, kind, code, linked, own=None):
    """A chart whose three labels each hold one field between brackets."""
    labels = "".join(rich(i, said("[") + field(kind, i + 1) + said("]"), code, linked, SPOTS[chart]) for i in range(3))
    return labelled(chart, f"<c:dLbls>{labels}{UNSEEN}{text_look(SIZE)}{shown()}</c:dLbls>", own=own)


def fields():
    for chart, kinds in (("bar", ("VALUE", "CATEGORYNAME", "PERCENTAGE", "SERIESNAME")), ("scatter", ("VALUE", "XVALUE", "YVALUE", "CATEGORYNAME")), ("bubble", ("VALUE", "XVALUE", "YVALUE", "BUBBLESIZE", "CATEGORYNAME")), ("pie", ("VALUE", "PERCENTAGE", "CATEGORYNAME"))):
        for kind in kinds:
            for code, linked in ((LABEL, False), (LABEL, True), (None, False), ("General", False)):
                yield {"place": "field", "chart": chart, "field": kind, "code": code, "linked": linked, "cells": CELLS}, with_fields(chart, kind, code, linked)
    for code in ("* 0", "0* ", "_W0_W", ACCOUNTING, ";;;", "[Red]0", "@", "mmmm", "0;;", '"x"'):
        yield {"place": "field", "chart": "bar", "field": "VALUE", "code": code, "linked": False}, with_fields("bar", "VALUE", code, False)
    for code in ("0.0%", "0.000%", "0", "[Red]0%"):
        yield {"place": "field", "chart": "pie", "field": "PERCENTAGE", "code": code, "linked": False}, with_fields("pie", "PERCENTAGE", code, False)
    yield {"place": "field", "chart": "bar", "field": "VALUE", "code": LABEL, "linked": True, "own": {0: OWN}}, with_fields("bar", "VALUE", LABEL, True, {0: OWN})


# ── plain labels of other charts ──
def plain(chart, parts, code, linked, cells=CELLS):
    """A chart whose three labels each show `parts`."""
    where = f'<c:dLblPos val="{SPOTS[chart]}"/>' if SPOTS[chart] else ""
    labels = f"<c:dLbls>{number_format(code, linked)}{UNSEEN}{text_look(SIZE)}{where}{shown(*parts)}<c:separator>|</c:separator></c:dLbls>"
    return labelled(chart, labels, cells)


def shares():
    """Labels that show a share, alone and beside the value or the name."""
    for code, linked in (
        (None, False), ("General", False), ("0%", False), ("0.0%", False), ("0.00%", False), ("0", False), ("0.0", False), ("#,##0.0", False), ("[Red]0.0%", False), ("0.0\"x\"", False), ("m/d/yyyy", False), ("@", False), (";;;", False),
        ("0.0%", True), ("General", True), ("0.0%", None), ("0%;-0%;\"nil\"", False), ("# ?/?", False), ("_(* 0.0%_)", False), ("", False), ("abc", False),
    ):
        yield {"place": "share", "parts": ["percent"], "code": code, "linked": linked, "cells": CELLS}, plain("pie", ("percent",), code, linked)
    for parts in (("val", "percent"), ("cat", "percent"), ("ser", "percent"), ("cat", "val"), ("cat",)):
        for code, linked in (("0.0%", False), ("0.0\"s\"", False), (None, False), ("0.0%", True)):
            yield {"place": "share", "parts": parts, "code": code, "linked": linked, "cells": CELLS}, plain("pie", parts, code, linked)
    yield {"place": "share", "chart": "doughnut", "parts": ["percent"], "code": "0.0%", "linked": False, "cells": CELLS}, plain("doughnut", ("percent",), "0.0%", False)
    yield {"place": "share", "chart": "pie", "parts": ["percent"], "code": None, "linked": False, "cells": "0.00%"}, plain("pie", ("percent",), None, False, cells="0.00%")
    for chart, parts in (("bar", ("cat",)), ("bar", ("cat", "val")), ("scatter", ("cat",)), ("scatter", ("cat", "val")), ("scatter", ("val",)), ("bubble", ("size",)), ("bubble", ("cat", "val", "size"))):
        for code, linked in ((LABEL, False), (LABEL, True), (None, False)):
            yield {"place": "parts", "chart": chart, "parts": parts, "code": code, "linked": linked, "cells": CELLS}, plain(chart, parts, code, linked)


# ── the levels a label's code stands at ──
def levels(point=None, group=None, whole=None, cells=CELLS, own=None, without=()):
    """A bar chart of the values YS: `point`, `group` and `whole` are the (code, linked) of the first point's label, of the series'
    labels and of the bar group's, None where that level states none; `without` names the parts the label leaves out."""

    def body(stated, leave=()):
        code, linked = stated or (None, False)
        return f'{number_format(code, linked)}{UNSEEN}{text_look(SIZE)}<c:dLblPos val="inBase"/>{shown("val", without=leave)}'

    one = f'<c:dLbl><c:idx val="0"/>{body(point if point != "none" else None, without)}</c:dLbl>' if point else ""
    held = f"<c:dLbls>{one}{body(group if group != 'none' else None)}</c:dLbls>" if one or group else ""
    bar = series(f'{UNSEEN}<c:invertIfNegative val="0"/>{held}<c:cat>{words(("a", "b", "d"))}</c:cat><c:val>{numbers(YS, cells, own)}</c:val>')
    all_of = f"<c:dLbls>{body(whole if whole != 'none' else None)}</c:dLbls>" if whole else ""
    return chart_space(bars(bar, labels=all_of) + UNSEEN_NAMES + UNSEEN_VALUES, size=SIZE)


def precedence():
    d, s, g = '0.0"d"', '0.0"s"', '0.0"g"'
    own = {0: OWN, 1: OWN}
    cases = (
        {"group": (s, False)}, {"group": (s, True)}, {"group": (s, None)}, {"group": "none"}, {"whole": (g, False)}, {"whole": (g, True)}, {"whole": "none"}, {"group": "none", "whole": (g, False)}, {"group": (s, False), "whole": (g, False)},
        {"point": (d, False), "group": (s, False)}, {"point": "none", "group": (s, False)}, {"point": (d, True), "group": (s, False)}, {"point": (d, False), "group": "none"}, {"point": "none", "group": "none"}, {"point": (d, None), "group": (s, False)},
        {"point": "none", "group": "none", "whole": (g, False)}, {"point": (d, True), "group": "none", "own": own}, {"group": (s, True), "own": own}, {"group": "none", "own": own}, {"group": (s, False), "own": own}, {"group": (s, True), "cells": "General"},
        {"group": (s, True), "cells": None}, {"group": "none", "cells": None}, {"group": ("General", False)}, {"group": ("General", True)}, {"group": ("", False)}, {"group": ("", True)}, {"group": (s, True), "cells": ""}, {"point": ("General", False), "group": (s, False)},
        {"point": (d, False), "group": (s, False), "without": ("percent",)}, {"point": (d, False), "group": (s, False), "without": ("size",)}, {"point": (d, False), "group": (s, False), "without": ("key", "cat", "ser", "percent", "size")},
    )
    for case in cases:
        yield {"place": "levels", "values": YS, **case}, levels(**case)


def charts():
    yield from tables()
    yield from trendlines()
    yield from fields()
    yield from shares()
    yield from precedence()


# ── colours, percentages beside values, blanks at the ends ──
RED, TWO = "[Red]0.0", "[Blue]0.0;[Red]-0.0"


def columns(code):
    """Three columns whose labels stand over their middles."""
    labels = f'<c:dLbls>{number_format(code)}{UNSEEN}{text_look(SIZE)}<c:dLblPos val="outEnd"/>{shown("val")}</c:dLbls>'
    held = series(f'{UNSEEN}<c:invertIfNegative val="0"/>{labels}<c:cat>{words(("a", "b", "d"))}</c:cat><c:val>{numbers(("5", "55", "555"), code)}</c:val>')
    return chart_space(bars(held) + UNSEEN_NAMES + UNSEEN_VALUES, size=SIZE)


def groups(code, linked, without, cells=CELLS):
    """Bars whose labels are all the group's own, with `without` left out of what they state."""
    held = f'<c:dLbls>{number_format(code, linked)}{UNSEEN}{text_look(SIZE)}<c:dLblPos val="inBase"/>{shown("val", without=without)}</c:dLbls>'
    bar = series(f'{UNSEEN}<c:invertIfNegative val="0"/>{held}<c:cat>{words(("a", "b", "d"))}</c:cat><c:val>{numbers(YS, cells)}</c:val>')
    return chart_space(bars(bar) + UNSEEN_NAMES + UNSEEN_VALUES, size=SIZE)


def more():
    for chart, parts in (
        ("bar", ("val",)), ("bar", ("cat", "val")), ("bar", ("ser", "val")), ("bar", ("cat",)), ("bar", ("val", "percent")), ("bar", ("cat", "val", "percent")), ("pie", ("val",)), ("pie", ("cat", "val")), ("pie", ("val", "percent")), ("pie", ("percent",)),
        ("scatter", ("val",)), ("scatter", ("cat",)), ("scatter", ("cat", "val")), ("scatter", ("val", "percent")), ("bubble", ("val",)), ("bubble", ("cat",)), ("bubble", ("size",)), ("bubble", ("cat", "val", "size")), ("bubble", ("val", "size")),
    ):
        for code, linked, cells in ((TWO, False, CELLS), (LABEL, True, TWO), (None, False, TWO), (LABEL, False, TWO)):
            yield {"place": "coloured", "chart": chart, "parts": parts, "code": code, "linked": linked, "cells": cells}, plain(chart, parts, code, linked, cells)
    for left in ("key", "val", "cat", "ser", "percent", "size"):
        for code, linked in ((LABEL, False), (None, False)):
            yield {"place": "left out", "code": code, "linked": linked, "without": left}, groups(code, linked, (left,))
    for code in ("0", "0_W_W_W_W", "_W_W_W_W0", "0    ", "    0", "_W_W0_W_W"):
        yield {"place": "columns", "code": code}, columns(code)
        yield {"place": "table", "cells": code, "values": TABLE_VALUES}, table(code)
    for code, linked in ((RED, False), (RED, True), (None, False)):
        yield {"place": "field", "chart": "bar", "field": "VALUE", "code": code, "linked": linked, "cells": RED}, with_fields("bar", "VALUE", code, linked)
    for code in ("General", 'General"x"', "@", "0 units", "[Red]", "0.0E+00", "0.000000000000000000"):
        yield {"place": "trendline", "code": code, "curve": "linear"}, trendline(code)
        yield {"place": "trendline", "code": code, "curve": "steep"}, trendline(code, curve="steep")
    yield {"place": "table", "cells": "General", "values": LONG}, long_table()


LONG = ("0.3333333333333333", "-1234567.891234", "12345678901")


def long_table():
    held = series(f'{UNSEEN}<c:invertIfNegative val="0"/><c:cat>{words(("a", "b", "d"))}</c:cat><c:val>{numbers(LONG, "General")}</c:val>', 0, "First")
    names = axis("catAx", 1, "b", scaling(), look=text_look(SIZE), rest='<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>')
    values = axis("valAx", 2, "l", scaling(), deleted=True, code="General", linked=False, rest=VALUES_REST)
    return chart_space(bars(held) + names + values + TABLE, size=SIZE)


def surface(code, linked, cells):
    """A surface seen from above whose legend names the bands of its value axis."""
    held = "".join(
        series(f'<c:cat>{words(("a", "b", "d"))}</c:cat><c:val>{numbers(row, cells)}</c:val>', i, name) for i, (name, row) in enumerate((("First", ("0", "1", "2")), ("Second", ("1", "2", "4"))))
    )
    ids = '<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/>'
    names = axis("catAx", 1, "b", scaling(), deleted=True, rest=NAMES_REST)
    values = axis("valAx", 2, "l", scaling(0, 4), code=code, linked=linked, look=text_look(SIZE), rest='<c:crossBetween val="midCat"/><c:majorUnit val="2"/>')
    along = axis("serAx", 3, "b", scaling(), deleted=True).replace('<c:crossAx val="0"/>', '<c:crossAx val="1"/>')
    legend = f'<c:legend><c:legendPos val="r"/><c:overlay val="0"/>{text_look(SIZE)}</c:legend>'
    seen = '<c:view3D><c:rotX val="90"/><c:rotY val="0"/><c:rAngAx val="0"/><c:perspective val="0"/></c:view3D>'
    part = chart_space(f'<c:surfaceChart><c:wireframe val="0"/>{held}{ids}</c:surfaceChart>{names}{values}{along}', size=SIZE)
    return part.replace("<c:plotArea>", f"{seen}<c:plotArea>").replace("<c:plotVisOnly", f"{legend}<c:plotVisOnly")


def bands():
    for code, linked, cells in (('0.0"a"', False, CELLS), (None, False, CELLS), ("General", True, CELLS), ("[Red]0", False, CELLS)):
        yield {"place": "bands", "code": code, "linked": linked, "cells": cells}, surface(code, linked, cells)
