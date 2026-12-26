"""Writes a deck that times transitions from outside them (README.md): every slide holds two dials of
../time-dials, one turned by the slide's own first step and one by a recorded click, so the dials of
the slide before a transition stop when it starts and those of the slide after it start when it ends.

Usage: python3 -I make_deck.py <out.pptx> spans|options|lengths
- `spans`: each transition of the playback VRT decks once, 2 s long, between slides of 1 s;
- `options`: the same of the deck of the PowerPoint 2010 transitions' other options;
- `lengths`: fades, wipes and pushes of 500 to 1700 ms between slides of 700 to 1300 ms, whose times
  are no whole number of the movie's frames.
Beside the deck a JSON file names each slide, its background, the transition into it, that one's
length and the slide's.
"""

import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "time-dials"))

from dials import A, Case, Tree, background, write  # noqa: E402

VRT = os.path.join(HERE, "..", "..", "vrt", "playback", "make_deck.py")


def vrt_decks():
    """The module that writes the playback VRT's decks."""
    spec = importlib.util.spec_from_file_location("vrt_decks", VRT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def spans(vrt):
    """`(transition, its length, the slide's length)` for each transition of the VRT's decks but the
    random ones, those without a length and the morph, which would morph the dials."""
    decks = (*vrt.TRANSITIONS, *vrt.MEASURES, *vrt.SHAPED, *vrt.P14, *vrt.PRESETS, *vrt.PRESETS_MIRRORED)
    bodies = [body for _, body in decks]
    bodies += [body for *_, body in (*vrt.EFFECTS, *vrt.FILTERS)]
    kept = {vrt.transition_name(body): body for body in bodies if body}
    return [(body, 2000, 1000) for name, body in kept.items() if name.split("(")[0] not in ("random", "cut")]


def options(vrt):
    return [(body, 2000, 1000) for _, body in vrt.P14_OPTIONS]


def lengths():
    bodies = ("<p:fade/>", '<p:wipe dir="r"/>', "<p:fade/>", '<p:push dir="u"/>')
    times = ((500, 700), (750, 1000), (1000, 1234), (1010, 850), (1300, 1111), (1700, 1300), (1000, 1000), (990, 990))
    return [(bodies[i % len(bodies)], *times[i % len(times)]) for i in range(24)]


def main(path, mode):
    vrt = vrt_decks()
    cases = []
    written = {"spans": lambda: spans(vrt), "options": lambda: options(vrt), "lengths": lengths}
    for i, (body, ms, stays) in enumerate([("", 0, 1000), *written[mode]()]):
        tree = Tree()
        main_sequence = tree.main([tree.click([tree.one(A)], auto=True)])
        name = vrt.transition_name(body) if body else "start"
        cases.append(Case(f"{i} {name}", tree.timing(main_sequence), dials=(A,), length=stays, transition=(body, ms)))
    write(cases, path)
    plan = [
        {"name": case.name, "background": background(i), "transition_ms": case.transition[1], "length_ms": case.length}
        for i, case in enumerate(cases)
    ]
    with open(os.path.splitext(path)[0] + ".json", "w", encoding="utf-8") as f:
        json.dump(plan, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
