"""The chart parts of the chart-3d probe that read what a 3D chart shows beside its bodies: the data
labels of every kind, and the axes under each setting a chart file states for them. Each builder
returns a list of `(description, chart part bytes)`.
"""

from chart_parts import (
    CATEGORIES, area3d, bar_plot, cat_ax, labels_over_max, line3d, num_ref, pie3d, ser_ax, space, sp, str_ref, surface,
    surface_plot, val_ax, view3d,
)
from turned_parts import LONG, named_plot, text_look, titled

FLAGS = ("LegendKey", "Val", "CatName", "SerName", "Percent", "BubbleSize")


def labels(*shown, pos=None, box=True, look="", separator=None, leaders=False, one=""):
    """`c:dLbls` showing `shown`, its boxes bordered so that they read in the drawing; `one`, `c:dLbl`s
    of single points, comes first."""
    out = one + (sp(None, "FF00FF", 3175) if box else "") + look
    if pos:
        out += f'<c:dLblPos val="{pos}"/>'
    out += "".join(f'<c:show{flag} val="{int(flag in shown)}"/>' for flag in FLAGS)
    if separator:
        out += f"<c:separator>{separator}</c:separator>"
    if leaders:
        out += f'<c:showLeaderLines val="1"/><c:leaderLines>{sp(None, "00AAAA", 9525)}</c:leaderLines>'
    return f"<c:dLbls>{out}</c:dLbls>"


def point_label(index, x, y, *shown):
    """The label of point `index` moved by `x`, `y`, shares of the chart."""
    return (f'<c:dLbl><c:idx val="{index}"/><c:layout><c:manualLayout><c:x val="{x}"/><c:y val="{y}"/></c:manualLayout></c:layout>'
            f'{sp(None, "FF00FF", 3175)}' + "".join(f'<c:show{flag} val="{int(flag in shown)}"/>' for flag in FLAGS) + "</c:dLbl>")


def labelled(plot, stated):
    """`plot` with `stated` in each of its series, before its categories."""
    return plot.replace("<c:cat>", stated + "<c:cat>")


def turned(x, y, perspective=0):
    return view3d(x, y, r_ang=False, perspective=perspective)


def deck_labels():
    """Data labels of 3D columns, bars, lines, areas and pies under several views."""
    value = labels("Val")
    columns, rows = bar_plot(), bar_plot(grouping="standard")
    stacked = bar_plot(grouping="stacked", top=60)
    three = cat_ax() + val_ax() + ser_ax()
    lines, areas = line3d() + three, area3d() + three
    square = view3d()
    cases = [("columns, rAngAx 1", space(labelled(columns, value), square))]
    cases += [(f"columns, rotX {x} rotY {y}", space(labelled(columns, value), turned(x, y)))
              for x, y in ((20, 20), (20, 70), (20, 200), (20, 290), (20, 340), (-20, 20), (90, 20))]
    cases += [("columns, rotX 20 rotY 20 perspective 60", space(labelled(columns, value), turned(20, 20, 60))),
              ("columns, 18 pt", space(labelled(columns, labels("Val", look=text_look(18))), square)),
              ("columns, all but percent, key", space(labelled(columns, labels("LegendKey", "Val", "CatName", "SerName")), square)),
              ("columns, separator newline", space(labelled(columns, labels("Val", "CatName", separator="\n")), square)),
              ("columns, point 1 moved", space(labelled(columns, labels("Val", one=point_label(1, 0.05, -0.1, "Val"))), square)),
              ("columns, max 20, over max shown", space(labelled(bar_plot(top=20), value), square)),
              ("columns, max 20, over max 0", space(labelled(bar_plot(top=20), value), square, ext=labels_over_max(0)))]
    cases += [(f"columns, shape {shape}", space(labelled(bar_plot(shape=shape), value), square)) for shape in ("cylinder", "cone", "pyramidToMax")]
    negative = columns
    for number in (30, 14):
        negative = negative.replace(f"<c:v>{number}</c:v>", f"<c:v>-{number}</c:v>")
    negative = negative.replace('<c:min val="0"/>', '<c:min val="-40"/>')
    cases += [("columns, negatives, rAngAx 1", space(labelled(negative, value), square)),
              ("columns, negatives, rotX 20 rotY 20", space(labelled(negative, value), turned(20, 20)))]
    cases += [("stacked columns, rAngAx 1", space(labelled(stacked, value), square)),
              ("stacked columns, rotX 20 rotY 200", space(labelled(stacked, value), turned(20, 200))),
              ("percent stacked columns", space(labelled(bar_plot(grouping="percentStacked"), value), square)),
              ("standard columns, rotX 20 rotY 20", space(labelled(rows, value), turned(20, 20))),
              ("standard columns, rotX 20 rotY 200", space(labelled(rows, value), turned(20, 200))),
              ("bars, rAngAx 1", space(labelled(bar_plot(direction="bar"), value), square)),
              ("bars, rotX 20 rotY 20", space(labelled(bar_plot(direction="bar"), value), turned(20, 20))),
              ("bars, rotX 20 rotY 200", space(labelled(bar_plot(direction="bar"), value), turned(20, 200))),
              ("stacked bars, rAngAx 1", space(labelled(bar_plot(direction="bar", grouping="stacked", top=60), value), square))]
    for kind, plot in (("lines", lines), ("areas", areas)):
        cases += [(f"{kind}, rAngAx 1", space(labelled(plot, value), square)),
                  (f"{kind}, rotX 20 rotY 20", space(labelled(plot, value), turned(20, 20))),
                  (f"{kind}, rotX 20 rotY 200", space(labelled(plot, value), turned(20, 200)))]
    cases += [("areas, series and category names", space(labelled(areas, labels("SerName", "CatName")), square)),
              ("stacked areas", space(labelled(area3d("stacked") + cat_ax() + val_ax(top=60), value), square))]
    return cases


def deck_pie_labels():
    """Data labels of 3D pies: each place a file states, tilts, turns, an exploded slice, leader lines."""
    def pie(stated, x=30, y=0, explode=None, perspective=30, legend=""):
        return space(labelled(pie3d(explode), stated), view3d(x, y, r_ang=False, perspective=perspective), "", legend=legend)

    legend = '<c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend>'
    cases = [(f"pie, place {pos or 'not stated'}", pie(labels("Val", pos=pos))) for pos in (None, "bestFit", "ctr", "inEnd", "outEnd")]
    cases += [(f"pie, {pos}, rotX {x} rotY {y}", pie(labels("Val", pos=pos), x, y))
              for pos in ("ctr", "inEnd", "outEnd") for x, y in ((10, 0), (75, 0), (30, 120))]
    cases += [("pie, outEnd, perspective 0", pie(labels("Val", pos="outEnd"), perspective=0)),
              ("pie, percent and category, bestFit", pie(labels("Percent", "CatName", pos="bestFit"))),
              ("pie, percent and category, outEnd", pie(labels("Percent", "CatName", pos="outEnd"))),
              ("pie, percent, legend right", pie(labels("Percent", pos="outEnd"), legend=legend)),
              ("pie, slice 2 exploded 25, outEnd", pie(labels("Val", pos="outEnd"), explode=25)),
              ("pie, slice 2 exploded 25, ctr", pie(labels("Val", pos="ctr"), explode=25)),
              ("pie, 18 pt, outEnd", pie(labels("Val", pos="outEnd", look=text_look(18)))),
              ("pie, point 1 moved, leader lines", pie(labels("Val", pos="outEnd", leaders=True, one=point_label(1, 0.1, 0.1, "Val")))),
              ("pie, no labels", pie(labels()))]
    return cases


def sliced(values, stated, x, y=0, names=None, perspective=0):
    """A 3D pie of `values`, a slice a colour, its labels as `stated`, tilted by `x` and turned by `y`."""
    colours = ["E04040", "4060E0", "40A040", "E0A040", "8060C0", "40A0A0"]
    names = names or [f"N{i + 1}" for i in range(len(values))]
    points = "".join(f'<c:dPt><c:idx val="{i}"/><c:bubble3D val="0"/>{sp(c)}</c:dPt>' for i, c in enumerate(colours[:len(values)]))
    last = len(values) + 1
    series = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{points}{stated}<c:cat>{str_ref(names, f"Sheet1!$A$2:$A${last}")}</c:cat>'
              f'<c:val>{num_ref(values, f"Sheet1!$B$2:$B${last}")}</c:val></c:ser>')
    return space(f'<c:pie3DChart><c:varyColors val="1"/>{series}</c:pie3DChart>', view3d(x, y, r_ang=False, perspective=perspective))


def deck_pie_fit():
    """Labels of 3D pies left to find their own place, and outside narrow slices: seen from the top, tilted and without
    perspective, of one and two lines, wide and at 18 pt."""
    narrow, four, pie = [3, 5, 8, 13, 21, 34], [18, 30, 12, 26], sliced
    looks = (("value", labels("Val"), None), ("percent and category", labels("Percent", "CatName"), None),
             ("value, 18 pt", labels("Val", look=text_look(18)), None), ("a long name", labels("CatName"), LONG))
    cases = [(f"four slices, {what}, rotX {x}, no place stated", pie(four, stated, x, names=names)) for x in (90, 30) for what, stated, names in looks]
    cases += [(f"six slices, {what}, rotX {x}, no place stated", pie(narrow, stated, x)) for x in (90, 30) for what, stated, _ in looks[:3]]
    cases += [(f"six slices, value, outEnd, rotX {x} rotY {y}", pie(narrow, labels("Val", pos="outEnd"), x, y)) for x, y in ((90, 0), (30, 0), (30, 40), (60, 0))]
    return cases


def deck_pie_wide():
    """Labels of 3D pies left to find their own place on slices of half the disc and more, on slices too narrow for
    them, and at tilts between."""
    looks = (("value", labels("Val"), None), ("a long name", labels("CatName"), LONG))
    wide = (([50, 50], (0, 40)), ([60, 40], (0, 30)), ([75, 25], (0, 100)), ([90, 10], (0, 200)), ([45, 35, 20], (0,)), ([100], (0,)))
    cases = [(f"slices of {'/'.join(map(str, values))}, {what}, rotX 90 rotY {y}", sliced(values, look, 90, y, names and names[:len(values)]))
             for values, turns in wide for y in turns for what, look, names in looks]
    cases += [(f"slices of 60/40, {what}, rotX 30 rotY 30", sliced([60, 40], look, 30, 30, names and names[:2])) for what, look, names in looks]
    thin = [1, 2, 2, 3, 40, 52]
    cases += [(f"narrow slices, {what}, rotX {x} rotY {y}", sliced(thin, look, x, y))
              for x, y in ((90, 0), (90, 45), (90, 90), (90, 200), (30, 45))
              for what, look in (("value", labels("Val")), ("percent and category", labels("Percent", "CatName")), ("value, 18 pt", labels("Val", look=text_look(18))))]
    cases += [(f"four slices, {what}, rotX {x}", sliced([18, 30, 12, 26], look, x, names=names)) for x in (15, 60) for what, look, names in looks]
    return cases


def stated(plot, tag, **settings):
    """`plot` with the axis `tag` (`catAx`, `valAx`, `serAx`) stating `settings`, each an element of the
    axis already there whose `val` changes."""
    start = plot.index(f"<c:{tag}>")
    end = plot.index(f"</c:{tag}>", start)
    axis = plot[start:end]
    for name, value in settings.items():
        at = axis.index(f'<c:{name} val="') + len(f'<c:{name} val="')
        axis = axis[:at] + str(value) + axis[axis.index('"', at):]
    return plot[:start] + axis + plot[end:]


def within(plot, tag, before, added):
    """`plot` with `added` in the axis `tag` before its element `before`."""
    at = plot.index(f"<c:{before}", plot.index(f"<c:{tag}>"))
    return plot[:at] + added + plot[at:]


def grid(tag, colour):
    return f"<c:{tag}>{sp(None, colour)}</c:{tag}>"


LEVELS = ('<c:multiLvlStrRef><c:f>Sheet1!$A$2:$B$5</c:f><c:multiLvlStrCache><c:ptCount val="4"/><c:lvl>'
          + "".join(f'<c:pt idx="{i}"><c:v>{name}</c:v></c:pt>' for i, name in enumerate(CATEGORIES))
          + '</c:lvl><c:lvl><c:pt idx="0"><c:v>First half</c:v></c:pt><c:pt idx="2"><c:v>Second half</c:v></c:pt></c:lvl>'
          '</c:multiLvlStrCache></c:multiLvlStrRef>')


def levelled(plot):
    """`plot` with its categories under two halves."""
    return plot.replace(str_ref(CATEGORIES), LEVELS)


def dated(plot):
    """`plot` over a date axis of four months, its points in the first, second and fourth of them."""
    dates = num_ref([45292, 45323, 45383], "Sheet1!$A$2:$A$4", "mmm yyyy")
    plot = plot.replace(str_ref(CATEGORIES), dates)
    start, end = plot.index("<c:catAx>"), plot.index("</c:catAx>") + len("</c:catAx>")
    axis = ('<c:dateAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>'
            '<c:numFmt formatCode="mmm yyyy" sourceLinked="0"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/>'
            f'<c:tickLblPos val="nextTo"/>{sp(None, "808080")}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/>'
            '<c:lblOffset val="100"/><c:baseTimeUnit val="months"/></c:dateAx>')
    return plot[:start] + axis + plot[end:]


def deck_axes():
    """The axes of a 3D chart under each setting: turned over, crossed elsewhere, their names low, high
    or none, deleted, gridlines of every axis, minor marks, negative and logarithmic values, units,
    skipped and turned names, levels, a data table and a plot placed by hand."""
    rows, columns = bar_plot(grouping="standard"), bar_plot()
    views = (("rAngAx 1", view3d()), ("rotX 20 rotY 30", turned(20, 30)), ("rotX 20 rotY 210", turned(20, 210)))
    cases = []
    for tag, name in (("catAx", "category"), ("valAx", "value"), ("serAx", "series")):
        cases += [(f"{name} axis turned over, {v}", space(stated(rows, tag, orientation="maxMin"), view)) for v, view in views]
    cases += [("every axis turned over, rotX 20 rotY 30",
               space(stated(stated(stated(rows, "catAx", orientation="maxMin"), "valAx", orientation="maxMin"), "serAx", orientation="maxMin"), turned(20, 30)))]
    for tag, name in (("catAx", "category"), ("valAx", "value"), ("serAx", "series")):
        cases += [(f"{name} axis crosses max, {v}", space(stated(rows, tag, crosses="max"), view)) for v, view in views[:2]]
    crossed = rows.replace('<c:crosses val="autoZero"/>', '<c:crossesAt val="20"/>', 1)
    cases += [(f"category axis crosses at 20, {v}", space(crossed, view)) for v, view in views[:2]]
    for place in ("low", "high", "none"):
        cases += [(f"names {place}, {v}", space(rows.replace('tickLblPos val="nextTo"', f'tickLblPos val="{place}"'), view)) for v, view in views]
    for tag, name in (("catAx", "category"), ("valAx", "value"), ("serAx", "series")):
        cases += [(f"{name} axis deleted, {v}", space(stated(rows, tag, delete=1), view)) for v, view in views[:2]]
    lined = within(within(within(rows, "catAx", "majorTickMark", grid("majorGridlines", "FF0000") + grid("minorGridlines", "00C0C0")),
                          "serAx", "majorTickMark", grid("majorGridlines", "0000FF") + grid("minorGridlines", "C0C000")),
                   "valAx", "numFmt", grid("minorGridlines", "00FF00"))
    cases += [(f"gridlines of every axis, {v}", space(lined, view)) for v, view in views]
    cases.append(("gridlines of every axis, rotX -20 rotY 30", space(lined, turned(-20, 30))))
    marked = rows.replace('minorTickMark val="none"', 'minorTickMark val="out"')
    cases += [(f"minor marks out, {v}", space(marked, view)) for v, view in views[:2]]
    cases.append(("minor marks cross, major in, rotX 20 rotY 30",
                  space(rows.replace('minorTickMark val="none"', 'minorTickMark val="cross"').replace('majorTickMark val="out"', 'majorTickMark val="in"'), turned(20, 30))))
    negative = rows.replace("<c:v>30</c:v>", "<c:v>-30</c:v>").replace("<c:v>14</c:v>", "<c:v>-14</c:v>").replace('<c:min val="0"/>', '<c:min val="-40"/>')
    cases += [(f"values from -40, {v}", space(negative, view)) for v, view in views]
    cases += [(f"values from -40, names low, {v}", space(stated(negative, "catAx", tickLblPos="low"), view)) for v, view in views[:2]]
    log = columns.replace('<c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/>', '<c:logBase val="10"/><c:orientation val="minMax"/><c:max val="100"/><c:min val="1"/>')
    cases.append(("logarithmic values, rAngAx 1", space(log.replace('<c:majorUnit val="10"/>', ""), view3d())))
    units = '<c:dispUnits><c:builtInUnit val="thousands"/><c:dispUnitsLbl/></c:dispUnits>'
    large = columns.replace('<c:max val="40"/>', '<c:max val="40000"/>').replace('<c:majorUnit val="10"/>', f'<c:majorUnit val="10000"/>{units}')
    cases += [(f"units shown, {v}", space(large, view)) for v, view in views]
    cases += [("every second name, rotX 20 rotY 30", space(within(columns, "catAx", "noMultiLvlLbl", '<c:tickLblSkip val="2"/><c:tickMarkSkip val="2"/>'), turned(20, 30)))]
    for angle in (-45, 90):
        look = text_look(10).replace("<a:bodyPr/>", f'<a:bodyPr rot="{angle * 60000}" vert="horz"/>')
        cases += [(f"category names turned {angle}, {v}", space(within(columns, "catAx", "crossAx", look), view)) for v, view in views[:2]]
    cases += [(f"long names, {v}", space(named_plot(columns, [name + " of the year" for name in LONG]), view)) for v, view in views[:1]]
    table = '<c:dTable><c:showHorzBorder val="1"/><c:showVertBorder val="1"/><c:showOutline val="1"/><c:showKeys val="1"/></c:dTable>'
    cases += [(f"data table, {v}", space(columns + table, view)) for v, view in views]
    for target in ("inner", "outer"):
        placed = ('<c:layout><c:manualLayout>' + (f'<c:layoutTarget val="{target}"/>' if target == "inner" else "")
                  + '<c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0.2"/><c:y val="0.1"/><c:w val="0.6"/><c:h val="0.6"/></c:manualLayout></c:layout>')
        cases += [(f"plot placed, {target}, {v}", space(rows, view).replace(b"<c:layout/>", placed.encode(), 1)) for v, view in views[:2]]
    cases += [("surface, value axis turned over", space(stated(surface_plot(bands=True), "valAx", orientation="maxMin"), turned(30, 30))),
              ("lines, category axis turned over", space(stated(line3d() + cat_ax() + val_ax() + ser_ax(), "catAx", orientation="maxMin"), turned(20, 30))),
              ("areas, series axis turned over", space(stated(area3d() + cat_ax() + val_ax() + ser_ax(), "serAx", orientation="maxMin"), turned(20, 30))),
              ("bars, both axes turned over", space(stated(stated(bar_plot(direction="bar"), "catAx", orientation="maxMin"), "valAx", orientation="maxMin"), view3d()))]
    cases += [(f"two levels of categories, {v}", space(levelled(columns), view)) for v, view in views]
    cases += [("two levels of categories, bars, rAngAx 1", space(levelled(bar_plot(direction="bar")), view3d()))]
    cases += [(f"date axis, {v}", space(dated(columns), view)) for v, view in views[:2]]
    across, rows_across = bar_plot(direction="bar"), bar_plot(direction="bar", grouping="standard")
    for height in (50, 200):
        cases += [(f"bars, hPercent {height}, rAngAx {int(r)}", space(across, view3d(20, 30, r_ang=r, perspective=0, height=height))) for r in (True, False)]
    cases += [(f"bars in rows, rAngAx {int(r)}", space(rows_across, view3d(20, 30, r_ang=r, perspective=0))) for r in (True, False)]
    cases += [(f"surface, rotX {x} rotY {y}", space(surface_plot(), turned(x, y))) for x, y in ((90, 0), (90, 20), (89, 0))]
    contour = surface_plot("surfaceChart")
    cases += [(f"contour, {v}", space(contour, view)) for v, view in
              (("no view", ""), views[0], views[1], ("rotX 90 rotY 20", turned(90, 20)), ("rotX 90 rotY 90", turned(90, 90)),
               ("rotX 90 rotY 0, perspective 30", turned(90, 0, 30)), ("rotX 90 rotY 0, hPercent 50", view3d(90, 0, r_ang=False, perspective=0, height=50)))]
    cases.append(("rows, rotX 90 rotY 0, hPercent 50", space(rows, view3d(90, 0, r_ang=False, perspective=0, height=50))))
    return cases


def crossing_at(plot, tag, value):
    """`plot` with the axis `tag` crossing its own at `value`."""
    start = plot.index(f"<c:{tag}>")
    stated_at = '<c:crosses val="autoZero"/>'
    at = plot.index(stated_at, start)
    return plot[:at] + f'<c:crossesAt val="{value}"/>' + plot[at + len(stated_at):]


def deck_crossed():
    """3D axes that cross inside the box and that stand on its top, seen from every side: where each
    stands, what is outlined, and the room their names and titles take over, beside and under it."""
    rows, columns, across = bar_plot(grouping="standard"), bar_plot(), bar_plot(direction="bar")
    square, turned_box, behind, below = (("rAngAx 1", view3d()), ("rotX 20 rotY 30", turned(20, 30)), ("rotX 20 rotY 210", turned(20, 210)),
                                         ("rotX -20 rotY 30", turned(-20, 30)))
    upside = stated(rows, "valAx", orientation="maxMin")
    cases = [(f"value axis crosses at the third category, {v}", space(crossing_at(rows, "valAx", 3), view)) for v, view in (square, turned_box, behind)]
    cases += [("value axis crosses at the third category, turned over, rotX 20 rotY 30",
               space(stated(crossing_at(rows, "valAx", 3), "catAx", orientation="maxMin"), turned_box[1]))]
    cases += [(f"series axis crosses at 20, {v}", space(crossing_at(rows, "serAx", 20), view)) for v, view in (square, turned_box)]
    cases += [("categories and series cross at 20, rotX 20 rotY 30", space(crossing_at(crossing_at(rows, "catAx", 20), "serAx", 20), turned_box[1]))]
    cases += [(f"bars, category axis crosses at 20, {v}", space(crossing_at(across, "catAx", 20), view)) for v, view in (square, turned_box)]
    cases += [(f"bars, category axis crosses max, {v}", space(stated(across, "catAx", crosses="max"), view)) for v, view in (square, turned_box)]
    cases += [(f"bars, value axis crosses max, {v}", space(stated(across, "valAx", crosses="max"), view)) for v, view in (square, turned_box)]
    cases += [("bars, value axis crosses at the third category, rAngAx 1", space(crossing_at(across, "valAx", 3), square[1]))]
    cases += [(f"value axis turned over, {v}", space(upside, view)) for v, view in (below, ("rotX 20 rotY 110", turned(20, 110)), ("rotX 20 rotY 300", turned(20, 300)))]
    cases += [("category axis crosses max, rotX -20 rotY 30", space(stated(rows, "catAx", crosses="max"), below[1])),
              ("category axis crosses at 20, rotX -20 rotY 30", space(crossing_at(rows, "catAx", 20), below[1]))]
    cases += [(f"value axis turned over, names {place}, {v}", space(upside.replace('tickLblPos val="nextTo"', f'tickLblPos val="{place}"'), view))
              for place in ("low", "high") for v, view in (square, turned_box)]
    cases += [(f"category axis turned over, names {place}, rotX 20 rotY 30",
               space(stated(rows, "catAx", orientation="maxMin").replace('tickLblPos val="nextTo"', f'tickLblPos val="{place}"'), turned_box[1])) for place in ("low", "high")]
    cases += [(f"value axis turned over, titles, {v}", space(titled(upside), view)) for v, view in (square, turned_box)]
    cases += [(f"category axis turned over, titles, {v}", space(titled(stated(rows, "catAx", orientation="maxMin")), view)) for v, view in (square, turned_box)]
    large = text_look(18)
    cases += [(f"value axis turned over, 18 pt, {v}", space(within(within(within(upside, "catAx", "crossAx", large), "valAx", "crossAx", large), "serAx", "crossAx", large), view))
              for v, view in (square, turned_box)]
    cases += [(f"clustered columns, value axis turned over, {v}", space(stated(columns, "valAx", orientation="maxMin"), view)) for v, view in (square, turned_box)]
    walls = "".join(surface(tag, "E0E0E0", "FF8000", 10) for tag in ("floor", "sideWall", "backWall"))
    cases += [(f"value axis turned over, walls 10 thick, {v}", space(upside, view, walls)) for v, view in (square, turned_box)]
    cases += [("category axis turned over, walls 10 thick, rAngAx 1", space(stated(rows, "catAx", orientation="maxMin"), square[1], walls))]
    cases += [("areas, value axis turned over, rotX 20 rotY 30", space(stated(area3d() + cat_ax() + val_ax() + ser_ax(), "valAx", orientation="maxMin"), turned_box[1])),
              ("lines, value axis turned over, midCat, rotX 20 rotY 30",
               space(stated(line3d() + cat_ax() + val_ax() + ser_ax(), "valAx", orientation="maxMin", crossBetween="midCat"), turned_box[1])),
              ("surface, category and series axes turned over, rotX 30 rotY 30",
               space(stated(stated(surface_plot(bands=True), "catAx", orientation="maxMin"), "serAx", orientation="maxMin"), turned(30, 30)))]
    return cases
