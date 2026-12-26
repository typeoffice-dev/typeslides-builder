"""Writes the deck of what an effect may aim at and may leave out (README.md 「Targets」): a shape's
background (`p:bg`) beside its text, behaviours that state where they end or how far they go but not
where they start, behaviours that share a property or build on their last play, and filters named
without the direction ECMA-376 lists with them. With `shadows`, the deck of backgrounds of shapes that
cast a shadow or have no background to show, and of paragraphs of shapes with a shadow or a reflection;
with `lit`, the deck of the same aims at shapes with a glow, soft edges or an inner shadow; with
`names`, the deck of further spellings of the filters' names, and with `lists`, of blanks and empty
entries in a list of filters.

Usage: python3 -I targets.py <out.pptx> [shadows | lit | names | lists]
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from attributes import attr_names, filtered  # noqa: E402
from dials import A, B, C, CELL, CELLS, D, E, F, G, Case, Tree, box, shape_target, solid, write  # noqa: E402

LENGTH = 4000
OUTLINE = '<a:ln w="101600"><a:solidFill><a:srgbClr val="2040FF"/></a:solidFill></a:ln>'
CELLS_BY_SHAPE = {40: A, 41: B, 42: C, 43: D, 44: E, 45: F, 46: G}
SIZE = (150, 110)


def middle(spid):
    x, y = CELLS[CELLS_BY_SHAPE[spid]]
    return x + CELL[0] / 2, y + CELL[1] / 2


def labelled(spid):
    """A filled and outlined box of two paragraphs, a block of colour each."""
    x, y = middle(spid)
    paragraph = (
        '<a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="3600"><a:solidFill><a:srgbClr val="20C020"/></a:solidFill></a:rPr>'
        "<a:t>\u25a0</a:t></a:r></a:p>"
    )
    body = f'<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="ctr"/><a:lstStyle/>{paragraph * 2}</p:txBody>'
    drawn = box(spid, f"shape {spid}", (x - SIZE[0] / 2, y - SIZE[1] / 2, *SIZE), solid("FFCC00"))
    return drawn.replace("<a:ln><a:noFill/></a:ln>", OUTLINE).replace("</p:sp>", f"{body}</p:sp>")


def aimed(text, spid, part):
    """`text`'s behaviours on `spid` aimed at its `part` instead of the whole shape."""
    return text.replace(shape_target(spid), f'<p:tgtEl><p:spTgt spid="{spid}">{part}</p:spTgt></p:tgtEl>')


def moved(tree, spid, x=0.0, y=0.1):
    return (
        f'<p:animMotion origin="layout" path="M 0 0 L {x} {y} E" pathEditMode="relative" ptsTypes="AA"><p:cBhvr>'
        f'<p:cTn id="{tree.id()}" dur="{LENGTH}" fill="hold"/>{shape_target(spid)}<p:attrNameLst>'
        "<p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"
    )


def recoloured(tree, spid, name):
    return (
        f'<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr><p:cTn id="{tree.id()}" dur="{LENGTH}" fill="hold"/>'
        f"{shape_target(spid)}{attr_names(name)}</p:cBhvr><p:to><a:srgbClr val=\"FF0000\"/></p:to></p:animClr>"
    )


def left(tree, spid):
    """An exit fade that hides its target at its end."""
    fade = filtered(tree, spid, "fade", "out", ms=LENGTH)
    hidden = (
        f'<p:set><p:cBhvr><p:cTn id="{tree.id()}" dur="1" fill="hold"><p:stCondLst><p:cond delay="{LENGTH - 1}"/></p:stCondLst>'
        f"</p:cTn>{shape_target(spid)}{attr_names('style.visibility')}</p:cBhvr>"
        '<p:to><p:strVal val="hidden"/></p:to></p:set>'
    )
    return fade.replace("</p:childTnLst>", f"{hidden}</p:childTnLst>")


def backgrounds():
    """Each kind of effect on the background alone, and an entrance of the background before one of
    the first paragraph."""
    back = "<p:bg/>"
    tree = Tree()
    effects = [
        aimed(filtered(tree, 40, "fade", ms=LENGTH), 40, back),
        aimed(filtered(tree, 41, "fade", ms=2000), 41, back),
        aimed(filtered(tree, 41, "fade", ms=2000), 41, '<p:txEl><p:pRg st="0" end="0"/></p:txEl>').replace(
            '<p:cond delay="0"/></p:stCondLst><p:childTnLst>', '<p:cond delay="2000"/></p:stCondLst><p:childTnLst>', 1),
        aimed(left(tree, 42), 42, back),
        aimed(tree.effect(tree.turn(43, 90, LENGTH)), 43, back),
        aimed(tree.effect(recoloured(tree, 44, "fillcolor"), preset=(1, "emph", 2)), 44, back),
        aimed(tree.effect(moved(tree, 45), preset=(42, "path", 0)), 45, back),
        aimed(tree.effect(recoloured(tree, 46, "style.color"), preset=(3, "emph", 2)), 46, back),
    ]
    samples = {}
    for spid in CELLS_BY_SHAPE:
        x, y = middle(spid)
        samples |= {f"fill {spid}": (x - 50, y), f"line {spid}": (x - SIZE[0] / 2, y), f"text {spid}": (x, y - 14),
                    f"second {spid}": (x, y + 30)}
    yield Case(
        "background", tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)])), dials=(),
        shapes="".join(labelled(spid) for spid in CELLS_BY_SHAPE), samples=samples,
    )


# How far to the right a shape's shadow falls: clear of its block of colour, inside the shape's cell.
SHADOW = 24


def shadowed(spid, fill, line, effect):
    """The box of `labelled` with another fill, line and effect."""
    drawn = labelled(spid).replace(solid("FFCC00"), fill, 1).replace(OUTLINE, line)
    return drawn.replace("</p:spPr>", f"<a:effectLst>{effect}</a:effectLst></p:spPr>")


def shadows():
    """The background of a shape with a shadow or a glow brought in or out over its slide, its words left
    alone."""
    back, bare = "<p:bg/>", "<a:ln><a:noFill/></a:ln>"
    shadow = f'<a:outerShdw blurRad="0" dist="{SHADOW * 12700}" dir="0" algn="ctr" rotWithShape="0">{{}}</a:outerShdw>'
    black = shadow.format('<a:srgbClr val="000000"/>')
    glow = '<a:glow rad="228600"><a:srgbClr val="000000"/></a:glow>'
    filled, empty = solid("FFCC00"), "<a:noFill/>"
    drawn = {
        40: (filled, bare, black), 41: (empty, bare, black), 42: (empty, OUTLINE, black), 43: (filled, bare, glow),
        44: (filled, bare, black), 45: (empty, bare, ""), 46: (filled, bare, black),
    }
    tree = Tree()
    effects = [aimed(filtered(tree, spid, "fade", ms=LENGTH), spid, back) for spid in (40, 41, 42, 43)]
    effects.append(aimed(left(tree, 44), 44, back))
    effects.append(aimed(filtered(tree, 45, "fade", ms=LENGTH), 45, back))
    # The first paragraph alone: what its shadow and the shape's do while it is not there.
    effects.append(aimed(filtered(tree, 46, "fade", ms=LENGTH), 46, '<p:txEl><p:pRg st="0" end="0"/></p:txEl>'))
    samples = {}
    for spid in CELLS_BY_SHAPE:
        x, y = middle(spid)
        edge = x + SIZE[0] / 2
        samples |= {f"fill {spid}": (x - 50, y), f"text {spid}": (x, y - 14), f"text shadow {spid}": (x + SHADOW, y - 14),
                    f"shadow {spid}": (edge + SHADOW / 2, y + 30), f"glow {spid}": (edge + 6, y)}
    yield Case(
        "shadows", tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)])), dials=(),
        shapes="".join(shadowed(spid, *look) for spid, look in drawn.items()), samples=samples,
    )


def parts_of_copies():
    """The first paragraph of a shape brought in or moved, the shape drawn again in a shadow or a reflection:
    whether the paragraph's own part of the copy does the same."""
    first, bare, empty = '<p:txEl><p:pRg st="0" end="0"/></p:txEl>', "<a:ln><a:noFill/></a:ln>", "<a:noFill/>"
    black = '<a:srgbClr val="000000"/>'
    shadow = f'<a:outerShdw blurRad="0" dist="{SHADOW * 12700}" dir="0" algn="ctr" rotWithShape="0">{black}</a:outerShdw>'
    mirrored = '<a:reflection stA="100000" endA="100000" endPos="100000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>'
    drawn = {
        40: (empty, bare, shadow), 41: (solid("FFCC00"), bare, shadow), 42: (empty, bare, mirrored),
        43: (empty, bare, shadow), 44: (empty, bare, mirrored),
    }
    tree = Tree()
    effects = [aimed(filtered(tree, spid, "fade", ms=LENGTH), spid, first) for spid in (40, 41, 42)]
    effects += [aimed(tree.effect(moved(tree, spid), preset=(42, "path", 0)), spid, first) for spid in (43, 44)]
    samples = {}
    for spid in drawn:
        x, y = middle(spid)
        below = y + SIZE[1]
        samples |= {f"text {spid}": (x, y - 14), f"second {spid}": (x, y + 30), f"text shadow {spid}": (x + SHADOW, y - 14),
                    f"second shadow {spid}": (x + SHADOW, y + 30), f"mirrored {spid}": (x, below + 14),
                    f"second mirrored {spid}": (x, below - 30)}
    yield Case(
        "copies", tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)])), dials=(),
        shapes="".join(shadowed(spid, *look) for spid, look in drawn.items()), samples=samples,
    )


def lit():
    """What the effects a shape takes besides an outer shadow and a reflection do while its background, and
    then while its first paragraph, is not there: a glow, soft edges, an inner shadow, a glow with a shadow."""
    black = '<a:srgbClr val="000000"/>'
    filled, empty, bare = solid("FFCC00"), "<a:noFill/>", "<a:ln><a:noFill/></a:ln>"
    glow, soft = f'<a:glow rad="152400">{black}</a:glow>', '<a:softEdge rad="63500"/>'
    inner = f'<a:innerShdw blurRad="0" dist="50800" dir="0">{black}</a:innerShdw>'
    shadow = f'<a:outerShdw blurRad="0" dist="{SHADOW * 12700}" dir="0" algn="ctr" rotWithShape="0">{black}</a:outerShdw>'
    drawn = {
        40: (empty, bare, glow), 41: (empty, OUTLINE, glow), 42: (empty, bare, soft), 43: (filled, bare, soft),
        44: (empty, bare, inner), 45: (filled, bare, inner), 46: (empty, bare, glow + shadow),
    }
    samples = {}
    for spid in drawn:
        x, y = middle(spid)
        samples |= {f"text {spid}": (x, y - 14), f"beside {spid}": (x + 14, y - 14), f"edge {spid}": (x - SIZE[0] / 2 + 2, y),
                    f"second {spid}": (x, y + 30), f"beside second {spid}": (x + 14, y + 30)}
    parts = {"lit-background": "<p:bg/>", "lit-paragraph": '<p:txEl><p:pRg st="0" end="0"/></p:txEl>'}
    for name, part in parts.items():
        tree = Tree()
        effects = [aimed(filtered(tree, spid, "fade", ms=LENGTH), spid, part) for spid in drawn]
        yield Case(
            name, tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)])), dials=(),
            shapes="".join(shadowed(spid, *look) for spid, look in drawn.items()), samples=samples,
        )


def animated(tree, spid, name, values):
    """A `p:anim` of the property `name` that states only `values` (`from`, `to`, `by`)."""
    return (
        f'<p:anim calcmode="lin" valueType="num"{values}><p:cBhvr additive="base"><p:cTn id="{tree.id()}" dur="{LENGTH}" fill="hold"/>'
        f"{shape_target(spid)}{attr_names(name)}</p:cBhvr></p:anim>"
    )


def scaled(tree, spid, values):
    points = "".join(f'<p:{name} x="{v}" y="{v}"/>' for name, v in values)
    return (
        f'<p:animScale><p:cBhvr><p:cTn id="{tree.id()}" dur="{LENGTH}" fill="hold"/>{shape_target(spid)}</p:cBhvr>{points}'
        "</p:animScale>"
    )


def turned(tree, spid, values):
    text = tree.turn(spid, 0, LENGTH)
    return text.replace('<p:animRot by="0">', f"<p:animRot{values}>")


def unstated_starts():
    """Turns and stretches of dials that stand turned by 30 degrees, and moves of boxes, each stating
    where it ends or how far it goes and not where it starts."""
    tree = Tree()
    effects = [
        turned(tree, A, ' to="5400000"'),
        animated(tree, B, "style.rotation", ' to="90"'),
        animated(tree, C, "style.rotation", ' by="90"'),
        turned(tree, D, ' from="1200000" to="5400000"'),
        scaled(tree, E, [("to", 150000)]),
        scaled(tree, F, [("by", 50000)]),
        scaled(tree, G, [("from", 50000), ("to", 150000)]),
    ]
    main = tree.main([tree.click([tree.group([tree.effect(e) for e in effects])], auto=True)])
    dials = (A, B, C, D, E, F, G)
    yield Case("unstated-start", tree.timing(main), dials=dials, turned={spid: 30 for spid in (A, B, C, D)})
    tree = Tree()
    boxes = {40 + i: (40, 20 + 80 * i) for i in range(5)}

    def path(spid, values):
        points = "".join(f'<p:{name} x="{x}" y="0"/>' for name, x in values)
        return (
            f'<p:animMotion origin="layout"><p:cBhvr><p:cTn id="{tree.id()}" dur="{LENGTH}" fill="hold"/>{shape_target(spid)}'
            f"<p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr>{points}</p:animMotion>"
        )

    effects = [
        animated(tree, 40, "ppt_x", ' to="0.5"'), animated(tree, 41, "ppt_x", ' by="0.3"'),
        path(42, [("to", 30000)]), path(43, [("by", 30000)]), animated(tree, 44, "style.opacity", ' to="0.2"'),
    ]
    main = tree.main([tree.click([tree.group([tree.effect(e) for e in effects])], auto=True)])
    yield Case(
        "unstated-place", tree.timing(main), dials=(),
        shapes="".join(box(spid, f"box {spid}", (x, y, 60, 50), solid("FFFFFF")) for spid, (x, y) in boxes.items()),
        marks={f"box {spid}": (0, y - 10, 700, 70) for spid, (_, y) in boxes.items()}, samples={"opacity 44": (70, 365)},
    )


def stated_by():
    """Turns and stretches that state where they start and how far they go, and two behaviours on one
    property at a time."""
    tree = Tree()
    effects = [
        turned(tree, A, ' by="5400000" from="1200000"'),
        animated(tree, B, "style.rotation", ' from="20" by="90"'),
        scaled(tree, C, [("by", 150000), ("from", 50000)]),
        turned(tree, D, ' by="3600000"') + turned(tree, D, ' by="1800000"'),
        turned(tree, E, ' by="3600000"') + animated(tree, E, "style.rotation", ' from="0" to="30"'),
        scaled(tree, F, [("by", 50000)]) + scaled(tree, F, [("by", 80000)]),
        turned(tree, G, ' from="1200000" to="5400000"') + turned(tree, G, ' from="600000" to="2400000"'),
    ]
    main = tree.main([tree.click([tree.group([tree.effect(e) for e in effects])], auto=True)])
    yield Case("stated-by", tree.timing(main), dials=(A, B, C, D, E, F, G))


def accumulated():
    """Behaviours played twice that build on their last play (`accumulate="always"`), beside one that
    does not."""
    tree = Tree()
    twice = 'repeatCount="2000" dur="2000"'

    def again(text, builds=True):
        text = text.replace(f'dur="{LENGTH}"', twice)
        if not builds:
            return text
        if "<p:cBhvr " in text:
            return text.replace("<p:cBhvr ", '<p:cBhvr accumulate="always" ')
        return text.replace("<p:cBhvr>", '<p:cBhvr accumulate="always">')

    effects = [
        again(turned(tree, A, ' by="3600000"'), builds=False),
        again(turned(tree, B, ' by="3600000"')),
        again(turned(tree, C, ' by="3600000"')).replace('repeatCount="2000"', 'repeatCount="1500" autoRev="1"'),
        again(animated(tree, D, "style.rotation", ' from="0" to="60"')),
        again(scaled(tree, E, [("by", 80000)])),
        again(scaled(tree, F, [("by", 80000)]), builds=False),
        again(turned(tree, G, ' from="1200000" to="4800000"')),
    ]
    main = tree.main([tree.click([tree.group([tree.effect(e) for e in effects])], auto=True)])
    yield Case("accumulated", tree.timing(main), dials=(A, B, C, D, E, F, G))
    tree = Tree()
    boxes = {40: (40, 100), 41: (40, 200), 42: (40, 300)}
    effects = [
        again(moved(tree, 40, 0.2, 0.0), builds=False), again(moved(tree, 41, 0.2, 0.0)),
        again(animated(tree, 42, "ppt_x", ' from="0.1" to="0.3"')),
    ]
    main = tree.main([tree.click([tree.group([tree.effect(e) for e in effects])], auto=True)])
    yield Case(
        "accumulated-place", tree.timing(main), dials=(),
        shapes="".join(box(spid, f"box {spid}", (x, y, 60, 50), solid("FFFFFF")) for spid, (x, y) in boxes.items()),
        marks={f"box {spid}": (0, y - 10, 700, 70) for spid, (_, y) in boxes.items()},
    )


# Filters named without a direction, and with one they have not.
NAMES = (
    ("barn", "box", "circle", "diamond", "plus", "strips", "blinds"),
    ("checkerboard", "slide", "randombar", "wheel", "wedge", "fade(in)", "dissolve(in)"),
    ("wipe(in)", "barn(vertical)", "box(vertical)", "blinds(in)", "wheel(6)", "wheel(0)", "strips(left)"),
)
# Names in other cases and with blanks, and the directions of one filter on another.
SPELLINGS = (
    ("WIPE(Left)", "Barn(invertical)", "wipe( left )", "wipe (left)", "wipe(left", "wedge()", "fade "),
    ("wipe(fromLeft)", "slide(left)", "slide(up)", "slide(fromLeft)", "strips(leftDown)", "strips(downLeft)", "wheel(04)"),
    ("checkerboard(horizontal)", "randombar(across)", "blinds(across)", "barn(in)", "diamond(out)", "wheel(3)", "wheel(-4)"),
)
# Lists of filters with blanks beside their names and entries without one.
LISTS = ((" fade", "image; fade", "image;fade ", "nosuch(in); wipe(left)", "wipe(left);", "image;;fade", "wipe(left) ;fade"),)


def filter_names(names):
    """The filters of each row of `names` on the dials of a slide."""
    for number, row in enumerate(names):
        tree = Tree()
        dials = (A, B, C, D, E, F, G)
        effects = [filtered(tree, spid, name, ms=LENGTH) for spid, name in zip(dials, row)]
        main = tree.main([tree.click([tree.group(effects)], auto=True)])
        yield Case(f"filter-names-{number + 1}", tree.timing(main), dials=dials)


if __name__ == "__main__":
    if sys.argv[2:] == ["shadows"]:
        write([*shadows(), *parts_of_copies()], sys.argv[1])
    elif sys.argv[2:] == ["lit"]:
        write(list(lit()), sys.argv[1])
    elif sys.argv[2:] == ["names"]:
        write(list(filter_names(SPELLINGS)), sys.argv[1])
    elif sys.argv[2:] == ["lists"]:
        write(list(filter_names(LISTS)), sys.argv[1])
    else:
        write([*backgrounds(), *unstated_starts(), *stated_by(), *accumulated(), *filter_names(NAMES)], sys.argv[1])
