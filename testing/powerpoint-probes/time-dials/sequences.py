"""Writes the deck of sequences whose steps do not all wait for a click (README.md 「Sequences」): steps
that start at a time, trigger sequences pressed again while they play and after they have ended, and
the values of `restart`.

Usage: python3 -I sequences.py <out.pptx>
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


if __name__ == "__main__":
    write(cases(), sys.argv[1])
