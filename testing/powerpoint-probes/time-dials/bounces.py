"""Writes the deck of behaviours that bounce at their end (`p14:bounceEnd`, README.md 「Bounces」): turns
of 100 degrees whose bounce takes other shares of their length, over other lengths and with an
acceleration, and a path, a change of place and a growth that bounce; or, with `spring`, turns of 1000
degrees over every twentieth share, over other lengths and by other angles, from which the spring of
the bounce is told; or, with `courses`, paths that turn, slant and curve, changes with a value on
their way and growths of other widths than heights, which tell what a bounce goes on along.

Usage: python3 -I bounces.py <out.pptx> [spring|courses]
"""

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, C, D, E, F, G, Case, Tree, box, shape_target, solid, write  # noqa: E402

TURN, MS = 100, 6000
# Squares on a row of their own, whose middles are followed.
FIRST, SECOND, THIRD = 40, 41, 42
ROWS = {FIRST: 230, SECOND: 300, THIRD: 370}


def bouncing(behaviour, share):
    """`behaviour` with its bounce over the last `share` percent of its length."""
    return re.sub(r"^<p:(\w+)", rf'<p:\1 p14:bounceEnd="{share * 1000}"', behaviour, count=1)


def turned(tree, spid, share, ms=MS, attrs="", angle=TURN, **rest):
    preset = f' p14:presetBounceEnd="{share * 1000}"' if share else ""
    turn = tree.turn(spid, angle, ms, attrs)
    return tree.effect(bouncing(turn, share) if share else turn, attrs=preset, **rest)


def alone(tree, *effects):
    return tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)]))


def moved(tree, spid, share, path="M 0 0 L 0.625 0 E"):
    """A path, of 600 pt to the right unless `path` says otherwise, in slide widths."""
    path = (
        f'<p:animMotion origin="layout" path="{path}" pathEditMode="relative" ptsTypes=""><p:cBhvr>'
        f'<p:cTn id="{tree.id()}" dur="{MS}" fill="hold"/>{shape_target(spid)}<p:attrNameLst><p:attrName>ppt_x</p:attrName>'
        "<p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"
    )
    return tree.effect(bouncing(path, share), attrs=f' p14:presetBounceEnd="{share * 1000}"', preset=(63, "path", 0))


def placed(tree, spid, share, keys=((0, 0), (100, 0.625))):
    """The same move as a change of `ppt_x` between two values, or through the `(percent, by)` of `keys`."""
    values = "".join(
        f'<p:tav tm="{at * 1000}"><p:val><p:strVal val="#ppt_x{f"+{by}" if by else ""}"/></p:val></p:tav>' for at, by in keys
    )
    values = f"<p:tavLst>{values}</p:tavLst>"
    change = (
        f'<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="{tree.id()}" dur="{MS}" fill="hold"/>'
        f"{shape_target(spid)}<p:attrNameLst><p:attrName>ppt_x</p:attrName></p:attrNameLst></p:cBhvr>{values}</p:anim>"
    )
    return tree.effect(bouncing(change, share), attrs=f' p14:presetBounceEnd="{share * 1000}"', preset=(63, "path", 0))


def grown(tree, spid, share, by=(300, 300)):
    """A growth to three times the size, or to the percentages `by` of the width and the height."""
    growth = (
        f'<p:animScale><p:cBhvr><p:cTn id="{tree.id()}" dur="{MS}" fill="hold"/>{shape_target(spid)}</p:cBhvr>'
        f'<p:by x="{by[0] * 1000}" y="{by[1] * 1000}"/></p:animScale>'
    )
    return tree.effect(bouncing(growth, share), attrs=f' p14:presetBounceEnd="{share * 1000}"', preset=(6, "emph", 0))


def squares(name, make, shares):
    tree = Tree()
    effects = [make(tree, spid, share) for spid, share in shares.items()]
    shapes = "".join(box(spid, f"square {spid}", (40, ROWS[spid], 50, 50), solid("101010")) for spid in shares)
    marks = {f"{spid}": (0, ROWS[spid] - 5, 960, 60) for spid in shares}
    return Case(name, alone(tree, *effects), dials=(), shapes=shapes, marks=marks)


def cases():
    every = (A, B, C, D, E, F, G)
    out = []
    for name, shares in (("shares", (0, 10, 20, 30, 40, 50, 60)), ("large", (5, 15, 70, 80, 90, 99, 100))):
        tree = Tree()
        out.append(Case(name, alone(tree, *(turned(tree, d, s) for d, s in zip(every, shares))), dials=every))
    tree = Tree()
    lengths = [turned(tree, d, 40, ms) for d, ms in zip((A, B, C, D), (500, 1000, 2000, 4000))]
    lengths += [turned(tree, d, 40, MS, a) for d, a in ((E, ' accel="50000"'), (F, ' decel="30000"'), (G, ' accel="100000"'))]
    out.append(Case("lengths", alone(tree, *lengths), dials=every))
    tree = Tree()
    again = [
        turned(tree, A, 40, 2000, ' repeatCount="2000"'), turned(tree, B, 40, 3000, ' autoRev="1"'),
        turned(tree, C, 40, 3000, ' spd="50000"'),
    ]
    out.append(Case("again", alone(tree, *again), dials=(A, B, C)))
    out.append(squares("path", moved, {FIRST: 20, SECOND: 50, THIRD: 80}))
    out.append(squares("place", placed, {FIRST: 20, SECOND: 50, THIRD: 80}))
    out.append(squares("growth", grown, {SECOND: 50}))
    return out


def spring():
    every = (A, B, C, D, E, F, G)
    out = []
    for name, shares in (
        ("spring-low", (5, 10, 15, 20, 25, 30, 35)), ("spring-middle", (40, 45, 50, 55, 60, 65, 70)),
        ("spring-high", (75, 80, 85, 90, 95, 99, 100)), ("spring-short", (1, 2, 3, 4, 6, 8, 12)),
    ):
        tree = Tree()
        out.append(Case(name, alone(tree, *(turned(tree, d, s, angle=1000) for d, s in zip(every, shares))), dials=every))
    tree = Tree()
    lengths = (3000, 3500, 4000, 4500, 5000, 5500, 6500)
    out.append(Case("spring-lengths", alone(tree, *(turned(tree, d, 50, ms, angle=1000) for d, ms in zip(every, lengths))), dials=every))
    tree = Tree()
    angles = (10, 30, 100, 300, 3000, 10000, 30000)
    out.append(Case("spring-angles", alone(tree, *(turned(tree, d, 50, angle=a) for d, a in zip(every, angles))), dials=every))
    return out


def courses():
    """Squares of their own colours, each followed over the whole slide."""
    colours = ("C00000", "0000C0", "101010")

    def slide(name, make, *asked):
        tree = Tree()
        effects = [make(tree, spid, 50, how) for spid, (_, _, how) in zip(ROWS, asked)]
        shapes = "".join(
            box(spid, f"square {spid}", (x, y, 50, 50), solid(colour))
            for spid, (x, y, _), colour in zip(ROWS, asked, colours)
        )
        marks = {f"{spid}": (0, 0, 960, 540) for spid, _ in zip(ROWS, asked)}
        return Case(name, alone(tree, *effects), dials=(), shapes=shapes, marks=marks)

    return [
        # Nine tenths to the right and a tenth down; a slant whose two sides differ; the same course back.
        slide(
            "bent", moved, (40, 60, "M 0 0 L 0.45 0 L 0.45 0.08 E"), (40, 250, "M 0 0 L 0.5 0.1 E"),
            (700, 420, "M 0 0 L -0.5 0 L -0.45 0 E"),
        ),
        slide("curved", moved, (40, 100, "M 0 0 C 0.2 0 0.4 0.1 0.4 0.4 E"), (500, 100, "M 0 0 C 0.4 0 0.4 0.4 0 0.4 Z E")),
        slide(
            "through", placed, (40, 100, ((0, 0), (80, 0.6), (100, 0.625))), (40, 230, ((0, 0), (20, 0.1), (100, 0.625))),
            (40, 360, ((0, 0), (50, 0.625), (100, 0.625))),
        ),
        slide("widths", grown, (100, 100, (300, 150)), (300, 300, (100, 400)), (600, 100, (20, 20))),
    ]


if __name__ == "__main__":
    asked = sys.argv[2:]
    write(spring() if "spring" in asked else courses() if "courses" in asked else cases(), sys.argv[1])
