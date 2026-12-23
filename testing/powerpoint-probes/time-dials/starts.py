"""Writes the deck of start conditions that wait for an event (`p:stCondLst`, README.md 「Start
conditions」): nodes inside a step of the main sequence that a click on a shape, the next click, media
or another node starts.

Usage: python3 -I starts.py <out.pptx>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, C, D, NEXT, PREV, Case, Tree, on_node, on_shape, write  # noqa: E402
from ends import FIRST, SECOND, SOUND, bookmark, media_node, play, sound_case, stop_sounds  # noqa: E402
from ends import add_parts  # noqa: E402

TURN = (100, 2000)


def step(name, effects, events, dials=(A, B, C), later=()):
    """A slide whose first step, which starts with the slide, holds the effects `effects(tree)`, and
    further sequences `later`."""
    tree = Tree()
    group = tree.group(effects(tree))
    main = tree.main([tree.click([group], auto=True)])
    return Case(name, tree.timing(main, *(build(tree) for build in later)), events=events, dials=dials)


def turned(tree, spid, start, degrees=TURN[0], ms=TURN[1], **rest):
    """An effect turning the dial `spid`, started by the condition `start`."""
    return tree.effect(tree.turn(spid, degrees, ms), start=start, **rest)


def call(tree, command):
    """The behaviour that sends the sound `command`."""
    return (
        f'<p:cmd type="call" cmd="{command}"><p:cBhvr><p:cTn id="{tree.id()}" dur="1" fill="hold"/>'
        f'<p:tgtEl><p:spTgt spid="{SOUND}"/></p:tgtEl></p:cBhvr></p:cmd>'
    )


def cases():
    first, late = on_shape("onClick", FIRST), on_shape("onClick", SECOND, 500)
    # Two effects a shape's click starts beside one that plays 6 s, and beside one that has ended.
    clicks = [("onClick", 1500, FIRST), ("onClick", 2000, SECOND)]
    for name, ms in (("click-long", 6000), ("click-short", 1000)):
        yield step(
            name, lambda tree, ms=ms: [turned(tree, A, first), turned(tree, B, late), turned(tree, C, None, ms / 20, ms)], clicks,
        )
    # The same with nothing else in the step.
    yield step("click-alone", lambda tree: [turned(tree, A, first), turned(tree, B, late)], clicks, dials=(A, B))
    # Pressed again while the effect plays, and after it.
    yield step(
        "click-again",
        lambda tree: [
            turned(tree, A, first), turned(tree, B, first, attrs=' restart="whenNotActive"'),
            turned(tree, D, first, attrs=' restart="never"'), turned(tree, C, None, 300, 6000),
        ],
        [("onClick", ms, FIRST) for ms in (500, 1500, 4000)], dials=(A, B, C, D),
    )
    # The behaviour, and the group of the step, waiting for the click.
    def levels(tree):
        behaviour = tree.effect(tree.turn(A, *TURN, conds=f"<p:stCondLst>{first}</p:stCondLst>"))
        return [behaviour, turned(tree, C, None, 300, 6000)]

    tree = Tree()
    groups = [tree.group(levels(tree)), tree.group([tree.effect(tree.turn(B, *TURN))], start=first)]
    main = tree.main([tree.click(groups, auto=True)])
    yield Case("click-levels", tree.timing(main), events=clicks, dials=(A, B, C))
    # The next click and the previous one, with a step after and without.
    for name, more in (("next", False), ("next-step", True)):
        tree = Tree()
        effects = [turned(tree, A, NEXT), turned(tree, B, PREV), turned(tree, C, None, 300, 6000)]
        steps = [tree.click([tree.group(effects)], auto=True)]
        if more:
            steps.append(tree.click([tree.one(D, degrees=100, ms=1000)]))
        yield Case(
            name, tree.timing(tree.main(steps)), events=[("onNext", 2000, A)], dials=(A, B, C, D) if more else (A, B, C),
        )
    # The pointer's other events.
    events = [("onDblClick", 1000, FIRST), ("onMouseOver", 1500, SECOND), ("onMouseOut", 2000, SECOND)]
    yield step(
        "pointer",
        lambda tree: [
            turned(tree, A, on_shape("onDblClick", FIRST)), turned(tree, B, on_shape("onMouseOver", SECOND)),
            turned(tree, D, on_shape("onMouseOut", SECOND)), turned(tree, C, None, 300, 6000),
        ],
        events, dials=(A, B, C, D),
    )
    # A node written after the ones that wait for its beginning and its end, in the same group.
    for name, begin, end in (("node-later", "begin", "end"), ("node-later-on", "onBegin", "onEnd")):
        tree = Tree()
        node = tree.id()
        effects = [
            turned(tree, A, on_node(end, node)), turned(tree, B, on_node(begin, node, 500)),
            tree.effect(tree.turn(C, 50, 1000), "1500", node=node),
        ]
        yield Case(name, tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)])))
    # A node of a trigger sequence, beside an effect that keeps the step playing.
    tree = Tree()
    node = tree.id()
    effects = [turned(tree, A, on_node("begin", node)), turned(tree, B, on_node("end", node)), turned(tree, D, None, 300, 6000)]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    trigger = tree.trigger(FIRST, [tree.group([tree.effect(tree.turn(C, 50, 1000), node=node)])])
    yield Case("node-in-trigger", tree.timing(main, trigger), events=[("onClick", 2000, FIRST)], dials=(A, B, C, D))
    # A sound played at 1000 ms, its bookmark 1500 ms into it: its beginning, the bookmark, its end.
    tree = Tree()
    node = tree.id()
    effects = [
        play(tree, 1000, 4000), turned(tree, A, on_node("begin", node)), turned(tree, B, bookmark("mark")),
        turned(tree, C, on_node("end", node), 100, 1000), turned(tree, D, None, 300, 6000),
    ]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    case = sound_case("sound", tree.timing(main, media=media_node(node)), 4.0, marks='<p14:bmk name="mark" time="1500"/>')
    case.dials = (A, B, C, D)
    yield case
    # Trigger sequences waiting for the end of a sound: one that plays out at 2000 ms, and one a
    # command stops at 2000 ms.
    for name, seconds, stopped in (("sound-out", 1.5, False), ("sound-stop", 4.0, True)):
        tree = Tree()
        node = tree.id()
        effects = [play(tree, 500, int(seconds * 1000)), turned(tree, D, None, 300, 6000)]
        if stopped:
            effects.append(tree.effect(call(tree, "stop"), "2000", preset=(3, "mediacall", 0)))
        waits = [(A, on_shape("onStopAudio", SOUND)), (B, on_node("end", node)), (C, on_shape("onEnd", SOUND))]
        later = [tree.trigger(SOUND, [tree.group([tree.effect(tree.turn(dial, *TURN))])], start=start) for dial, start in waits]
        main = tree.main([tree.click([tree.group(effects)], auto=True)])
        case = sound_case(name, tree.timing(main, *later, media=media_node(node)), seconds)
        case.dials = (A, B, C, D)
        yield case
    # A sound PowerPoint's 「재생 중지: 클릭할 때」 ends: the events that end its node, and an effect
    # that stops the sounds playing.
    clicked = ("onNext", "onPrev", "onStopAudio")
    for name, stops, events, silenced in (
        ("sound-next", clicked, [("onNext", 2000, A)], False),
        ("sound-prev", clicked, [("onPrev", 2000, A)], False),
        ("sound-kept", ("onStopAudio",), [("onNext", 2000, A)], False),
        ("sound-silenced", ("onStopAudio",), [], True),
    ):
        tree = Tree()
        node = tree.id()
        effects = [play(tree, 500, 4000), turned(tree, A, on_node("end", node)), turned(tree, D, None, 300, 6000)]
        if silenced:
            effects.append(stop_sounds(tree, 2000))
        steps = [tree.click([tree.group(effects)], auto=True), tree.click([tree.one(B, degrees=100, ms=1000)])]
        case = sound_case(name, tree.timing(tree.main(steps), media=media_node(node, stops)), 4.0, events=events)
        case.dials = (A, B, C, D)
        yield case


if __name__ == "__main__":
    write(list(cases()), sys.argv[1])
    add_parts(sys.argv[1], "1")
