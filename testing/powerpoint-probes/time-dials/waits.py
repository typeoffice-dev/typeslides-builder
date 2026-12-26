"""Writes the deck of steps and sequences that wait for something rare (README.md 「Waiting inside a
step」): a sequence inside a group whose later step waits for a click, trigger sequences that a time or
the next click starts, commands that are no call to a sound, and an effect of the layout with its sound.

Usage: python3 -I waits.py <out.pptx> [<case> ...]: every case, or those named
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, BASE, C, D, E, NEXT, NS, PREV, Case, Tree, box, on_node, on_shape, shape_target, solid, write  # noqa: E402
from ends import FIRST, POSTER, add_parts, tone  # noqa: E402
from probe_deck import with_layouts  # noqa: E402

AUDIO_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio"
WAITS = '<p:cond delay="indefinite"/>'
TURN = (100, 1000)


def turned(tree, spid, begin="0", start=None, **rest):
    """An effect turning the dial `spid` by 100 degrees in a second."""
    return tree.effect(tree.turn(spid, *TURN), begin, start=start, **rest)


def inner(tree, steps, onward="", attrs='concurrent="1" nextAc="seek"', back=""):
    """A sequence inside a group: `steps` one after another, moved on by the conditions `onward`."""
    onward = f"<p:nextCondLst>{onward}</p:nextCondLst>" if onward else ""
    back = f"<p:prevCondLst>{back}</p:prevCondLst>" if back else ""
    return (
        f'<p:seq {attrs}><p:cTn id="{tree.id()}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst>'
        f"<p:childTnLst>{''.join(steps)}</p:childTnLst></p:cTn>{back}{onward}</p:seq>"
    )


def holding(tree, onward="", beside=6000, first=None, **rest):
    """A group that holds a sequence of three turns, A, B and D, the last two waiting for a click, A
    starting by `first`, beside a turn of C of `beside` ms. The sequence stands inside the effect of C:
    PowerPoint opens a tree only if each node on the level of the effects has a behaviour among its own
    children ([MS-OI29500], the note on `tnLst`)."""
    steps = [turned(tree, A, start=first), turned(tree, B, start=WAITS), turned(tree, D, start=WAITS)]
    return tree.group([tree.effect(tree.turn(C, 300, beside) + inner(tree, steps, onward, **rest))])


def waiting(name, events, onward="", auto=True, **rest):
    """A slide whose first step holds the sequence of `holding` and starts with the slide, or on a click
    where not `auto`, and whose second step turns E."""
    tree = Tree()
    clicks = [tree.click([holding(tree, onward, **rest)], auto=auto), tree.click([tree.group([turned(tree, E)])])]
    return Case(name, tree.timing(tree.main(clicks)), events=events, dials=(A, B, C, D, E))


def later(name, events, onward):
    """A slide whose first step starts with the slide and turns E, and whose second, on a click, holds the
    sequence of `holding`."""
    tree = Tree()
    clicks = [tree.click([tree.group([turned(tree, E)])], auto=True), tree.click([holding(tree, onward)])]
    return Case(name, tree.timing(tree.main(clicks)), events=events, dials=(A, B, C, D, E))


def triggered(name, events, onward):
    """A slide whose main sequence turns E on a click, beside a trigger sequence on a shape whose first
    step holds the sequence of `holding`."""
    tree = Tree()
    main = tree.main([tree.click([tree.group([turned(tree, E)])])])
    begun = tree.trigger(FIRST, [holding(tree, onward)])
    return Case(name, tree.timing(main, begun), events=events, dials=(A, B, C, D, E))


def sequences(name, starts, events, length=5000):
    """A slide whose main sequence turns C in its first step and E in its second, beside a trigger
    sequence for each condition of `starts`, turning A, B and D."""
    tree = Tree()
    main = tree.main([
        tree.click([tree.group([tree.effect(tree.turn(C, 100, 1500))])], auto=True), tree.click([tree.group([turned(tree, E)])]),
    ])
    begun = [tree.trigger(FIRST, [tree.group([turned(tree, spid)])], start=start) for spid, start in zip((A, B, D), starts)]
    return Case(name, tree.timing(main, *begun), events=events, dials=(A, B, C, D, E), length=length)


def command(tree, kind, text, spid):
    return (
        f'<p:cmd type="{kind}" cmd="{text}"><p:cBhvr><p:cTn id="{tree.id()}" dur="1000" fill="hold"/>{shape_target(spid)}'
        "</p:cBhvr></p:cmd>"
    )


def cases():
    clicked = [("onNext", 2000, A), ("onNext", 3500, A)]
    yield waiting("seq-next", clicked, NEXT)
    yield waiting("seq-both", clicked, NEXT, back=PREV, beside=500)
    yield waiting("seq-shape", [("onClick", 2000, FIRST), ("onClick", 3500, FIRST)], on_shape("onClick", FIRST))
    yield waiting("seq-none", clicked)
    # Without a recorded click the export plans the steps itself.
    yield waiting("seq-planned", [], NEXT)
    # The step that holds the sequence starts on a click; every step of the sequence waits; a click comes
    # while its first step turns; the show goes back a step; the sequence stands in a trigger sequence.
    yield waiting("seq-clicked", [("onNext", 2000, A), ("onNext", 3500, A), ("onNext", 5000, A)], NEXT, auto=False)
    yield later("seq-later", [("onNext", 2000, A), ("onNext", 3500, A), ("onNext", 5000, A)], NEXT)
    yield waiting("seq-first", clicked, NEXT, first=WAITS)
    yield waiting("seq-early", [("onNext", 500, A), ("onNext", 3500, A)], NEXT)
    yield waiting("seq-back", [("onNext", 2000, A), ("onPrev", 3500, A), ("onNext", 5000, A)], NEXT, back=PREV)
    yield triggered("seq-trigger", [("onClick", 1000, FIRST), ("onNext", 2500, A), ("onNext", 4000, A)], NEXT)
    # Sequences beside the main one started by a time, by nothing and by the next and previous clicks.
    yield sequences("started-by-time", ('<p:cond delay="0"/>', '<p:cond delay="1500"/>', WAITS), [("onNext", 3000, A)])
    yield sequences("started-by-next", (NEXT, PREV, on_node("onEnd", 5)), [("onNext", 3000, A)])
    # Commands that are no call to a sound, in effects that also turn a dial.
    tree = Tree()
    effects = [
        tree.effect(command(tree, "verb", "0", D) + tree.turn(A, *TURN), "500"),
        tree.effect(command(tree, "evt", "onend", D) + tree.turn(B, *TURN), "500"),
        tree.effect(tree.turn(C, 200, 4000)),
    ]
    yield Case("commands", tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)])), dials=(A, B, C, D), length=5000)
    # A layout whose own effect turns a shape of the layout and brings a sound.
    yield Case(
        "layout-sound", Tree().timing(), dials=(A,), layout="../slideLayouts/slideLayout2.xml", length=5000,
    )


def sounding_layout():
    """A layout with a mark that grows out of nothing at 1000 ms, its effect bringing a sound."""
    tree = Tree()
    node = tree.id()
    sound = (
        f'<p:audio><p:cMediaNode><p:cTn id="{tree.id()}" display="0" masterRel="sameClick"><p:stCondLst>{on_node("begin", node)}'
        '</p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst>'
        '</p:cTn><p:tgtEl><p:sndTgt r:embed="rIdChime" name="chime.wav"/></p:tgtEl></p:cMediaNode></p:audio>'
    )
    shown = (
        f'<p:set><p:cBhvr><p:cTn id="{tree.id()}" dur="1" fill="hold"/>{shape_target(20)}<p:attrNameLst><p:attrName>style.visibility'
        '</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>'
    )
    effect = tree.effect(shown, "1000", preset=(1, "entr", 0), after=sound, node=node)
    timing = tree.timing(tree.main([tree.click([tree.group([effect])], auto=True)]), clocked=False)
    mark = box(20, "mark", (300, 440, 60, 40), solid("202020"))
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<p:sldLayout {NS} preserve="1" userDrawn="1"><p:cSld name="Sounding"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/>'
        f"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{mark}</p:spTree></p:cSld>"
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{timing}</p:sldLayout>"
    )


if __name__ == "__main__":
    asked = sys.argv[2:]
    made = [case for case in cases() if not asked or case.name in asked]
    replace = extra = None
    if any(case.layout.endswith("slideLayout2.xml") for case in made):
        replace, parts, extra = with_layouts(
            BASE, {2: sounding_layout()}, rels={2: [("rIdChime", AUDIO_REL, "../media/chime.wav")]},
        )
        made[0].parts = parts
    made[0].media = {"chime.wav": tone(1000, 2.0), "poster.png": POSTER}
    write(made, sys.argv[1], replace=replace, extra=extra)
    add_parts(sys.argv[1], "1")
