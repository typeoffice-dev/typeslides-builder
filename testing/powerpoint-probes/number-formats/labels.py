"""Charts whose only words are the labels of their points, a code and a value each.

A chart is one series of bars across, unseen, over the whole slide. Its value axis runs from -base to 1 - base, so
the bars start at the share `base` of the slide's width and a label at the inside of a bar's base starts there: several
charts stand over one another, each with a column of labels of its own. A label shows its point's name before the
value, `[` between them, so that a value written as nothing and the blanks at its ends are read too."""

from chart_xml import NAMES_REST, UNSEEN, VALUES_REST, axis, bars, chart_space, inner, number_format, numbers, scaling, series, shown, text_look, words

ROWS = 40
BASES = (0.13, 0.38, 0.63, 0.88)
SIZE = 7


def label(place, code, *, named, language, colour):
    parts = ("val", "cat") if named else ("val",)
    return (
        f'<c:dLbl><c:idx val="{place}"/>{number_format(code)}{UNSEEN}{text_look(SIZE, language, colour)}<c:dLblPos val="inBase"/>'
        f"{shown(*parts)}<c:separator>[</c:separator></c:dLbl>"
    )


def chart(rows, names, base, *, named=True, language="en-US", colour="000000", date1904="0", tongue=None):
    """The labels of `rows`, pairs of a code and a value, from the top down."""
    labels = "".join(label(i, code, named=named, language=language, colour=colour) for i, (code, _) in enumerate(rows))
    # The rows a chart leaves empty keep the others at the pitch of a full one.
    empty = ROWS - len(rows)
    held = series(
        f'{UNSEEN}<c:invertIfNegative val="0"/><c:dLbls>{labels}{UNSEEN}{shown()}</c:dLbls>'
        f'<c:cat>{words([*names, *[""] * empty])}</c:cat><c:val>{numbers([*(value for _, value in rows), *["0"] * empty])}</c:val>'
    )
    axes = axis("catAx", 1, "l", scaling(turned=True), deleted=True, rest=NAMES_REST) + axis(
        "valAx", 2, "b", scaling(-base, round(1 - base, 4)), deleted=True, rest=VALUES_REST
    )
    return chart_space(bars(held, way="bar") + axes, size=SIZE, date1904=date1904, tongue=tongue, layout=inner(0, 0, 1, 1), language=language)
