"""Writes the deck of two behaviours on one property (README.md 「Two on one property」): one after the
other, the first held, and both at once. Each states where it starts, where it ends or how far it goes,
so the deck tells which of them builds on the other, which replaces it and where one that states no
start sets out from. Its first slide turns dials that stand turned by 30 degrees through values given in
each way there is, to tell whether a value counts from the shape's own turn.

`--places` writes the deck of paths that follow or meet a path, a place or a size instead, and of the
turns and stretches whose second behaviour starts in the middle of the first.

Usage: python3 -I pairs.py <out.pptx> [--places]
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import targets  # noqa: E402
from dials import A, B, C, D, E, F, G, Case, Tree, box, solid, write  # noqa: E402

DIALS = (A, B, C, D, E, F, G)
# How long each behaviour runs; the second of a pair starts when the first ends, or with it.
HALF = 2000
ROTATED = "style.rotation"


def degrees(values):
    return "".join(f' {name}="{round(v * 60000)}"' for name, v in values)


def spin(**values):
    """A `p:animRot` of these degrees (`start`, `to`, `by`)."""
    return lambda tree, spid: targets.turned(tree, spid, degrees(named(values)))


def set_out(name, **values):
    """A `p:anim` of the property `name`."""
    return lambda tree, spid: targets.animated(tree, spid, name, "".join(f' {n}="{v}"' for n, v in named(values)))


def stretch(**values):
    """A `p:animScale` of these percentages."""
    return lambda tree, spid: targets.scaled(tree, spid, sorted(((n, v * 1000) for n, v in named(values)), key=lambda p: ("by", "from", "to").index(p[0])))


def path(**values):
    """A `p:animMotion` of these shares of the slide's width."""

    def made(tree, spid):
        points = "".join(f'<p:{n} x="{v * 1000}" y="0"/>' for n, v in named(values))
        return (
            f'<p:animMotion origin="layout"><p:cBhvr><p:cTn id="{tree.id()}" dur="{targets.LENGTH}" fill="hold"/>{targets.shape_target(spid)}'
            f"<p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr>{points}</p:animMotion>"
        )

    return made


def named(values):
    """`values` by the names of their attributes, `start` standing for `from`."""
    return [("from" if name == "start" else name, value) for name, value in values.items()]


def timed(text):
    return text.replace(f'dur="{targets.LENGTH}"', f'dur="{HALF}"')


def pairs(tree, spids, rows, after):
    """An effect for each behaviour of `rows`, the second of a pair `after` ms behind the first."""
    effects = []
    for spid, (first, second) in zip(spids, rows):
        effects += [tree.effect(timed(first(tree, spid))), tree.effect(timed(second(tree, spid)), begin=str(after))]
    return tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)]))


TURNS = (
    (spin(by=60), spin(to=90)),
    (spin(to=60), spin(to=90)),
    (spin(to=60), spin(by=30)),
    (spin(by=60), spin(start=10, to=40)),
    (spin(to=60), spin(start=10, by=30)),
    (set_out(ROTATED, start=0, to=60), spin(to=90)),
    (spin(by=60), set_out(ROTATED, to=90)),
)
MORE_TURNS = (
    (set_out(ROTATED, start=0, to=60), set_out(ROTATED, to=90)),
    (set_out(ROTATED, start=0, to=60), set_out(ROTATED, by=30)),
    (set_out(ROTATED, start=0, to=60), set_out(ROTATED, start=10, to=40)),
    (set_out(ROTATED, by=60), set_out(ROTATED, to=90)),
    (set_out(ROTATED, start=0, to=60), spin(by=30)),
    (set_out(ROTATED, start=0, to=60), spin(start=10, to=40)),
    (spin(start=20, to=60), set_out(ROTATED, start=10, to=40)),
)
STRETCHES = (
    (stretch(by=50), stretch(to=100)),
    (stretch(to=50), stretch(to=100)),
    (stretch(to=50), stretch(by=150)),
    (stretch(by=50), stretch(start=80, to=100)),
    (stretch(to=50), stretch(start=80, by=125)),
    (stretch(start=80, to=50), stretch(to=70)),
    (stretch(start=80, to=50), stretch(start=100, to=70)),
)
MOVES = (
    (set_out("ppt_x", to=0.4), set_out("ppt_x", to=0.6)),
    (set_out("ppt_x", to=0.4), set_out("ppt_x", by=0.2)),
    (path(by=30), set_out("ppt_x", to=0.6)),
    (set_out("ppt_x", to=0.4), path(by=20)),
    (path(to=30), path(to=40)),
    (path(start=10, to=30), path(start=20, by=20)),
)
BOXES = {40 + i: (40, 15 + 70 * i) for i in range(len(MOVES))}


def through(name, *values):
    """A `p:anim` of the property `name` from the first of `values` to the second, as key times."""

    def made(tree, spid):
        points = "".join(f'<p:tav tm="{at}"><p:val><p:strVal val="{v}"/></p:val></p:tav>' for at, v in zip((0, 100000), values))
        return (
            f'<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{tree.id()}" dur="{targets.LENGTH}" fill="hold"/>'
            f"{targets.shape_target(spid)}{targets.attr_names(name)}</p:cBhvr><p:tavLst>{points}</p:tavLst></p:anim>"
        )

    return made


def put(name, value):
    """A `p:set` of the property `name`, held."""
    return lambda tree, spid: (
        f'<p:set><p:cBhvr><p:cTn id="{tree.id()}" dur="1" fill="hold"/>{targets.shape_target(spid)}{targets.attr_names(name)}</p:cBhvr>'
        f'<p:to><p:strVal val="{value}"/></p:to></p:set>'
    )


VALUES = (
    through(ROTATED, 0, 90), through(ROTATED, 90, 0), through(ROTATED, "#ppt_r", "#ppt_r+60"), set_out("ppt_r", to=90),
    set_out("r", to=90), put(ROTATED, 90), through("ppt_r", "#ppt_r", "#ppt_r+60"),
)


def turned():
    tree = Tree()
    effects = [tree.effect(made(tree, spid)) for spid, made in zip(DIALS, VALUES)]
    timing = tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)]))
    return Case("turned-values", timing, dials=DIALS, turned=dict.fromkeys(DIALS, 30))


def along(path):
    """A `p:animMotion` along `path`."""
    return lambda tree, spid: targets.moved(tree, spid).replace('path="M 0 0 L 0.0 0.1 E"', f'path="{path}"')


PLACES = (
    (along("M 0 0 L 0.3 0 E"), along("M 0 0 L 0.2 0 E")),
    (along("M 0 0 L 0.3 0 E"), along("M 0.3 0 L 0.5 0 E")),
    (along("M 0.1 0 L 0.3 0 E"), along("M 0 0 L 0.2 0 E")),
    (set_out("ppt_x", by=0.2), along("M 0 0 L 0.2 0 E")),
    (along("M 0 0 L 0.3 0 E"), set_out("ppt_x", by=0.2)),
    (set_out("ppt_x", by=0.2), set_out("ppt_x", to=0.5)),
    (path(by=10, start=10), path(by=20)),
    (along("M 0 0 L 0.3 0 E"), through("ppt_x", "#ppt_x", "#ppt_x+0.1")),
    (along("M 0 0 L 0.3 0 E"), through("ppt_x", "ppt_x", "ppt_x+0.2")),
)
SIZES = (
    (set_out("ppt_w", to=0.1), set_out("ppt_w", to=0.2)),
    (set_out("ppt_w", by=0.1), set_out("ppt_w", to=0.3)),
    (set_out("ppt_w", by=0.1), set_out("ppt_w", by=0.1)),
    (set_out("ppt_w", start=0.05, to=0.1), set_out("ppt_w", by=0.1)),
    (stretch(by=200), set_out("ppt_w", to=0.1)),
    (set_out("style.opacity", to=0.2), set_out("style.opacity", to=0.6)),
    (set_out("style.opacity", by=-0.5), set_out("style.opacity", to=0.8)),
    (set_out("style.opacity", by=-0.5), set_out("style.opacity", by=0.2)),
    (set_out("style.opacity", start=1, to=0.5), set_out("style.opacity", by=0.3)),
)
# The upper rows end left of the clock, the others above the buttons.
ROWS = {40 + i: (40, 10 + 45 * i + (20 if i > 3 else 0)) for i in range(len(PLACES))}


def placed(name, rows, after, **more):
    """The boxes, played by `rows` with the second of each `after` ms behind the first, or by the timing
    `after` itself."""
    return Case(
        name, pairs(Tree(), ROWS, rows, after) if rows else after, dials=(),
        shapes="".join(box(spid, f"box {spid}", (x, y, 40, 40), solid("FFFFFF")) for spid, (x, y) in ROWS.items()),
        marks={f"box {spid}": (0, y - 2, 700 if y < 200 else 940, 44) for spid, (_, y) in ROWS.items()}, **more,
    )


def fixed(path):
    """The same path, its points kept on the slide when the shape is moved in the editor."""
    return lambda tree, spid: along(path)(tree, spid).replace('pathEditMode="relative"', 'pathEditMode="fixed"')


def flown_in(tree, spid):
    """An entrance that brings the shape from the left of the slide to its place."""
    shown = put("style.visibility", "visible")(tree, spid)
    return shown + through("ppt_x", "0-#ppt_w/2", "#ppt_x")(tree, spid) + through("ppt_y", "#ppt_y", "#ppt_y")(tree, spid)


# The effects of one shape, a click step each; the shape is left alone between two of them.
CLICKED = (
    (along("M 0 0 L 0.3 0 E"), along("M 0 0 L 0.2 0 E")),
    (fixed("M 0 0 L 0.3 0 E"), fixed("M 0 0 L 0.2 0 E")),
    (along("M 0 0 L 0.3 0 E"), along("M 0.3 0 L 0.5 0 E")),
    (flown_in, along("M 0 0 L 0.2 0 E")),
    (flown_in, along("M 0.05 0 L 0.2 0 E")),
    (along("M 0 0 L 0.3 0 E"), along("M 0 0 L 0.2 0 E"), along("M 0 0 L 0.1 0 E")),
    (along("M 0 0 L 0.3 0 E"), spin(by=0), along("M 0 0 L 0.2 0 E")),
    (along("M 0 0 L 0.3 0 E"), through("ppt_x", "ppt_x", "1+ppt_w/2")),
    (along("M 0 0 L 0.3 0 E"), along("M 0 0 L 0 0.02 E")),
)


def clicked():
    tree = Tree()
    steps = []
    for number in range(3):
        effects = []
        for spid, row in zip(ROWS, CLICKED):
            if number < len(row):
                preset = (0, "path", 0) if row[number] is not flown_in else (2, "entr", 8)
                effects.append(tree.effect(timed(row[number](tree, spid)), preset=preset))
        steps.append(tree.click([tree.group(effects)], auto=number == 0))
    return tree.timing(tree.main(steps))


def places():
    yield placed("paths-clicked", None, clicked(), length=9000)
    for name, after in (("after", HALF), ("over", HALF // 2), ("together", 0)):
        yield placed(f"paths-{name}", PLACES, after)
    yield placed("sizes-after", SIZES, HALF)
    yield placed("sizes-over", SIZES, HALF // 2)
    yield Case("turns-over", pairs(Tree(), DIALS, TURNS, HALF // 2), dials=DIALS)
    yield Case("stretches-over", pairs(Tree(), DIALS, STRETCHES, HALF // 2), dials=DIALS)


def cases():
    yield turned()
    for name, after in (("after", HALF), ("together", 0)):
        for kind, rows in (("turns", TURNS), ("more-turns", MORE_TURNS), ("stretches", STRETCHES)):
            yield Case(f"{kind}-{name}", pairs(Tree(), DIALS, rows, after), dials=DIALS)
        yield Case(
            f"moves-{name}", pairs(Tree(), BOXES, MOVES, after), dials=(),
            shapes="".join(box(spid, f"box {spid}", (x, y, 60, 50), solid("FFFFFF")) for spid, (x, y) in BOXES.items()),
            marks={f"box {spid}": (0, y - 8, 940, 66) for spid, (_, y) in BOXES.items()},
        )


if __name__ == "__main__":
    write(list(places() if "--places" in sys.argv[2:] else cases()), sys.argv[1])
