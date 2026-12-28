"""Writes the decks of attributes on the containers above an effect's behaviour (README.md
「Containers」): repeats, reversal, speed, acceleration, time filters and lengths on the effect (level
5), its group (level 4) and its click step (level 3), alone and on two levels at once. Each dial turns
in a trigger sequence of its own, started 100 ms into the slide; the slides named `main-` repeat a
case in the main sequence.

A dial's effect holds one turn of 100 degrees in 1000 ms that begins 500 ms into the effect, so a
play of any container above it lasts 1500 ms, of which the dial rests the first third.

Usage: python3 -I containers.py <out.pptx> (first|second|third|fourth) [shown]
`first` states each attribute on one level at a time, `second` on two; `third` holds the click steps
of the main sequence, and a filter that takes its effect back over behaviours of other kinds; `fourth`
what a behaviour shows before its start and once it is played back to it. `shown` writes the deck for a
slide show (../slideshow/record.py): the dials turn in groups of the main sequence, which starts with
the slide.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, C, CELL, CELLS, D, NEXT, Case, Tree, box, ends, shape_target, solid, write  # noqa: E402

BUTTONS = (20, 21, 22, 23)
DIALS = (A, B, C, D)
# The turn of a dial and how long after its effect's start it begins.
TURN, TURN_MS, REST_MS = 100, 1000, 500


def group_of(tree, spid, behaviour="", effect="", group="", rest=REST_MS, begin="0", fill="hold", ending="", group_ending=""):
    """The group turning the dial `spid`, each level's own attributes given as text."""
    conds = f'<p:stCondLst><p:cond delay="{rest}"/></p:stCondLst>'
    turn = tree.turn(spid, TURN, TURN_MS, attrs=behaviour, conds=conds, fill=fill)
    inner = tree.effect(turn, begin, attrs=effect, fill=fill, ending=ending)
    return tree.group([inner], attrs=group, fill=fill, ending=group_ending)


def step_of(tree, spid, click="", **levels):
    """The click step turning the dial `spid`, with the attributes `click` of its own."""
    return tree.container(group_of(tree, spid, **levels), attrs=click, fill=levels.get("fill", "hold"))


def slide(name, *variants, main=False, events=()):
    """A slide of up to four dials, each variant the attributes of its levels; in the `main` sequence
    one click step holds every dial's group."""
    tree = Tree()
    dials = DIALS[: len(variants)]
    if main or tree.shown:
        groups = [group_of(tree, spid, **variant) for spid, variant in zip(dials, variants)]
        return Case(name, tree.timing(tree.main([tree.click(groups, auto=True)])), events=list(events), dials=dials)
    sequences = [
        tree.trigger(button, [], clicks=[step_of(tree, spid, **variant)])
        for button, spid, variant in zip(BUTTONS, dials, variants)
    ]
    clicks = [("onClick", 100, button) for button, _ in zip(BUTTONS, dials)]
    return Case(name, tree.timing(*sequences), events=[*clicks, *events], dials=dials)


def levels(attrs):
    """The same attributes on the behaviour, the effect, the group and the click step."""
    return [{"behaviour": attrs}, {"effect": attrs}, {"group": attrs}, {"click": attrs}]


def one_level():
    """Each attribute on one level at a time."""
    return [
        slide("repeat", *levels(' repeatCount="2500"')),
        slide("repeat-duration", *levels(' repeatDur="3700"')),
        slide("reverse", *levels(' autoRev="1"')),
        slide("reverse-repeat", *levels(' repeatCount="1500" autoRev="1"')),
        slide("half-speed", *levels(' spd="50000"')),
        slide("double-speed", *levels(' spd="200000"')),
        slide("backwards", *levels(' spd="-100000"')),
        slide("acceleration", *levels(' accel="50000"')),
        slide("both-accelerations", *levels(' accel="30000" decel="50000"')),
        slide("filter", *levels(' tmFilter="0,0; .5,1; 1,0"')),
        # A behaviour states a length already, so these stand on the containers alone.
        slide("short", *levels(' dur="800"')[1:]),
        slide("long", *levels(' dur="2500"')[1:]),
        slide("long-repeat", *levels(' dur="2000" repeatCount="2000"')[1:]),
        # The delay a node starts after, beside its own speed and its parent's.
        slide(
            "delays",
            {"effect": ' spd="200000"', "begin": "1000"},
            {"group": ' spd="200000"', "begin": "1000"},
            {"effect": ' spd="50000"', "begin": "1000"},
            {"group": ' spd="50000"', "begin": "1000"},
        ),
        slide("main-levels", {"group": ' repeatCount="2500"'}, {"group": ' spd="50000"'}, {"group": ' autoRev="1"'},
              {"group": ' accel="50000"'}, main=True),
        slide("removed", *[{**level, "fill": "remove"} for level in levels(' repeatCount="2000"')]),
    ]


def two_levels():
    """Attributes on two levels at once, and several on one."""
    twice, back = ' repeatCount="2000"', ' autoRev="1"'
    fast, slow = ' spd="200000"', ' spd="50000"'
    quick = ' accel="50000"'
    folded = ' tmFilter="0,0; .5,1; 1,0"'
    until = ' repeatCount="indefinite"'
    return [
        slide("repeat-repeat", {"effect": twice, "group": twice}, {"behaviour": twice, "effect": twice},
              {"group": twice, "click": twice}, {"effect": twice, "click": twice}),
        slide("repeat-reverse", {"effect": back, "group": twice}, {"effect": twice, "group": back},
              {"behaviour": back, "effect": twice}, {"behaviour": twice, "effect": back}),
        slide("reverse-reverse", {"effect": back, "group": back}, {"behaviour": back, "effect": back},
              {"group": back, "click": back}, {"behaviour": back, "group": back}),
        slide("speed-speed", {"effect": fast, "group": slow}, {"effect": slow, "group": slow},
              {"behaviour": fast, "effect": fast}, {"behaviour": slow, "click": fast}),
        slide("speed-repeat", {"effect": fast + twice}, {"effect": twice, "group": fast}, {"effect": fast, "group": twice},
              {"behaviour": twice + fast}),
        slide("speed-reverse", {"effect": fast + back}, {"effect": back, "group": fast}, {"effect": fast, "group": back},
              {"behaviour": back + slow}),
        slide("acceleration-repeat", {"effect": quick + twice}, {"effect": twice, "group": quick},
              {"effect": quick, "group": twice}, {"behaviour": quick, "effect": twice}),
        slide("acceleration-reverse", {"effect": quick + back}, {"effect": back, "group": quick},
              {"effect": quick, "group": back}, {"behaviour": quick, "effect": back}),
        slide("acceleration-acceleration", {"effect": quick, "group": quick}, {"behaviour": quick, "effect": quick},
              {"group": quick, "click": quick}, {"effect": quick + slow}),
        slide("filter-filter", {"effect": folded, "group": folded}, {"behaviour": folded, "effect": folded},
              {"effect": folded + twice}, {"effect": folded + back}),
        slide("filter-others", {"effect": folded + slow}, {"effect": folded + quick}, {"effect": folded, "group": twice},
              {"effect": twice, "group": folded}),
        slide("length-repeat", {"effect": ' dur="800"' + twice}, {"effect": ' dur="800"', "group": twice},
              {"effect": twice, "group": ' dur="2200"'}, {"effect": ' repeatDur="2200"' + twice, "group": twice}),
        slide("length-reverse", {"effect": ' dur="800"' + back}, {"effect": ' dur="2000"' + back},
              {"effect": back, "group": ' dur="2200"'}, {"effect": ' repeatDur="2200"' + back}),
        slide("until-next", {"effect": until, "ending": ends(NEXT)}, {"effect": twice, "group": until, "group_ending": ends(NEXT)},
              {"effect": until + back, "ending": ends(NEXT)}, events=[("onNext", 3500, A)]),
        slide("main-two", {"effect": twice, "group": twice}, {"effect": back, "group": twice}, {"effect": fast, "group": slow},
              {"effect": twice, "group": back}, main=True),
    ]


def main_steps(name, *variants):
    """A slide whose main sequence holds a click step for each dial with the attributes of its variant
    on the step. Nothing is recorded: the movie leaves each step as long again after it as the
    others."""
    tree = Tree()
    dials = DIALS[: len(variants)]
    steps = [
        tree.click([group_of(tree, spid)], auto=i == 0, attrs=attrs) for i, (spid, attrs) in enumerate(zip(dials, variants))
    ]
    return Case(name, tree.timing(tree.main(steps)), dials=dials, length=16000)


def timed(tree, begin=REST_MS, ms=TURN_MS):
    return f'<p:cTn id="{tree.id()}" dur="{ms}" fill="hold"><p:stCondLst><p:cond delay="{begin}"/></p:stCondLst></p:cTn>'


def between(tree, spid, name, first, last, begin=REST_MS, ms=TURN_MS):
    """A behaviour taking the property `name` of the shape `spid` from `first` to `last`, numbers or
    formulas, over `ms`, starting `begin` into its effect."""
    def value(v):
        return f'<p:strVal val="{v}"/>' if isinstance(v, str) else f'<p:fltVal val="{v}"/>'

    return (
        f'<p:anim calcmode="lin" valueType="num"><p:cBhvr>{timed(tree, begin, ms)}{shape_target(spid)}<p:attrNameLst>'
        f'<p:attrName>{name}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val>{value(first)}</p:val></p:tav>'
        f'<p:tav tm="100000"><p:val>{value(last)}</p:val></p:tav></p:tavLst></p:anim>'
    )


def moved(tree, spid, kind):
    """A behaviour of 1000 ms, starting 500 ms into its effect, that takes the box `spid` a tenth of the
    slide to the right, or turns the dial `spid` by 100 degrees."""
    if kind == "motion":
        return (
            f'<p:animMotion origin="layout" path="M 0 0 L 0.1 0 E" pathEditMode="relative"><p:cBhvr>{timed(tree)}{shape_target(spid)}'
            "<p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"
        )
    if kind == "x":
        return between(tree, spid, "ppt_x", "#ppt_x", "#ppt_x+0.1")
    return between(tree, spid, "style.rotation", 0, TURN)


def folded_kinds():
    """The filter that plays an effect and takes it back, over a turn, a change of the rotation, of the
    place and a motion path; then a reversal of the same."""
    places = {40: (60, 300), 41: (60, 360), 42: (60, 420)}
    marks = {"x 40": (0, 296, 300, 48), "motion 41": (0, 356, 300, 48)}
    shapes = "".join(box(spid, f"box {spid}", (*places[spid], 60, 40), solid("FFFFFF")) for spid in (40, 41))
    for name, attrs in (("folded-kinds", ' tmFilter="0,0; .5,1; 1,0"'), ("reversed-kinds", ' autoRev="1"')):
        tree = Tree()
        conds = f'<p:stCondLst><p:cond delay="{REST_MS}"/></p:stCondLst>'
        effects = [
            tree.effect(tree.turn(A, TURN, TURN_MS, conds=conds), attrs=attrs),
            tree.effect(moved(tree, B, "turn"), attrs=attrs),
            tree.effect(moved(tree, 40, "x"), attrs=attrs),
            tree.effect(moved(tree, 41, "motion"), attrs=attrs),
        ]
        main = tree.main([tree.click([tree.group(effects, "1000")], auto=True)])
        yield Case(name, tree.timing(main), dials=(A, B, C), shapes=shapes, marks=marks)


def others():
    return [
        main_steps("main-steps-first", ' repeatCount="2500"', ' autoRev="1"', ' spd="50000"', ' accel="50000"'),
        main_steps("main-steps-second", ' autoRev="1" repeatCount="1500"', ' spd="-100000"', ' tmFilter="0,0; .5,1; 1,0"', ' dur="800"'),
        *folded_kinds(),
    ]


def recoloured(tree, spid, start, change):
    """A behaviour taking the fill of the shape `spid` from `start` by the element `change`."""
    first = f'<p:from><a:srgbClr val="{start}"/></p:from>'
    return (
        f'<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr>{timed(tree)}{shape_target(spid)}<p:attrNameLst><p:attrName>fillcolor</p:attrName>'
        f"</p:attrNameLst></p:cBhvr>{change.format(first)}</p:animClr>"
    )


def grown(tree, spid):
    return (
        f'<p:animScale><p:cBhvr>{timed(tree)}{shape_target(spid)}<p:attrNameLst><p:attrName>ScaleX</p:attrName>'
        '<p:attrName>ScaleY</p:attrName></p:attrNameLst></p:cBhvr><p:by x="150000" y="150000"/></p:animScale>'
    )


def middle_of(spid):
    """A point of the dial's bar left of its middle."""
    x, y = CELLS[spid]
    return (x + CELL[0] / 2 - 20, y + CELL[1] / 2)


def played(name, behaviours, *variants, samples=None):
    """A slide whose dials each play `behaviours(tree, spid)`, or the behaviours a variant names itself,
    inside containers of the variant's attributes, in trigger sequences as `slide` starts them."""
    tree = Tree()
    dials = DIALS[: len(variants)]
    groups, sequences = [], []
    for button, spid, variant in zip(BUTTONS, dials, variants):
        inner = variant.get("plays", behaviours)(tree, spid)
        effect = tree.effect(inner, attrs=variant.get("effect", ""), preset=variant.get("preset", (8, "emph", 0)))
        groups.append(tree.group([effect], attrs=variant.get("group", "")))
        if not tree.shown:
            sequences.append(tree.trigger(button, [], clicks=[tree.container(groups[-1])]))
    if tree.shown:
        sequences = [tree.main([tree.click(groups, auto=True)])]
    return Case(name, tree.timing(*sequences), events=[("onClick", 100, b) for b, _ in zip(BUTTONS, dials)], dials=dials,
                samples=samples or {})


def seen(tree, spid, value, begin=0):
    """The behaviour PowerPoint shows an entering shape with, or hides a leaving one with."""
    return (
        f'<p:set><p:cBhvr>{timed(tree, begin, 1)}{shape_target(spid)}<p:attrNameLst><p:attrName>style.visibility</p:attrName>'
        f'</p:attrNameLst></p:cBhvr><p:to><p:strVal val="{value}"/></p:to></p:set>'
    )


def faded(tree, spid, begin=REST_MS, transition="in"):
    return (
        f'<p:animEffect transition="{transition}" filter="fade"><p:cBhvr>{timed(tree, begin)}{shape_target(spid)}</p:cBhvr></p:animEffect>'
    )


def starts():
    """What a behaviour that starts into its effect shows before its start and once it is played back to
    it, by values that start elsewhere than the shape rests; PowerPoint's own fades, in and out, played
    back to their start; plays that end inside a fraction of one; attributes of a behaviour under
    those of its effect."""
    twice, back = ' repeatCount="2000"', ' autoRev="1"'
    folded = ' tmFilter="0,0; .5,1; 1,0"'
    each = ({"effect": twice}, {"effect": back}, {"effect": folded}, {"group": back})
    enters, leaves = (10, "entr", 0), (10, "exit", 0)

    def one(tree, spid, begin=REST_MS):
        return between(tree, spid, "style.rotation", 40, 140, begin)

    def two(tree, spid):
        first = between(tree, spid, "style.rotation", 40, 140, 500, 500)
        return first + between(tree, spid, "style.rotation", 200, 300, 1000, 500)

    def at_once(tree, spid):
        return one(tree, spid, 0)

    def fade_in(tree, spid):
        return seen(tree, spid, "visible") + faded(tree, spid, 0)

    def turn_in(tree, spid):
        return seen(tree, spid, "visible") + at_once(tree, spid)

    def fade_out(tree, spid):
        return faded(tree, spid, 0, "out") + seen(tree, spid, "hidden", TURN_MS - 1)

    def colour_to(tree, spid):
        return recoloured(tree, spid, "508050", '{}<p:to><a:srgbClr val="904090"/></p:to>')

    def colour_by(tree, spid):
        return recoloured(tree, spid, "508050", '<p:by><p:rgb r="25000" g="-25000" b="25000"/></p:by>{}')

    def widened(tree, spid):
        return between(tree, spid, "ppt_w", "#ppt_w", "#ppt_w*1.5")

    coloured = {"to": middle_of(DIALS[0]), "by": middle_of(DIALS[1])}
    return [
        played("start-one", one, *each),
        played("start-two", two, *each),
        played("start-fade", faded, *each),
        played("folded-others", colour_to, {"effect": folded}, {"effect": folded, "plays": colour_by},
               {"effect": folded, "plays": grown}, {"effect": folded, "plays": widened}, samples=coloured),
        slide("fractions", {"effect": folded + ' repeatCount="1500"'}, {"effect": folded, "group": ' repeatCount="1500"'},
              {"effect": back + ' repeatCount="1750"'}, {"effect": folded + ' dur="1200"'}),
        played("returns", at_once, {"effect": back}, {"effect": back, "plays": fade_in, "preset": enters},
               {"effect": back, "plays": turn_in, "preset": enters}, {"effect": back, "plays": fade_out, "preset": leaves}),
        played("returns-group", at_once, {"group": back}, {"group": back, "plays": fade_in, "preset": enters},
               {"group": back, "plays": turn_in, "preset": enters}, {"group": back, "plays": fade_out, "preset": leaves}),
        slide("leaves", {"behaviour": ' accel="50000"', "effect": folded}, {"behaviour": ' repeatCount="1500"', "effect": back},
              {"behaviour": twice + back, "effect": back}),
    ]


if __name__ == "__main__":
    Tree.shown = "shown" in sys.argv[3:]
    write({"first": one_level, "second": two_levels, "third": others, "fourth": starts}[sys.argv[2]](), sys.argv[1])
