"""The chart parts of the chart-3d probe that read how a turned box stands: its walls and axes seen
from behind, from the left and from below, how high and how deep a box of rows is, and where the
names of a leaning axis and the room they take stand. Each builder returns a list of
`(description, chart part bytes)`.
"""

from chart_parts import (
    COLOURS, area3d, bar_plot, cat_ax, line3d, num_ref, ser_ax, space, sp, str_ref, surface, surface_plot, val_ax, view3d,
)

LONG = ["Category one", "Category two", "Category three", "Category four"]


def deck_sides():
    """Filled walls, every kind of series and every axis seen from behind and from the left, and
    category axes leaning from level toward upright on the page."""
    def turned(x, y, p=0):
        return view3d(x, y, r_ang=False, perspective=p)

    def named(x, y):
        return f"rotX {x} rotY {y} rAngAx 0 perspective 0"

    def walls(thickness=0):
        return (surface("floor", "FFE0A0", "000000", thickness) + surface("sideWall", "A0E0FF", "000000", thickness)
                + surface("backWall", "D0FFD0", "000000", thickness))

    rows = bar_plot(grouping="standard")
    three = cat_ax() + val_ax() + ser_ax()
    cases = [(f"filled walls, {named(20, y)}", space(bar_plot(), turned(20, y), walls())) for y in (110, 200, 340)]
    cases += [(f"walls 10 thick, {named(20, y)}", space(bar_plot(), turned(20, y), walls(10))) for y in (200, 290)]
    cases += [(f"filled walls, rotX 15 rotY {y} rAngAx 1", space(bar_plot(), view3d(15, y), walls())) for y in (120, 210)]
    cases += [(f"standard columns, {named(20, y)}", space(rows, turned(20, y))) for y in (70, 110, 160, 200, 250, 290, 340)]
    cases += [(f"clustered bars, {named(20, y)}", space(bar_plot(direction="bar"), turned(20, y))) for y in (160, 200, 340)]
    cases += [(f"area, {named(20, y)}", space(area3d() + three, turned(20, y))) for y in (200, 340)]
    cases += [(f"line, {named(20, y)}", space(line3d() + three, turned(20, y))) for y in (200, 340)]
    cases += [(f"surface, {named(30, y)}", space(surface_plot(bands=True), turned(30, y))) for y in (200, 340)]
    cases += [(f"leaning axis, {named(x, y)}", space(bar_plot(), turned(x, y)))
              for x, y in ((30, 40), (30, 45), (30, 50), (30, 55), (30, 60), (30, 65), (60, 30), (60, 45), (60, 50))]
    cases += [(f"standard columns, {named(-20, y)}", space(rows, turned(-20, y))) for y in (20, 200)]
    cases.append((f"clustered bars, {named(-20, 20)}", space(bar_plot(direction="bar"), turned(-20, 20))))
    return cases


def grown_plot(count, cats, grouping="standard", gap_width=150, gap_depth=None):
    """3D columns of `count` series over `cats` categories, each series one colour of three in turn."""
    names = [f"C{k + 1}" for k in range(cats)]
    body = ""
    for i in range(count):
        values = [10 + (7 * i + 11 * k) % 28 for k in range(cats)]
        body += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>S{i + 1}</c:v></c:tx>{sp(COLOURS[i % 3])}'
                 f'<c:invertIfNegative val="0"/><c:cat>{str_ref(names, f"Sheet1!$A$2:$A${cats + 1}")}</c:cat>'
                 f'<c:val>{num_ref(values, f"Sheet1!$B$2:$B${cats + 1}")}</c:val></c:ser>')
    rows = grouping == "standard"
    depth = f'<c:gapDepth val="{gap_depth}"/>' if gap_depth is not None else ""
    third = "3" if rows else "0"
    return (f'<c:bar3DChart><c:barDir val="col"/><c:grouping val="{grouping}"/><c:varyColors val="0"/>{body}'
            f'<c:gapWidth val="{gap_width}"/>{depth}<c:shape val="box"/><c:axId val="1"/><c:axId val="2"/>'
            f'<c:axId val="{third}"/></c:bar3DChart>' + cat_ax() + val_ax() + (ser_ax() if rows else ""))


def deck_rows():
    """How high and how deep a box is by its series, categories, gaps and depthPercent, its axes
    turned with it and at right angles."""
    turned, square = view3d(20, 30, r_ang=False, perspective=0), view3d(20, 30)
    cases = [(f"standard, {n} series, {k} categories, rAngAx 0", space(grown_plot(n, k), turned))
             for n, k in ((1, 4), (2, 4), (3, 4), (4, 4), (6, 4), (2, 2), (2, 8), (6, 2), (1, 1))]
    cases += [(f"standard, 2 series, gapDepth {g}, rAngAx 0", space(grown_plot(2, 4, gap_depth=g), turned)) for g in (0, 500)]
    cases += [(f"standard, 2 series, gapWidth {g}, rAngAx 0", space(grown_plot(2, 4, gap_width=g), turned)) for g in (0, 500)]
    cases += [(f"standard, 2 series, depthPercent {d}, rAngAx 0",
               space(grown_plot(2, 4), view3d(20, 30, r_ang=False, perspective=0, depth=d))) for d in (50, 200, 1000)]
    cases += [(f"clustered, {n} series, {k} categories, rAngAx 0", space(grown_plot(n, k, "clustered"), turned))
              for n, k in ((1, 1), (1, 2), (1, 4), (4, 4), (1, 8))]
    cases += [("clustered, 1 series, 4 categories, gapDepth 500, rAngAx 0", space(grown_plot(1, 4, "clustered", gap_depth=500), turned)),
              ("clustered, 1 series, 4 categories, depthPercent 1000, rAngAx 0",
               space(grown_plot(1, 4, "clustered"), view3d(20, 30, r_ang=False, perspective=0, depth=1000)))]
    cases += [(f"standard, {n} series, {k} categories, rAngAx 1", space(grown_plot(n, k), square)) for n, k in ((2, 4), (4, 4), (2, 2))]
    cases.append(("standard, 2 series, gapDepth 0, rAngAx 1", space(grown_plot(2, 4, gap_depth=0), square)))
    return cases


def text_look(size, face=None):
    """A `c:txPr` of `size` points in `face`."""
    font = f'<a:latin typeface="{face}"/>' if face else ""
    return ('<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr>'
            f'<a:defRPr sz="{size * 100}">{font}</a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>')


def named_plot(plot, names=None, rows=None):
    """`plot` with its four categories named `names` and its series named `rows`."""
    for old, new in zip(("Q1", "Q2", "Q3", "Q4"), names or ()):
        plot = plot.replace(f"<c:v>{old}</c:v>", f"<c:v>{new}</c:v>")
    for old, new in zip(("S1", "S2", "S3"), rows or ()):
        plot = plot.replace(f"<c:v>{old}</c:v>", f"<c:v>{new}</c:v>")
    return plot


def titled(plot):
    """`plot` with a title on each of its axes."""
    for tag, words in (("catAx", "Category title"), ("valAx", "Value title"), ("serAx", "Series title")):
        title = (f'<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1000" b="0"/><a:t>{words}</a:t></a:r></a:p>'
                 '</c:rich></c:tx><c:overlay val="0"/></c:title>')
        start = plot.find(f"<c:{tag}>")
        if start < 0:
            continue
        at = plot.index("<c:numFmt" if tag == "valAx" else "<c:majorTickMark", start)
        plot = plot[:at] + title + plot[at:]
    return plot


def points_plot(kind, count, cats, between="between"):
    """A 3D area, line or surface of `count` series over `cats` categories."""
    names = [f"C{k + 1}" for k in range(cats)]
    body = ""
    for i in range(count):
        values = [10 + (7 * i + 11 * k) % 28 for k in range(cats)]
        look = "" if kind == "surface" else sp(None, COLOURS[i % 3], 28575) if kind == "line" else sp(COLOURS[i % 3])
        marker = '<c:marker><c:symbol val="none"/></c:marker>' if kind == "line" else ""
        body += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>S{i + 1}</c:v></c:tx>{look}{marker}'
                 f'<c:cat>{str_ref(names, f"Sheet1!$A$2:$A${cats + 1}")}</c:cat><c:val>{num_ref(values, f"Sheet1!$B$2:$B${cats + 1}")}</c:val></c:ser>')
    ids = '<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/>'
    head = '<c:wireframe val="0"/>' if kind == "surface" else '<c:grouping val="standard"/><c:varyColors val="0"/>'
    return (f"<c:{kind}3DChart>{head}{body}{ids}</c:{kind}3DChart>" + cat_ax()
            + val_ax().replace('crossBetween val="between"', f'crossBetween val="{between}"') + ser_ax())


def deck_rooms():
    """Where a leaning axis turns from names under it to names beside it, how far the names stand from
    it by their size, length, offset and marks, the room they and the titles take from the plot, and
    the boxes of areas, lines, surfaces and stated heights."""
    def turned(x, y, height=None, perspective=0):
        return view3d(x, y, r_ang=False, perspective=perspective, height=height)

    columns, rows = bar_plot(), bar_plot(grouping="standard")
    long = named_plot(columns, LONG)
    long_rows = named_plot(rows, rows=("The first series", "The second series"))
    cases = [(f"lean, rotX {x} rotY {y}", space(columns, turned(x, y)))
             for x, y in ((30, 51), (30, 52), (30, 53), (30, 54), (60, 36), (60, 37), (60, 38), (60, 39), (45, 41), (45, 43), (45, 44))]
    cases += [(f"long names, rotX {x} rotY {y}", space(long, turned(x, y))) for x, y in ((30, 50), (30, 55), (30, 30), (20, 20), (30, 60), (30, 300))]
    cases += [(f"18 pt, rotX {x} rotY {y}", space(columns, turned(x, y), tx_pr=text_look(18))) for x, y in ((30, 40), (30, 60), (30, 300), (20, 200))]
    cases += [(f"18 pt Arial, rotX 30 rotY {y}", space(columns, turned(30, y), tx_pr=text_look(18, "Arial"))) for y in (40, 60)]
    for offset in (0, 300):
        plot = columns.replace('lblOffset val="100"', f'lblOffset val="{offset}"')
        cases += [(f"lblOffset {offset}, rotX 30 rotY {y}", space(plot, turned(30, y))) for y in (40, 60)]
    for mark in ("none", "cross"):
        plot = columns.replace('majorTickMark val="out"', f'majorTickMark val="{mark}"')
        cases += [(f"marks {mark}, rotX 30 rotY {y}", space(plot, turned(30, y))) for y in (40, 60)]
    cases += [(f"long series names, rotX 20 rotY {y}", space(long_rows, turned(20, y))) for y in (20, 70, 200, 340)]
    cases += [("standard, 18 pt, rotX 20 rotY 20", space(rows, turned(20, 20), tx_pr=text_look(18)))]
    cases += [(f"long series names, rotX 15 rotY {y} rAngAx 1", space(long_rows, view3d(15, y))) for y in (20, 340)]
    cases += [(f"values to 40000, rotX 20 rotY {y}",
               space(columns.replace('<c:max val="40"/>', '<c:max val="40000"/>').replace('majorUnit val="10"', 'majorUnit val="10000"'), turned(20, y)))
              for y in (20, 200)]
    cases += [(f"axis titles, rotX 20 rotY {y}", space(titled(rows), turned(20, y))) for y in (20, 70, 110, 200, 290, 340)]
    cases += [("axis titles, rotX 15 rotY 20 rAngAx 1", space(titled(rows), view3d(15, 20)))]
    cases += [("axis titles, bars, rotX 20 rotY 200", space(titled(bar_plot(direction="bar")), turned(20, 200)))]
    cases += [(f"{kind}, {n} series, {k} categories, {between}", space(points_plot(kind, n, k, between), turned(20, 30)))
              for kind, n, k, between in (("surface", 2, 4, "between"), ("surface", 6, 4, "between"), ("surface", 3, 8, "between"), ("surface", 3, 5, "midCat"),
                                          ("area", 1, 5, "between"), ("area", 3, 5, "between"), ("area", 3, 5, "midCat"), ("line", 3, 5, "between"), ("line", 3, 5, "midCat"))]
    cases += [(f"standard, 2 series, hPercent {h}, rAngAx 0", space(rows, turned(20, 30, h))) for h in (50, 100)]
    cases += [("clustered, hPercent 100, rAngAx 0", space(columns, turned(20, 30, 100))),
              ("standard, 2 series, hPercent 100, rAngAx 1", space(rows, view3d(20, 30, height=100))),
              ("stacked columns, rAngAx 0", space(bar_plot(grouping="stacked", top=60), turned(20, 30))),
              ("clustered bars, rAngAx 0", space(bar_plot(direction="bar"), turned(20, 30))),
              ("standard bars, rAngAx 0", space(bar_plot(direction="bar", grouping="standard"), turned(20, 30))),
              ("standard columns, rotX -20 rotY 30 rAngAx 1", space(rows, view3d(-20, 30)))]
    walls = "".join(surface(tag, fill, "000000", 10) for tag, fill in (("floor", "FFE0A0"), ("sideWall", "A0E0FF"), ("backWall", "D0FFD0")))
    cases += [(f"standard, walls 10 thick, rotX 20 rotY {y}", space(rows, turned(20, y), walls)) for y in (0, 90, 180, 270)]
    cases += [(f"standard, rotX {x} rotY {y}", space(rows, turned(x, y))) for x, y in ((90, 20), (90, 70), (90, 200), (90, 0), (-20, 70))]
    cases += [("axis titles, rotX 20 rotY 160", space(titled(rows), turned(20, 160))),
              ("axis titles, clustered, rotX 20 rotY 110", space(titled(columns), turned(20, 110))),
              ("axis titles, clustered, rotX 20 rotY 20", space(titled(columns), turned(20, 20)))]
    cases += [(f"lean, rotX 30 rotY {y} perspective {p}", space(columns, turned(30, y, perspective=p))) for y, p in ((44, 60), (48, 60), (52, 60), (36, 120), (40, 120), (48, 120))]
    cases += [(f"standard, rotX 30 rotY {y} perspective 60", space(rows, turned(30, y, perspective=60))) for y in (30, 50, 320)]
    cases += [(f"gap, rotX {x} rotY {y}", space(columns, turned(x, y))) for x, y in ((30, 65), (30, 70), (30, 75), (30, 80), (30, 85), (30, 90), (10, 30), (20, 45), (40, 40))]
    cases += [(f"gap, 18 pt, rotX 30 rotY {y}", space(columns, turned(30, y), tx_pr=text_look(18))) for y in (70, 80)]
    cases += [(f"gap, lblOffset {offset}, rotX 30 rotY 75", space(columns.replace('lblOffset val="100"', f'lblOffset val="{offset}"'), turned(30, 75))) for offset in (0, 300, 1000)]
    return cases
