"""The chart parts of the chart-3d probe whose labels would lie over one another: flat pies, 3D pies and
doughnuts with slices too narrow for their labels, turned to stand at every side. Each builder returns a
list of `(description, chart part bytes)`.
"""

from chart_parts import num_ref, space, sp, str_ref, view3d
from labelled_parts import labels
from turned_parts import LONG, text_look

COLOURS = ["E04040", "4060E0", "40A040", "E0A040", "8060C0", "40A0A0", "C06080", "6080A0"]


def round_plot(kind, values, stated, turn=0, tilt=None, names=None):
    """A pie, a 3D pie (`tilt`ed) or a doughnut of `values` turned by `turn`, its labels as `stated`."""
    names = names or [f"N{i + 1}" for i in range(len(values))]
    points = "".join(f'<c:dPt><c:idx val="{i}"/><c:bubble3D val="0"/>{sp(c)}</c:dPt>' for i, c in enumerate(COLOURS[:len(values)]))
    last = len(values) + 1
    series = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{points}{stated}<c:cat>{str_ref(names, f"Sheet1!$A$2:$A${last}")}</c:cat>'
              f'<c:val>{num_ref(values, f"Sheet1!$B$2:$B${last}")}</c:val></c:ser>')
    end = {"pie": f'<c:firstSliceAng val="{turn}"/>', "pie3D": "",
           "doughnut": f'<c:firstSliceAng val="{turn}"/><c:holeSize val="50"/>'}[kind]
    view = view3d(tilt, turn, r_ang=False, perspective=0) if kind == "pie3D" else ""
    return space(f'<c:{kind}Chart><c:varyColors val="1"/>{series}{end}</c:{kind}Chart>', view)


def deck_crowded():
    """Two narrow slices beside one another at each side of a flat pie, then more of them, wider ones and other labels;
    the same on 3D pies and doughnuts, at `outEnd` and with leader lines."""
    two, thin = [2, 2, 46, 50], [1, 2, 2, 3, 40, 52]
    both, value, name = labels("Percent", "CatName"), labels("Val"), labels("CatName")
    eighths, quarters = range(0, 360, 45), (0, 60, 150, 240)
    lines = labels("Percent", "CatName", leaders=True)
    outside = labels("Percent", "CatName", pos="outEnd")
    cases = [(f"pie 2/2, percent and category, turned {t}", round_plot("pie", two, both, t)) for t in eighths]
    cases += [(f"pie 2/2, a long name, turned {t}", round_plot("pie", two, name, t, names=LONG)) for t in eighths]
    cases += [(f"pie 2/2, value, turned {t}", round_plot("pie", two, value, t)) for t in quarters]
    cases += [(f"pie 2/2, value, 18 pt, turned {t}", round_plot("pie", two, labels("Val", look=text_look(18)), t)) for t in quarters]
    cases += [(f"pie 2/2, percent and category, outEnd, turned {t}", round_plot("pie", two, outside, t)) for t in quarters]
    cases += [(f"pie 2/2, percent and category, leader lines, turned {t}", round_plot("pie", two, lines, t)) for t in quarters]
    cases += [(f"pie {'/'.join(map(str, v))}, percent and category, turned {t}", round_plot("pie", v, both, t))
              for v in ([1, 1, 48, 50], [3, 3, 44, 50], [4, 4, 42, 50], [2, 2, 2, 44, 50]) for t in (0, 60)]
    cases += [(f"pie narrow, percent and category, turned {t}", round_plot("pie", thin, both, t)) for t in quarters]
    cases += [(f"pie narrow, percent and category, outEnd, turned {t}", round_plot("pie", thin, outside, t)) for t in quarters[:2]]
    cases += [(f"pie narrow, percent and category, leader lines, turned {t}", round_plot("pie", thin, lines, t)) for t in quarters[:2]]
    cases += [(f"pie {'/'.join(map(str, v))}, {what}, turned {t}", round_plot("pie", v, stated, t, names=names and names[:len(v)]))
              for v, t in (([18, 30, 12, 26], 0), ([75, 25], 0), ([60, 40], 30), ([90, 10], 200))
              for what, stated, names in (("percent and category", both, None), ("a long name", name, LONG))]
    cases += [(f"3D pie 2/2, percent and category, rotX {x} rotY {t}", round_plot("pie3D", two, both, t, x)) for x in (90, 30) for t in quarters]
    cases += [(f"3D pie narrow, percent and category, {what}, rotX {x} rotY 60", round_plot("pie3D", thin, stated, 60, x))
              for x in (90, 30) for what, stated in (("outEnd", outside), ("leader lines", lines))]
    cases += [(f"doughnut {'/'.join(map(str, v))}, percent and category{what}, turned {t}", round_plot("doughnut", v, stated, t))
              for v in (two, thin) for what, stated in (("", both), (", leader lines", lines)) for t in (0, 60)]
    return cases


def without(*points):
    """`c:dLbl`s that take the labels of `points` away."""
    return "".join(f'<c:dLbl><c:idx val="{i}"/><c:delete val="1"/></c:dLbl>' for i in points)


def deck_outside():
    """One label alone outside a narrow slice at every side of a flat pie and of a 3D pie seen from above, then two and three
    beside one another; the labels of the other slices are deleted."""
    lone, one = [1, 99], without(1)
    both, name = labels("Percent", "CatName", one=one), labels("CatName", one=one)
    value, large = labels("Val", one=one), labels("Val", look=text_look(18), one=one)
    fine, coarse = range(0, 91, 6), range(0, 91, 15)
    cases = [(f"lone 1/99, percent and category, turned {t}", round_plot("pie", lone, both, t)) for t in (*fine, *range(120, 360, 30))]
    cases += [(f"lone 1/99, a long name, turned {t}", round_plot("pie", lone, name, t, names=LONG[:2])) for t in (*fine, *range(135, 360, 45))]
    cases += [(f"lone 1/99, value, turned {t}", round_plot("pie", lone, value, t)) for t in coarse]
    cases += [(f"lone 1/99, value, 18 pt, turned {t}", round_plot("pie", lone, large, t)) for t in coarse]
    cases += [(f"lone 5/95, a long name, turned {t}", round_plot("pie", [5, 95], name, t, names=LONG[:2])) for t in (0, 20, 40, 60)]
    cases += [(f"3D lone 1/99, {what}, rotX 90 rotY {t}", round_plot("pie3D", lone, stated, t, 90, names=names))
              for what, stated, names in (("percent and category", both, None), ("a long name", name, LONG[:2])) for t in coarse]
    for v in ([1, 1, 98], [2, 2, 96], [3, 3, 94], [1, 1, 1, 97]):
        gone = without(len(v) - 1)
        cases += [(f"some {'/'.join(map(str, v))}, {what}, turned {t}",
                   round_plot("pie", v, labels(*shown, one=gone), t, names=names and names[:len(v)]))
                  for what, shown, names in (("percent and category", ("Percent", "CatName"), None), ("a long name", ("CatName",), LONG))
                  for t in (0, 30, 60, 90)]
    return cases
