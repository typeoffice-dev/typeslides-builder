"""Writes the deck of end conditions (`p:endCondLst`, README.md 「End conditions」): each slide's dials
turn 50 degrees a second from the slide's start until the event the slide records.

Usage: python3 -I ends.py <out.pptx>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "narration"), os.path.join(HERE, "..")]

from dials import A, B, C, D, E, Case, NEXT, PREV, Tree, ends, on_node, on_shape, write  # noqa: E402
from make_deck import POSTER, add_parts, audio_pic, audio_rels, tone  # noqa: E402
from probe_deck import IMAGE_REL  # noqa: E402

# When most events come, and the buttons they press.
AT = 2500
FIRST, SECOND, THIRD = 20, 21, 22
# The sound object of the media slides, and where it stands.
SOUND = 30
SOUND_BOX = (20, 440, 40, 40)
ON_STOP = '<p:cond evt="onStopAudio" delay="{delay}"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>'


def bookmark(name, delay=0):
    return (
        f'<p:cond evt="onMediaBookmark" delay="{delay}"><p:tgtEl>'
        f'<p14:bmkTgt spid="{SOUND}" bmkName="{name}"/></p:tgtEl></p:cond>'
    )


def dial_effects(tree, *variants):
    """An effect on each of the first dials, each variant the effect's keywords."""
    return [tree.effect(tree.turn(spid), **variant) for spid, variant in zip((A, B, C), variants)]


def in_main(name, variants, events, **case):
    """A slide whose dials turn in the main sequence's first step, which starts with the slide."""
    tree = Tree()
    main = tree.main([tree.click([tree.group(dial_effects(tree, *variants))], auto=True)])
    return Case(name, tree.timing(main), events=events, **case)


def in_triggers(name, variants, events, start=100, **case):
    """A slide whose dials turn in a trigger sequence of their own each, all started by a click
    recorded `start` ms into the slide."""
    tree = Tree()
    sequences = [
        tree.trigger(button, [tree.group([tree.effect(tree.turn(spid), **variant)])])
        for button, spid, variant in zip((FIRST, SECOND, THIRD), (A, B, C), variants)
    ]
    clicks = [("onClick", start, button) for button in (FIRST, SECOND, THIRD)]
    return Case(name, tree.timing(*sequences), events=[*clicks, *events], **case)


def media_node(node, stops=("onStopAudio",)):
    """The sound's media node, as PowerPoint writes it beside the main sequence, ended by the events
    `stops` of the slide."""
    conds = "".join(f'<p:cond evt="{evt}" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>' for evt in stops)
    return (
        f'<p:audio><p:cMediaNode vol="80000"><p:cTn id="{node}" fill="hold" display="0"><p:stCondLst>'
        f'<p:cond delay="indefinite"/></p:stCondLst><p:endCondLst>{conds}</p:endCondLst></p:cTn><p:tgtEl>'
        f'<p:spTgt spid="{SOUND}"/></p:tgtEl></p:cMediaNode></p:audio>'
    )


def play(tree, begin, ms):
    """The effect that plays the sound `begin` ms into its group, for `ms`."""
    command = (
        f'<p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{tree.id()}" dur="{ms}" fill="hold"/>'
        f'<p:tgtEl><p:spTgt spid="{SOUND}"/></p:tgtEl></p:cBhvr></p:cmd>'
    )
    return tree.effect(command, str(begin), preset=(1, "mediacall", 0))


def stop_sounds(tree, begin):
    """An effect with 「이전 소리 중지」 `begin` ms into its group: a turn of the third dial."""
    node = tree.id()
    command = (
        '<p:cmd type="evt" cmd="onstopaudio"><p:cBhvr><p:cTn display="0" masterRel="sameClick"><p:stCondLst>'
        f"{on_node('begin', node)}</p:stCondLst></p:cTn><p:tgtEl><p:sldTgt/></p:tgtEl></p:cBhvr></p:cmd>"
    )
    return tree.effect(tree.turn(C, 100, 2000), str(begin), node=node, after=command)


def sound_case(name, timing, seconds, marks="", events=()):
    """A slide with a sound object of `seconds`, its bookmarks `marks`."""
    media = f"<p14:bmkLst>{marks}</p14:bmkLst>" if marks else ""
    return Case(
        name,
        timing,
        events=list(events),
        shapes=audio_pic(SOUND, "tone", SOUND_BOX, media_body=media),
        rels=(*audio_rels(SOUND, f"tone{seconds}.wav"), ("rIdPoster", IMAGE_REL, "../media/poster.png")),
        media={f"tone{seconds}.wav": tone(440, seconds), "poster.png": POSTER},
    )


def cases():
    out = []
    # The next click, which is known, on an effect, a removed effect and a plain one.
    out.append(in_main("next", [{"ending": ends(NEXT)}, {"ending": ends(NEXT), "fill": "remove"}, {}], [("onNext", AT, A)]))
    out.append(
        in_triggers("next-in-trigger", [{"ending": ends(NEXT)}, {"ending": ends(NEXT), "fill": "remove"}, {}], [("onNext", AT, A)])
    )
    out.append(in_main("prev", [{"ending": ends(PREV)}, {"ending": ends(PREV), "fill": "remove"}, {}], [("onPrev", AT, A)]))
    out.append(
        in_triggers("prev-in-trigger", [{"ending": ends(PREV)}, {"ending": ends(PREV), "fill": "remove"}, {}], [("onPrev", AT, A)])
    )
    # A click on a shape: held, removed, and half a second after it.
    clicked = on_shape("onClick", FIRST)
    late = on_shape("onClick", FIRST, 500)
    variants = [{"ending": ends(clicked)}, {"ending": ends(clicked), "fill": "remove"}, {"ending": ends(late)}]
    out.append(in_main("click", variants, [("onClick", AT, FIRST)]))
    # Clicks on the dials themselves, one of them not ended by it.
    variants = [{"ending": ends(on_shape("onClick", A))}, {}, {"ending": ends(on_shape("onClick", C))}]
    out.append(in_main("click-self", variants, [("onClick", AT, A), ("onClick", AT + 500, B), ("onClick", AT + 1000, C)]))
    # The end condition on a group, on the behaviour, and on a click step.
    tree = Tree()
    group = tree.group([tree.effect(tree.turn(A))], ending=ends(clicked))
    behaviour = tree.group([tree.effect(tree.turn(B, conds=ends(clicked)))])
    main = tree.main([tree.click([group, behaviour], auto=True)])
    step = tree.container(tree.one(C), ending=ends(clicked))
    trigger = tree.trigger(SECOND, [], clicks=[step])
    out.append(
        Case("click-levels", tree.timing(main, trigger), events=[("onClick", 100, SECOND), ("onClick", AT, FIRST)])
    )
    # A shape whose click both starts a sequence and ends an effect.
    variants = [{"ending": ends(on_shape("onClick", SECOND))}, {}, {}]
    out.append(
        in_triggers("click-trigger", variants, [("onClick", AT, SECOND), ("onClick", AT + 1000, THIRD)])
    )
    # The pointer's other events.
    variants = [
        {"ending": ends(on_shape("onDblClick", FIRST))},
        {"ending": ends(on_shape("onMouseOver", SECOND))},
        {"ending": ends(on_shape("onMouseOut", THIRD))},
    ]
    events = [("onDblClick", 2000, FIRST), ("onMouseOver", 2500, SECOND), ("onMouseOut", 3000, THIRD)]
    out.append(in_main("pointer", variants, events))
    # 「이전 소리 중지」 as the event.
    tree = Tree()
    effects = [
        tree.effect(tree.turn(A), ending=ends(ON_STOP.format(delay=0))),
        tree.effect(tree.turn(B), ending=ends(ON_STOP.format(delay=500)), fill="remove"),
        stop_sounds(tree, AT),
    ]
    out.append(Case("stop-audio", tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)]))))
    # A sound that plays out at 2500 ms: its node's end, its shape's onStopAudio, the slide's.
    tree = Tree()
    node = tree.id()
    stopped = on_shape("onStopAudio", SOUND)
    effects = [
        play(tree, 500, 2000),
        tree.effect(tree.turn(A), ending=ends(on_node("end", node))),
        tree.effect(tree.turn(B), ending=ends(stopped)),
        tree.effect(tree.turn(C), ending=ends(ON_STOP.format(delay=0))),
    ]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    out.append(sound_case("sound-end", tree.timing(main, media=media_node(node)), 2.0))
    # A sound begun and stopped by recorded media events.
    tree = Tree()
    node = tree.id()
    effects = [
        tree.effect(tree.turn(A), ending=ends(on_node("begin", node, 500))),
        tree.effect(tree.turn(B), ending=ends(on_node("end", node))),
        tree.effect(tree.turn(C), ending=ends(stopped)),
    ]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    out.append(
        sound_case(
            "sound-events", tree.timing(main, media=media_node(node)), 4.0,
            events=[("playEvt", 1000, SOUND), ("stopEvt", AT, SOUND)],
        )
    )
    # A bookmark 1500 ms into a sound played at 1000 ms: held, removed, and half a second after it.
    tree = Tree()
    node = tree.id()
    effects = [
        play(tree, 1000, 4000),
        tree.effect(tree.turn(A), ending=ends(bookmark("mark"))),
        tree.effect(tree.turn(B), ending=ends(bookmark("mark")), fill="remove"),
        tree.effect(tree.turn(C), ending=ends(bookmark("mark", 500))),
    ]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    out.append(
        sound_case("bookmark", tree.timing(main, media=media_node(node)), 4.0, marks='<p14:bmk name="mark" time="1500"/>')
    )
    # Another node, later in the tree: its end, and half a second after its beginning.
    for name, begin, end in (("node-later", "begin", "end"), ("node-later-on", "onBegin", "onEnd")):
        tree = Tree()
        node = tree.id()
        effects = [
            tree.effect(tree.turn(A), ending=ends(on_node(end, node))),
            tree.effect(tree.turn(B), ending=ends(on_node(begin, node, 500))),
            tree.effect(tree.turn(C, 50, 1000), "1500", node=node),
        ]
        out.append(Case(name, tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)]))))
    # A node of a trigger sequence, begun by a recorded click.
    tree = Tree()
    node = tree.id()
    effects = [
        tree.effect(tree.turn(A), ending=ends(on_node("begin", node))),
        tree.effect(tree.turn(B), ending=ends(on_node("end", node))),
    ]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    trigger = tree.trigger(FIRST, [tree.group([tree.effect(tree.turn(C, 50, 1000), node=node)])])
    out.append(Case("node-in-trigger", tree.timing(main, trigger), events=[("onClick", 2000, FIRST)]))
    # Two conditions, the earlier of which ends the node, and one that comes before the node starts.
    both = ends(clicked, on_shape("onClick", SECOND))
    variants = [
        {"ending": both},
        {"ending": ends(on_shape("onClick", THIRD)), "begin": "2000"},
        {"ending": ends(clicked, '<p:cond delay="3500"/>')},
    ]
    events = [("onClick", 1000, THIRD), ("onClick", AT, SECOND), ("onClick", 4500, FIRST)]
    out.append(in_main("several", variants, events))
    # A repeat until the next click, and one until a shape's click.
    tree = Tree()
    effects = [
        tree.effect(tree.turn(A, 100, 1000), attrs=' repeatCount="indefinite"', ending=ends(NEXT)),
        tree.effect(tree.turn(B, 100, 1000), attrs=' repeatCount="indefinite"', ending=ends(clicked)),
        tree.effect(tree.turn(C, 100, 1000), attrs=' repeatCount="indefinite"', ending=ends(NEXT), fill="remove"),
    ]
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    out.append(Case("repeats", tree.timing(main), events=[("onNext", 2600, A), ("onClick", 3700, FIRST)]))
    # What the steps after leave of a repeat without an end, of a long play and of a repeat until the
    # next click, and a click that ends a repeat of a step already passed.
    endless = {"attrs": ' repeatCount="indefinite"'}
    for name, variants, events in (
        ("steps", [endless, {}, {**endless, "ending": ends(NEXT)}], [("onNext", 2600, A), ("onNext", 4600, A)]),
        (
            "click-past", [{**endless, "ending": ends(clicked)}, endless, {**endless, "ending": ends(clicked), "fill": "remove"}],
            [("onNext", 1600, A), ("onClick", 2600, FIRST), ("onNext", 4600, A)],
        ),
    ):
        tree = Tree()
        turns = [(A, 100, 1000), (B, *((300, 6000) if name == "steps" else (100, 1000))), (C, 100, 1000)]
        effects = [tree.effect(tree.turn(*turn), **variant) for turn, variant in zip(turns, variants)]
        first = tree.click([tree.group(effects)], auto=True)
        later = [tree.click([tree.group([tree.effect(tree.turn(spid, 100, 2000))])]) for spid in (D, E)]
        out.append(Case(name, tree.timing(tree.main([first, *later])), events=events, dials=(A, B, C, D, E)))
    return out


def main(path):
    write(cases(), path)
    add_parts(path, "1")


if __name__ == "__main__":
    main(sys.argv[1])
