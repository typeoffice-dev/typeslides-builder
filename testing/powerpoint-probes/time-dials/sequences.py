"""Writes the deck of sequences whose steps do not all wait for a click (README.md 「Sequences」): steps
that start at a time, trigger sequences pressed again while they play and after they have ended, and
the values of `restart`.

Usage: python3 -I sequences.py <out.pptx> [moves]
With `moves` the deck holds next and previous clicks on the main sequence: while a step plays, after it
has ended and before the first one, with each value of `concurrent`, `nextAc` and `prevAc`.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, C, D, E, Case, Tree, on_shape, write  # noqa: E402

BUTTONS = (20, 21, 22, 23)
DIALS = (A, B, C, D)
RESTARTS = ("always", "whenNotActive", "never", "")


def step(tree, spid, begin, ms=1000, degrees=100):
    """A click step turning the dial `spid`, starting `begin` ms after the step before it, or at the
    next click for `indefinite`."""
    return tree.container(tree.one(spid, degrees=degrees, ms=ms), begin)


def timed_steps():
    """Steps that state a time, in the main sequence and in a trigger sequence pressed twice."""
    begins = ((B, "0"), (C, "500"), (D, "indefinite"), (E, "0"))
    tree = Tree()
    main = tree.main([tree.click([tree.one(A, degrees=100, ms=1000)], auto=True), *(step(tree, *b) for b in begins)])
    yield Case("timed-steps", tree.timing(main), dials=(A, B, C, D, E))
    tree = Tree()
    trigger = tree.trigger(BUTTONS[0], [], clicks=[step(tree, A, "0"), *(step(tree, *b) for b in begins)])
    events = [("onClick", 100, BUTTONS[0]), ("onClick", 5000, BUTTONS[0])]
    yield Case("timed-steps-trigger", tree.timing(trigger), events=events, dials=(A, B, C, D, E))


def pressed():
    """Trigger sequences of each `restart` pressed while they play, and after they have ended: of one
    step, of two that wait for a click each."""
    for name, times in (("during", (500, 1000, 4000)), ("after", (500, 2500, 4500))):
        tree = Tree()
        sequences = [
            tree.trigger(button, [tree.one(spid, degrees=100, ms=1000)], restart=restart)
            for button, spid, restart in zip(BUTTONS, DIALS, RESTARTS)
        ]
        events = [("onClick", ms, button) for ms in times for button in BUTTONS]
        yield Case(f"pressed-{name}", tree.timing(*sequences), events=events, dials=DIALS)
        tree = Tree()
        sequences = [
            tree.trigger(
                button, [], restart=restart,
                clicks=[step(tree, spid, "0", 1000, 100), step(tree, spid, "indefinite", 500, 25)],
            )
            for button, spid, restart in zip(BUTTONS, DIALS, RESTARTS)
        ]
        presses = (*times, times[-1] + 1000, times[-1] + 2000)
        events = [("onClick", ms, button) for ms in presses for button in BUTTONS]
        yield Case(f"pressed-{name}-two", tree.timing(*sequences), events=events, dials=DIALS)


def children():
    """Children of a `p:par` beside the main sequence that a click on a shape starts, of each
    `restart`, pressed while they play and after they have ended."""
    tree = Tree()
    body = ""
    for button, spid, restart in zip(BUTTONS, DIALS, RESTARTS):
        attrs = f' restart="{restart}"' if restart else ""
        body += tree.container(tree.one(spid, degrees=100, ms=1000), start=on_shape("onClick", button), attrs=attrs)
    events = [("onClick", ms, button) for ms in (500, 1000, 4000) for button in BUTTONS]
    main = tree.main([tree.click([tree.one(E, degrees=300, ms=6000)], auto=True)])
    yield Case("pressed-children", tree.timing(main, tree.container(body)), events=events, dials=(*DIALS, E))


def cases():
    return [*timed_steps(), *pressed(), *children()]


def moved(name, events, *steps, auto=True, acts='concurrent="1" nextAc="seek"', beside=()):
    """A slide whose main sequence turns a dial a step, each of `steps` `(begin, degrees, ms)` or the
    attributes of its effect as well; the first step starts with the slide if `auto`."""
    tree = Tree()
    clicks = []
    for i, (spid, (begin, degrees, ms, *attrs)) in enumerate(zip((A, B, C, D), steps)):
        group = tree.group([tree.effect(tree.turn(spid, degrees, ms), attrs="".join(attrs))])
        clicks.append(tree.click([group], auto=auto) if i == 0 else tree.container(group, begin))
    main = tree.main(clicks, acts=acts)
    records = [(f"on{kind}", ms, A) for kind, ms in events if isinstance(kind, str)]
    records += [("onClick", ms, button) for button, ms in events if isinstance(button, int)]
    sequences = [
        tree.trigger(button, [], clicks=[tree.container(tree.one(spid, degrees=d, ms=ms)) for spid, d, ms in pressed_steps])
        for button, pressed_steps in beside
    ]
    dials = (*DIALS[: len(steps)], *(spid for _, pressed_steps in beside for spid, _, _ in pressed_steps))
    return Case(name, tree.timing(main, *sequences), events=records, dials=dials)


def moves():
    """Next and previous clicks on the main sequence."""
    wait = "indefinite"
    long = (("0", 150, 3000), (wait, 100, 2000), (wait, 100, 1000))
    during = (("Next", 1000), ("Next", 2000), ("Next", 4000))
    for name, acts in (
        ("next-during", 'concurrent="1" nextAc="seek"'), ("next-during-none", 'concurrent="1" nextAc="none"'),
        ("next-during-alone", 'concurrent="0" nextAc="seek"'), ("next-during-plain", 'concurrent="0" nextAc="none"'),
        ("next-during-unstated", ""),
    ):
        yield moved(name, during, *long, acts=acts)
    short = (("0", 100, 1000), (wait, 100, 2000), (wait, 100, 1000))
    yield moved("back-during", (("Next", 1500), ("Prev", 2500), ("Next", 3500), ("Next", 6000)), *short)
    quick = (("0", 50, 500), (wait, 50, 500), (wait, 50, 500), (wait, 50, 500))
    yield moved("back-after", (("Next", 1500), ("Prev", 3000), ("Next", 4000), ("Next", 5500)), *quick[:3])
    yield moved("back-two", (("Next", 1000), ("Next", 2000), ("Prev", 3000), ("Prev", 3500), ("Next", 4500), ("Next", 5500)), *quick)
    yield moved("back-first", (("Prev", 1000), ("Next", 2000), ("Prev", 4000), ("Prev", 4500)), *quick[:3], auto=False)
    endless = (("0", 100, 1000, ' repeatCount="indefinite"'), (wait, 100, 1000), (wait, 100, 1000))
    yield moved("back-endless", (("Next", 1500), ("Prev", 3200), ("Next", 4500)), *endless)
    pressed_steps = ((D, 150, 3000), (E, 100, 1000))
    events = ((20, 500), ("Next", 1500), ("Prev", 2500), (20, 4500))
    yield moved("back-trigger", events, *short, beside=((20, pressed_steps),))
    timed = (("0", 50, 500), ("0", 50, 500), ("500", 50, 500), (wait, 50, 500))
    for name, act in (("back-timed", ""), ("back-timed-skip", ' prevAc="skipTimed"')):
        yield moved(name, (("Next", 3000), ("Prev", 4000), ("Prev", 5000)), *timed, acts='concurrent="1" nextAc="seek"' + act)


if __name__ == "__main__":
    write(list(moves()) if sys.argv[2:] == ["moves"] else cases(), sys.argv[1])
