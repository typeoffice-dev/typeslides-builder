"""Charts whose only words are the labels of one axis: a value axis, or a category or date axis whose names are numbers."""

from chart_xml import (
    DAYS_REST, NAMES_REST, UNSEEN, UNSEEN_NAMES, UNSEEN_VALUES, VALUES_REST, axis, bars, chart_space, inner, numbers, scaling, series, text_look, words,
)

FRAME = (160, 108)
SIZE = 9
SMALL, LARGE, FINE = (-2, 6, 2), (-2000, 6000, 2000), (0, 0.5, 0.1)

ACCOUNTING = '_(* #,##0_);_(* \\(#,##0\\);_(* "-"_);_(@_)'
VALUE_CODES = (
    "General", "0", "0.0", "#,##0", ACCOUNTING, "#,##0_);(#,##0)", "#,##0_);[Red](#,##0)", "0_W", "_W0", "_W_W0", "0_i", "0_x", "* 0", "*-0", "0*-", "*x0", "$* #,##0",
    "0* ", " 0", "0 ", "0%", "0.0%", "[Red]0", "[Blue]0;[Red]-0;[Green]0", "[Color10]0", "0;;", ";;;", "0;0;0;@", "@", '"x"', "# ?/?", "0.0E+0", "0.0??", "?0", "???", "#", "m/d/yyyy", "h:mm",
    "mmm", "yyyy", "[h]:mm", "aaaa", "dddd", "[>=2]0.0,\"K\";0", 'General"x"', "General\\%", "[$€-407]#,##0", "[$-412]mmmm", "[$-412]AM/PM h:mm", "[DBNum1]General", "0 units", "abc", '"abc',
    "0;0;0;0;0", "", "[$-F800]dddd, mmmm dd, yyyy", "[$-F400]h:mm:ss AM/PM", "[$-2000401]0", "0млн",
)
LARGE_CODES = (
    "General", "0", "#,##0", ACCOUNTING, '_("₽"* #,##0_);_("₽"* \\(#,##0\\);_("₽"* "-"_);_(@_)', '_-"₩"* #,##0_-;\\-"₩"* #,##0_-;_-"₩"* "-"_-;_-@_-', "#,##0,", '0.0,"K"', '[>=1000]0.0,"K";0', "m/d/yyyy", "yyyy",
    "mmm-yy", "d", "0.0E+0", "##0.0E+0", "[$-411]ge.m.d", "[DBNum1][$-411]General", "General;-General;\"nil\"", "0,000",
)
FINE_CODES = ("General", "0.00000000000000000000", "0.0##################", "# ?/?", "0%", "h:mm", "h:mm:ss.0", "0.0")
# Ends under General whose labels run past eleven characters.
WIDE = ((0, 3e11, 1e11), (0, 3e10, 1e10), (0, 3e-5, 1e-5), (0, 3e-10, 1e-10), (0, 1e-9, 2.5e-10), (99999999999, 100000000001, 1), (-3e11, 0, 1e11), (0, 1.5e10, 2.5e9), (0, 0.00125, 0.00025))
UNITS = (("thousands", None), ("thousands", "General"), ("thousands", "0.0"), ("thousands", "#,##0"), ("thousands", ACCOUNTING), ("thousands", "0.0%"), ("hundreds", "General"), (300, "General"), (300, "0.00"))

NUMBERS = ("-3", "0", "0.5", "1234.567", "45356.37855613426")
NAME_CODES = (
    "General", "0", "0.0", "#,##0", ACCOUNTING, "0.0;(0.0);\"nil\"", "[Red]0", "@", '"x"@', ";;;", "0%", "m/d/yyyy", "mmmm", "aaaa", "[$-412]mmmm", "h:mm", "* 0", "_W0", "0_W", "0*-", "# ?/?", "0.0E+0", "General\\%", "abc", "[>=1000]0.0,\"K\";0", "",
)
WORDS = ("Alpha", "Beta", "5", "1.50")
WORD_CODES = ("General", "@", '"x"@', '0;0;0;"t"@', ";;;", "0.0", "[Red]@", '0"n"')
DAYS = ("45292", "45323", "45352", "45383")
DAY_CODES = ("General", "0", "#,##0", "m/d/yyyy", "mmm-yy", "mmmm", "yyyy", "d", "[$-412]mmmm", "[$-411]ggge", "aaaa", ";;;", "[Red]m/d/yyyy", '"x"', "h:mm", "_(m/d/yyyy_)", "abc", "")


def value_axis(code, ends, *, linked=False, cells="General", own=None, colour=None, unit=None, grouping="clustered", more="", tongue=None):
    low, high, step = ends
    held = series(f'{UNSEEN}<c:invertIfNegative val="0"/><c:cat>{words(("a", "b"))}</c:cat><c:val>{numbers((1, 2), cells, own)}</c:val>') + more
    kind = "" if unit is None else f'<c:custUnit val="{unit}"/>' if isinstance(unit, int) else f'<c:builtInUnit val="{unit}"/>'
    units = f"<c:dispUnits>{kind}</c:dispUnits>" if kind else ""
    major = "" if step is None else f'<c:majorUnit val="{step!r}"/>'
    axes = UNSEEN_NAMES + axis(
        "valAx", 2, "l", scaling(low, high), code=code, linked=linked, look=text_look(SIZE, colour=colour), rest=f"{VALUES_REST}{major}{units}"
    )
    return chart_space(bars(held, grouping=grouping) + axes, layout=inner(0.8, 0.06, 0.18, 0.88), tongue=tongue)


def name_axis(code, names, *, linked=False, cells="General", own=None, kind="catAx", colour=None, tongue=None):
    """An axis up the left side with `names`: numbers where `cells`, the code of their cells, is not `words`."""
    held = words(names) if cells == "words" else numbers(names, cells, own, "A")
    bar = series(f'{UNSEEN}<c:invertIfNegative val="0"/><c:cat>{held}</c:cat><c:val>{numbers((1,) * len(names))}</c:val>')
    rest = NAMES_REST if kind == "catAx" else DAYS_REST.format(unit="months")
    axes = axis(kind, 1, "l", scaling(turned=True), code=code, linked=linked, look=text_look(SIZE, colour=colour), rest=rest)
    unseen = UNSEEN_VALUES.replace('<c:axPos val="l"/>', '<c:axPos val="b"/>')
    return chart_space(bars(bar, way="bar") + axes + unseen, layout=inner(0.8, 0.06, 0.18, 0.88), tongue=tongue)


def charts():
    """Each chart with what it states."""
    for code in VALUE_CODES:
        yield {"axis": "value", "code": code, "ends": SMALL}, value_axis(code, SMALL)
    for code in LARGE_CODES:
        yield {"axis": "value", "code": code, "ends": LARGE}, value_axis(code, LARGE)
    for code in FINE_CODES:
        yield {"axis": "value", "code": code, "ends": FINE}, value_axis(code, FINE)
    for ends in WIDE:
        yield {"axis": "value", "code": "General", "ends": ends}, value_axis("General", ends)
    for unit, code in UNITS:
        yield {"axis": "value", "code": code, "ends": LARGE, "unit": unit}, value_axis(code, LARGE, unit=unit)
    for code in ("[Red]0", "[Blue]0;[Red]-0;[Green]0"):
        yield {"axis": "value", "code": code, "ends": SMALL, "colour": "7030A0"}, value_axis(code, SMALL, colour="7030A0")
    yield from tied()
    for code in NAME_CODES:
        yield {"axis": "names", "code": code, "values": NUMBERS}, name_axis(code, NUMBERS)
    for cells, own in (("0.00\"c\"", None), (ACCOUNTING, None), ("General", None), ("0.00\"c\"", {1: "0.000\"p\"", 3: "m/d/yyyy"}), (None, None)):
        for code, linked in (("0.0\"a\"", True), ("0.0\"a\"", False), ("General", False), ("General", True), (None, False)):
            yield {"axis": "names", "code": code, "linked": linked, "cells": cells, "own": own, "values": NUMBERS}, name_axis(code, NUMBERS, linked=linked, cells=cells, own=own)
    for code in WORD_CODES:
        yield {"axis": "names", "code": code, "cells": "words", "values": WORDS}, name_axis(code, WORDS, cells="words")
    for code in DAY_CODES:
        yield {"axis": "days", "code": code, "values": DAYS}, name_axis(code, DAYS, kind="dateAx", cells="m/d/yyyy")
    for code, linked in (("mmm\"a\"", True), (None, False)):
        for own in (None, {1: "yyyy"}):
            yield {"axis": "days", "code": code, "linked": linked, "cells": "m/d/yyyy", "own": own, "values": DAYS}, name_axis(code, DAYS, kind="dateAx", linked=linked, cells="m/d/yyyy", own=own)
    for tongue in ("ko-KR", "de-DE"):
        yield {"axis": "days", "code": "mmmm", "tongue": tongue, "values": DAYS}, name_axis("mmmm", DAYS, kind="dateAx", cells="m/d/yyyy", tongue=tongue)
        yield {"axis": "value", "code": "mmmm", "tongue": tongue, "ends": LARGE}, value_axis("mmmm", LARGE, tongue=tongue)


def tied():
    """Value axes beside the codes of their cells: linked to them or not, or stating none."""
    other = series(f'{UNSEEN}<c:invertIfNegative val="0"/><c:cat>{words(("a", "b"))}</c:cat><c:val>{numbers((3, 4), "0.000\"o\"", column="C")}</c:val>', 1)
    cases = (
        ("0.0\"a\"", True, "0.00\"c\"", None, ""), ("0.0\"a\"", False, "0.00\"c\"", None, ""), ("0.0\"a\"", None, "0.00\"c\"", None, ""), (None, False, "0.00\"c\"", None, ""), ("General", False, "0.00\"c\"", None, ""),
        ("0.0\"a\"", True, "0.00\"c\"", {0: "0.0000\"p\""}, ""), ("0.0\"a\"", True, None, None, ""), ("0.0\"a\"", True, "0.00\"c\"", None, other), ("0.0\"a\"", True, "General", None, other), ("", True, "0.00\"c\"", None, ""), ("", False, "0.00\"c\"", None, ""),
    )
    for code, linked, cells, own, more in cases:
        case = {"axis": "value", "code": code, "linked": linked, "cells": cells, "own": own, "second": bool(more), "ends": SMALL}
        yield case, value_axis(code, SMALL, linked=linked, cells=cells, own=own, more=more)
    for code, linked in (("0%", True), ("0.0\"a\"", True), (None, False), ("General", False), ("0.0%", False), ("0.00", False)):
        case = {"axis": "value", "code": code, "linked": linked, "cells": "0.00\"c\"", "ends": (0, 1, 0.25), "grouping": "percentStacked"}
        yield case, value_axis(code, (0, 1, 0.25), linked=linked, cells="0.00\"c\"", grouping="percentStacked", more=other)


THIRD, NINE = 1 / 3, 1.23456789
# Ends whose labels run past the room General has on a value axis.
ROOMY = (
    (0, 1, THIRD), (-1, 0, THIRD), (0, 100, 100 / 3), (-100, 0, 100 / 3), (0, 1000, 1000 / 3), (0, 1e9, 2.5e8), (-1e9, 0, 2.5e8), (0, 1.234567890e9, 123456789), (0, 12.3456789, NINE), (0, 1.23456789e-3, 1.23456789e-4), (0, 1.23456789e-4, 1.23456789e-5),
    (0, 1.23456789e-8, 1.23456789e-9), (0, 100000, 12345.6789), (-100000, 0, 12345.6789), (0, 1e12, 1.23456789e11), (0, 1e-3, 1e-4), (0, 1e-7, 1.5e-8), (0, 99999999, 33333333), (0, 999999999, 333333333), (0, 1e8, 12345678.9), (0, 1e100, 1.23456789e99), (0, 1e9, 1e8 / 3),
)
LONG = ("0.3333333333333333", "-0.3333333333333333", "2500000000", "10000000000", "12345678901", "0.000012345678", "-1234567.891234")


def general():
    """General on value axes, beside other parts, over display units, and in the names of categories."""
    for ends in ROOMY:
        for code in ("General", 'General"x"'):
            yield {"axis": "value", "code": code, "ends": ends}, value_axis(code, ends)
    for unit in (300, "thousands"):
        yield {"axis": "value", "code": 'General"x"', "ends": LARGE, "unit": unit}, value_axis('General"x"', LARGE, unit=unit)
    yield {"axis": "value", "code": None, "ends": (0, 1, THIRD), "cells": "General"}, value_axis(None, (0, 1, THIRD))
    yield {"axis": "value", "code": "@", "ends": (0, 1, THIRD)}, value_axis("@", (0, 1, THIRD))
    yield {"axis": "value", "code": "0 units", "ends": (0, 1, THIRD)}, value_axis("0 units", (0, 1, THIRD))
    yield {"axis": "value", "code": "[Red]", "ends": (0, 1, THIRD)}, value_axis("[Red]", (0, 1, THIRD))
    yield {"axis": "names", "code": "General", "values": LONG}, name_axis("General", LONG)
    yield {"axis": "names", "code": None, "cells": "General", "values": LONG}, name_axis(None, LONG)
