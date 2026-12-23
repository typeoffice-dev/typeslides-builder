"""Writes the deck of exclusive groups (`p:excl`, README.md 「Exclusive groups」): two or three steps of
one group beside the main sequence, turning the dials A and B (and D), while the dial C turns in the
main sequence. The same steps in a `p:par` stand on the slide after.

Usage: python3 -I exclusive.py <out.pptx> [again]
With `again` the deck holds clicks on steps that have played already: while another step keeps the
group playing, and in a group of `dur="indefinite"` with nothing playing.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, C, D, E, F, G, Case, Tree, on_shape, write  # noqa: E402

FIRST, SECOND, THIRD, FOURTH = 20, 21, 22, 23


def slide(name, kind, steps, events=(), attrs="", fill="hold", dials=(A, B, C), start=None):
    """A slide whose group of `kind` holds `steps`: `(dial, begin or conditions, length, keywords of
    the step)` each, the main sequence turning the dial C."""
    tree = Tree()
    main = tree.main([tree.click([tree.one(C)], auto=True)])
    body = ""
    for spid, begin, length, rest in steps:
        conds = {"start": begin} if begin.startswith("<") else {"begin": begin}
        effect = tree.group([tree.effect(tree.turn(spid, length / 20, length), fill=rest.get("fill", "hold"))])
        body += tree.container(effect, **conds, **rest)
    group = tree.container(body, attrs=attrs, fill=fill, kind=kind, start=start)
    return Case(name, tree.timing(main, group), events=list(events), dials=dials)


def cases():
    out = []
    timed = [(A, "500", 4000, {}), (B, "1500", 2000, {})]
    clicked = [(A, on_shape("onClick", FIRST), 4000, {}), (B, on_shape("onClick", SECOND), 1500, {})]
    clicks = [("onClick", 1000, FIRST), ("onClick", 2000, SECOND)]
    for kind in ("excl", "par"):
        # B starts while A turns: whether A stops, waits for B or goes on.
        out.append(slide(f"{kind}-timed", kind, timed))
        out.append(slide(f"{kind}-clicks", kind, clicked, clicks))
        # A pressed again after B.
        out.append(slide(f"{kind}-again", kind, clicked, [*clicks, ("onClick", 4000, FIRST)]))
        # A pressed again after it ended by itself, and while B turns.
        short = [(A, on_shape("onClick", FIRST), 1000, {}), (B, on_shape("onClick", SECOND), 1500, {})]
        presses = [("onClick", 500, FIRST), ("onClick", 2500, FIRST), ("onClick", 4000, SECOND), ("onClick", 4500, FIRST)]
        out.append(slide(f"{kind}-twice", kind, short, presses))
        # Each step removed at its end, and each frozen.
        for fill in ("remove", "freeze"):
            steps = [(spid, begin, length, {"fill": fill}) for spid, begin, length, _ in clicked]
            out.append(slide(f"{kind}-{fill}", kind, steps, clicks))
        # Three steps, the third while the second plays.
        steps = [*clicked, (D, on_shape("onClick", THIRD), 1000, {})]
        out.append(slide(f"{kind}-three", kind, steps, [*clicks, ("onClick", 2500, THIRD)], dials=(A, B, C, D)))
        # The group started late, and with no length of its own stated.
        out.append(slide(f"{kind}-late", kind, timed, start='<p:cond delay="1000"/>'))
        out.append(slide(f"{kind}-indefinite", kind, clicked, clicks, attrs=' dur="indefinite"'))
    return out


def again():
    """Clicks on steps that have played: A while B turns, A and B in a group that states no end, and
    steps of each `restart` while a longer one keeps the group playing."""
    clicked = [(A, on_shape("onClick", FIRST), 4000, {}), (B, on_shape("onClick", SECOND), 3000, {})]
    short = [(A, on_shape("onClick", FIRST), 1000, {}), (B, on_shape("onClick", SECOND), 1000, {})]
    for kind in ("excl", "par"):
        presses = [("onClick", 1000, FIRST), ("onClick", 2000, SECOND), ("onClick", 3000, FIRST)]
        yield slide(f"{kind}-back", kind, clicked, presses)
        presses = [("onClick", 500, FIRST), ("onClick", 2500, FIRST), ("onClick", 4000, SECOND), ("onClick", 5500, FIRST)]
        yield slide(f"{kind}-open", kind, short, presses, attrs=' dur="indefinite"')
        # A step that ended by itself, started again while another plays.
        steps = [(A, on_shape("onClick", FIRST), 1000, {}), (B, on_shape("onClick", SECOND), 4000, {})]
        presses = [("onClick", 500, FIRST), ("onClick", 2000, SECOND), ("onClick", 3500, FIRST)]
        yield slide(f"{kind}-ended", kind, steps, presses)
    for name, attrs in (("restarts", ""), ("restarts-open", ' dur="indefinite"')):
        stated = zip((A, B, E, F), (FIRST, SECOND, THIRD, FOURTH), ("always", "whenNotActive", "never", ""))
        steps = [
            (spid, on_shape("onClick", button), 1000, {"attrs": f' restart="{restart}"' if restart else ""})
            for spid, button, restart in stated
        ]
        if not attrs:
            steps.append((G, "0", 6000, {}))
        presses = [("onClick", ms, button) for ms in (500, 1000, 3500) for button in (FIRST, SECOND, THIRD, FOURTH)]
        yield slide(name, "par", steps, presses, attrs=attrs, dials=(A, B, C, E, F, G))


if __name__ == "__main__":
    write(list(again()) if sys.argv[2:] == ["again"] else cases(), sys.argv[1])
