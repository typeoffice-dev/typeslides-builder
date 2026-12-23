"""Writes the deck of the attributes a time node, a filter and an after effect state (README.md
「Attributes」): `masterRel` of an effect's `p:subTnLst`, the dimmed colour, `prLst`, filter lists and
`transition="none"` of `p:animEffect`, `syncBehavior`, `display`, `nodePh` and `evtFilter`. A slide
holds the attribute's values side by side, one of its dials without it.

Usage: python3 -I attributes.py <out.pptx> [last-click|ends|unshown]
With `last-click` the deck holds only the slides of after effects, one dial's stating
`masterRel="lastClick"`: a value ECMA-376 lists and Microsoft's schema does not. With `ends` it holds
what nodes that state no `fill` leave, and what filters stopped halfway do; with `unshown` repeats
that state no `fill`, and effects that never state that they show their shape.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, C, D, E, F, G, Case, Tree, box, on_node, shape_target, solid, write  # noqa: E402

BUTTONS = (20, 21, 22, 23)
# When the slides of after effects record their next clicks.
CLICKS = (2000, 3500, 5000)


def attr_names(name):
    return f"<p:attrNameLst><p:attrName>{name}</p:attrName></p:attrNameLst>"


def hidden(spid, rel, start=""):
    """An after effect hiding `spid`, timed by `masterRel` `rel` (none stated for an empty one)."""
    master = f' masterRel="{rel}"' if rel else ""
    conds = f"<p:stCondLst>{start}</p:stCondLst>" if start else ""
    return (
        f'<p:set><p:cBhvr override="childStyle"><p:cTn dur="1" fill="hold" display="0"{master} afterEffect="1">{conds}'
        f"</p:cTn>{shape_target(spid)}{attr_names('style.visibility')}</p:cBhvr>"
        '<p:to><p:strVal val="hidden"/></p:to></p:set>'
    )


def dimmed(spid, rgb, node="", ms=1, rel=' masterRel="nextClick" display="0" afterEffect="1"'):
    """A change of the shape `spid`'s colour (`ppt_c`) to `rgb`, as 「어둡게」 writes it."""
    named = f' id="{node}"' if node else ""
    return (
        f'<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr override="childStyle"><p:cTn{named} dur="{ms}" fill="hold"{rel}/>'
        f"{shape_target(spid)}{attr_names('ppt_c')}</p:cBhvr><p:to><a:srgbClr val=\"{rgb}\"/></p:to></p:animClr>"
    )


def filtered(tree, spid, name, transition="in", rest="", ms=4000):
    """A filter effect of `ms` on `spid`, shown at its start as an entrance's is."""
    shown = (
        f'<p:set><p:cBhvr><p:cTn id="{tree.id()}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>'
        f"{shape_target(spid)}{attr_names('style.visibility')}</p:cBhvr>"
        '<p:to><p:strVal val="visible"/></p:to></p:set>'
        if transition == "in" else ""
    )
    effect = (
        f'<p:animEffect transition="{transition}" filter="{name}"{rest}><p:cBhvr><p:cTn id="{tree.id()}" dur="{ms}"/>'
        f"{shape_target(spid)}</p:cBhvr></p:animEffect>"
    )
    kind = "exit" if transition == "out" else "entr"
    return tree.effect(shown + effect, preset=(10, kind, 0))


def after_effects(name, first, *steps, dials, events=CLICKS):
    """A slide whose first step, which starts with the slide, holds the effects `first(tree)`, each of
    the further `steps` a turn of the dial G."""
    tree = Tree()
    clicks = [tree.click([tree.group(first(tree))], auto=True)]
    clicks += [step(tree) if callable(step) else tree.click([tree.one(G, degrees=step, ms=1000)]) for step in steps]
    return Case(name, tree.timing(tree.main(clicks)), events=[("onNext", ms, A) for ms in events], dials=dials)


def master_relations(last_click):
    """The values of `masterRel`: with the first of four steps, with the second, and in trigger
    sequences. The dial A states `lastClick` when `last_click` asks for it."""
    relations = {B: "nextClick", C: "sameClick", D: ""}
    if last_click:
        relations = {A: "lastClick", **relations}

    def effects(tree, stated_start=False):
        out = []
        for spid, rel in relations.items():
            node = tree.id()
            start = on_node("end", node) if rel in ("sameClick", "") or stated_start else ""
            out.append(tree.effect(tree.turn(spid, 50, 1000), node=node, after=hidden(spid, rel, start)))
        return out

    dials = (*relations, G)
    yield after_effects("master-first", effects, 40, 80, 120, dials=dials)
    yield after_effects(
        "master-second", lambda tree: [tree.effect(tree.turn(E, 50, 1000))],
        lambda tree: tree.click([tree.group(effects(tree))]), 80, 120, dials=(*dials, E),
    )
    # Every one states that it starts at the effect's end.
    yield after_effects("master-start", lambda tree: effects(tree, True), 40, 80, 120, dials=dials)
    # The effects in trigger sequences of two steps each, pressed again.
    tree = Tree()
    sequences = []
    pressed = list(zip(BUTTONS, relations.items()))
    for button, (spid, rel) in pressed:
        node = tree.id()
        start = on_node("end", node) if rel in ("sameClick", "") else ""
        first = tree.container(tree.group([tree.effect(tree.turn(spid, 50, 1000), node=node, after=hidden(spid, rel, start))]))
        second = tree.container(tree.group([tree.effect(tree.turn(G, 40, 1000))]))
        sequences.append(tree.trigger(button, [], clicks=[first, second]))
    events = [("onClick", 100, button) for button, _ in pressed]
    events += [("onClick", 2000 + 1000 * i, button) for i, (button, _) in enumerate(pressed)]
    yield Case("master-trigger", tree.timing(*sequences), events=events, dials=dials)


def dims():
    """The dimmed colour on a shape with a fill, an outline and text, on text alone, on a gradient,
    and as an effect of 2 s of its own."""
    outline = '<a:ln w="152400"><a:solidFill><a:srgbClr val="2040FF"/></a:solidFill></a:ln>'
    text = (
        '<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/>'
        '<a:r><a:rPr lang="en-US" sz="6000"><a:solidFill><a:srgbClr val="20C020"/></a:solidFill></a:rPr><a:t>\u25a0</a:t></a:r></a:p>'
        "</p:txBody>"
    )
    split = (
        '<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:srgbClr val="FF8000"/></a:gs><a:gs pos="50000">'
        '<a:srgbClr val="FF8000"/></a:gs><a:gs pos="50000"><a:srgbClr val="FFFFFF"/></a:gs><a:gs pos="100000">'
        '<a:srgbClr val="FFFFFF"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>'
    )

    def shape(spid, x, fill, line, body):
        drawn = box(spid, f"shape {spid}", (x, 40, 160, 120), fill)
        drawn = drawn.replace("<a:ln><a:noFill/></a:ln>", line or "<a:ln><a:noFill/></a:ln>")
        return drawn.replace("</p:sp>", f"{body}</p:sp>")

    whole = solid("FFCC00")
    shapes = (
        shape(40, 20, whole, outline, text) + shape(41, 250, "<a:noFill/>", "", text)
        + shape(42, 480, split, "", "") + shape(43, 20, whole, outline, text).replace('y="508000"', 'y="2921000"')
    )
    middle = {40: (100, 100), 41: (330, 100), 43: (100, 290)}
    samples = {
        "fill 40": (40, 60), "line 40": (20, 100), "text 40": middle[40], "text 41": middle[41],
        "left 42": (500, 100), "right 42": (620, 100),
        "fill 43": (40, 250), "line 43": (20, 290), "text 43": middle[43],
    }
    tree = Tree()
    effects = []
    for spid in (40, 41, 42):
        effects.append(tree.effect(tree.turn(spid, 0, 500), after=dimmed(spid, "800080")))
    effects.append(tree.effect(dimmed(43, "800080", tree.id(), 2000, "")))
    clicks = [tree.click([tree.group(effects)], auto=True), tree.click([tree.one(G, degrees=80, ms=1000)])]
    yield Case("dim", tree.timing(tree.main(clicks)), events=[("onNext", 3000, A)], dials=(G,), shapes=shapes, samples=samples)


def filters():
    half = ' prLst="opacity: 0.5"'
    for transition in ("in", "out"):
        tree = Tree()
        effects = [
            filtered(tree, A, "fade", transition, half),
            filtered(tree, B, "fade", transition),
            filtered(tree, C, "wipe(left)", transition, half),
            filtered(tree, D, "wipe(left)", transition),
            filtered(tree, E, "dissolve", transition, half),
            filtered(tree, F, "dissolve", transition),
            filtered(tree, G, "fade", transition, ' prLst="opacity: 0"'),
        ]
        main = tree.main([tree.click([tree.group(effects)], auto=True)])
        yield Case(f"properties-{transition}", tree.timing(main), dials=(A, B, C, D, E, F, G))
    # A list of filters, of which the first that can be drawn is drawn.
    tree = Tree()
    names = ("nosuch(in);wipe(left)", "wipe(left);fade", "nosuch", "fade;wipe(left)", "image;fade", "WIPE(LEFT)", "wipe")
    effects = [filtered(tree, spid, name) for spid, name in zip((A, B, C, D, E, F, G), names)]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    yield Case("filter-lists", tree.timing(main), dials=(A, B, C, D, E, F, G))
    # An effect that is neither an entrance nor an exit.
    tree = Tree()
    effects = [
        filtered(tree, A, "fade", "none"), filtered(tree, B, "wipe(left)", "none"), filtered(tree, C, "fade", "in"),
        filtered(tree, D, "wipe(left)", "in").replace(' transition="in"', ""), filtered(tree, E, "wipe(left)", "in"),
    ]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    yield Case("transition-none", tree.timing(main), dials=(A, B, C, D, E))


def flags():
    """`syncBehavior`, `display`, `nodePh` on the effect and on its behaviour, in one step, and
    `evtFilter` on the trigger sequences."""
    for name, values in (("syncBehavior", ("canSlip", "locked")), ("display", ("0", "1")), ("nodePh", ("0", "1"))):
        tree = Tree()
        attrs = [f' {name}="{value}"' for value in values]
        effects = [
            tree.effect(tree.turn(A), attrs=attrs[0]),
            tree.effect(tree.turn(B), attrs=attrs[1]),
            tree.effect(tree.turn(C, attrs=attrs[0])),
            tree.effect(tree.turn(D, attrs=attrs[1])),
            tree.effect(tree.turn(E)),
        ]
        groups = [tree.group(effects), tree.group([tree.effect(tree.turn(F))], attrs=attrs[0])]
        yield Case(f"flag-{name}", tree.timing(tree.main([tree.click(groups, auto=True)])), dials=(A, B, C, D, E, F))
    # Two sequences of two steps each, one letting its clicks through: the second click.
    tree = Tree()
    sequences = []
    for button, spid, stopped in ((20, A, True), (21, B, False)):
        steps = [
            tree.container(tree.group([tree.effect(tree.turn(spid, 50, 1000))])),
            tree.container(tree.group([tree.effect(tree.turn(spid, 100, 1000))])),
        ]
        sequences.append(tree.trigger(button, [], clicks=steps, filtered=stopped))
    main = tree.main([tree.click([tree.one(C)], auto=True), tree.click([tree.one(D)])])
    events = [("onClick", 1000, 20), ("onClick", 2500, 20), ("onClick", 4000, 21), ("onClick", 5500, 21)]
    yield Case("flag-evtFilter", tree.timing(main, *sequences), events=events, dials=(A, B, C, D))


def unfilled():
    """Nodes that state no `fill`: a behaviour with a length, an effect with a length, with a repeat
    and with neither, a click step of an exclusive group its sibling stops, and the same with every
    level stating none."""
    tree = Tree()
    effects = [
        tree.effect(tree.turn(A, 100, 2000, fill="")),
        tree.effect(tree.turn(B, 100, 2000), attrs=' dur="2500"', fill=""),
        tree.effect(tree.turn(C, 100, 1000), attrs=' repeatCount="2000"', fill=""),
        tree.effect(tree.turn(D, 100, 2000), fill=""),
    ]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    first = tree.container(tree.group([tree.effect(tree.turn(E, 200, 4000))]), "500", fill="")
    second = tree.container(tree.group([tree.effect(tree.turn(F, 50, 1000))]), "2500", fill="")
    group = tree.container(first + second, kind="excl")
    every = tree.container(tree.group([tree.effect(tree.turn(G, 100, 2000, fill=""), fill="")], fill=""), "500", fill="")
    yield Case("fill-none", tree.timing(main, group, every), dials=(A, B, C, D, E, F, G))


def halves():
    """Filters an effect of 1 s stops halfway through their 2 s, and filters played back and one and a
    half times."""
    for fill in ("hold", "remove"):
        tree = Tree()
        short = ' dur="1000"'
        names = (("fade", "in"), ("fade", "out"), ("wipe(left)", "in"), ("wipe(left)", "out"), ("dissolve", "in"), ("dissolve", "out"))
        effects = []
        for spid, (name, transition) in zip((A, B, C, D, E, F), names):
            effect = filtered(tree, spid, name, transition, ms=2000)
            effects.append(effect.replace(' nodeType="withEffect" fill="hold"', f'{short} nodeType="withEffect" fill="{fill}"'))
        main = tree.main([tree.click([tree.group(effects)], auto=True)])
        yield Case(f"halves-{fill}", tree.timing(main), dials=(A, B, C, D, E, F))
    tree = Tree()
    effects = []
    for spid, name, transition, rest in (
        (A, "fade", "in", ' autoRev="1"'), (B, "fade", "out", ' autoRev="1"'), (C, "wipe(left)", "in", ' autoRev="1"'),
        (D, "wipe(left)", "in", ' repeatCount="1500"'), (E, "wipe(left)", "out", ' repeatCount="1500"'),
        (F, "fade", "in", ' tmFilter="0,0; .5,1; 1,.5"'), (G, "fade", "out", ' tmFilter="0,0; .5,1; 1,.5"'),
    ):
        effects.append(filtered(tree, spid, name, transition, ms=2000).replace(' dur="2000"', f' dur="2000"{rest}'))
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    yield Case("halves-shaped", tree.timing(main), dials=(A, B, C, D, E, F, G))


def unfilled_repeats():
    """Repeats, reversal and lengths on containers that state no `fill`, beside an effect that lasts
    longer in the same group; then the same on the group and the click step."""
    attributes = (' repeatCount="2000"', ' dur="1000" repeatCount="2000"', ' repeatDur="2000"', ' autoRev="1"', ' spd="50000"')
    dials = (A, B, C, D, E)
    tree = Tree()
    effects = [tree.effect(tree.turn(spid, 100, 1000), attrs=attrs, fill="") for spid, attrs in zip(dials, attributes)]
    effects.append(tree.effect(tree.turn(F, 100, 1000, attrs=' repeatCount="2000"', fill="")))
    effects.append(tree.effect(tree.turn(G, 250, 5000)))
    yield Case(
        "fill-none-repeats", tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)])), dials=(*dials, F, G),
    )
    tree = Tree()
    groups = [tree.group([tree.effect(tree.turn(spid, 100, 1000))], attrs=attrs, fill="") for spid, attrs in zip(dials[:3], attributes)]
    groups.append(tree.group([tree.effect(tree.turn(G, 250, 5000))]))
    steps = [
        tree.trigger(button, [], clicks=[tree.container(tree.one(spid, degrees=100, ms=1000), attrs=attrs, fill="")])
        for button, spid, attrs in zip(BUTTONS, (D, E, F), ("", *attributes))
    ]
    events = [("onClick", 100, button) for button in BUTTONS[:3]]
    yield Case(
        "fill-none-levels", tree.timing(tree.main([tree.click(groups, auto=True)]), *steps), events=events, dials=(*dials, F, G),
    )


def unshown():
    """Effects on shapes no node says to show: what the class of an effect, its filter's direction and
    a filter of `transition="none"` make of them."""
    def fade(tree, spid, transition):
        return filtered(tree, spid, "fade", "out").replace('transition="out"', f'transition="{transition}"')

    def classed(effect, kind):
        return effect.replace('presetID="10" presetClass="exit"', f'presetID="10" presetClass="{kind}"')

    tree = Tree()
    effects = [
        tree.effect(tree.turn(A, 100, 4000), preset=(10, "entr", 0)),
        classed(fade(tree, B, "in"), "entr"),
        classed(fade(tree, C, "in"), "emph"),
        fade(tree, D, "in").replace(' presetID="10" presetClass="exit" presetSubtype="0"', ""),
        classed(fade(tree, E, "none"), "emph"),
        fade(tree, F, "none"),
        fade(tree, G, "none").replace(' presetID="10" presetClass="exit" presetSubtype="0"', ""),
    ]
    main = tree.main([tree.click([tree.group(effects, "1000")], auto=True)])
    yield Case("unshown", tree.timing(main), dials=(A, B, C, D, E, F, G))
    # The same filters on shapes a node shows at the effect's start.
    tree = Tree()
    effects = [
        filtered(tree, A, "fade").replace('transition="in"', 'transition="none"'),
        filtered(tree, B, "wipe(left)").replace('transition="in"', 'transition="none"'),
        filtered(tree, C, "fade").replace(' transition="in"', ""),
        filtered(tree, D, "fade", "out").replace(' transition="out"', ""),
        filtered(tree, E, "dissolve").replace('transition="in"', 'transition="none"'),
    ]
    main = tree.main([tree.click([tree.group(effects, "1000")], auto=True)])
    yield Case("shown-none", tree.timing(main), dials=(A, B, C, D, E))


def cases(kind):
    if kind == "last-click":
        return list(master_relations(True))
    if kind == "ends":
        return [*unfilled(), *halves()]
    if kind == "unshown":
        return [*unfilled_repeats(), *unshown()]
    return [*master_relations(False), *dims(), *filters(), *flags()]


if __name__ == "__main__":
    write(cases("".join(sys.argv[2:])), sys.argv[1])
