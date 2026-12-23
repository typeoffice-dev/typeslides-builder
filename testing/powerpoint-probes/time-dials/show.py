"""Writes the deck of the slide shows played by hand (README.md 「In the show」) and reads the
pictures ../slideshow/drive.py takes of them: whether a click that ends an effect also moves the show
on, what a click on a trigger's shape does with and without `evtFilter`, and what the back key ends.

Usage: python3 -I show.py deck <out.pptx>
       python3 -I show.py read <out.json> <the driver's folder>
`deck` writes the driver's plan beside the deck as `<out>.json`; `read` prints the dials' angles in
each picture. The dials turn 5 degrees a second, since the driver waits some seconds for the
show's controls to go before it starts a slide's script.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, BUTTONS, C, CELL, CELLS, CLOCK, D, NEXT, PREV, Case, Tree, background, ends, on_shape, write  # noqa: E402

BUTTON = 20
SLOW = (300, 60000)
RIGHT, LEFT, SHOT, WAIT = {"do": "right"}, {"do": "left"}, {"do": "shot"}, {"do": "wait", "s": 1.0}


def click(spid):
    x, y, w, h = BUTTONS[spid] if spid in BUTTONS else (*CELLS[spid], *CELL)
    return {"do": "click", "shape": [x, y, w, h], "spid": str(spid)}


def after(*inputs):
    """The inputs in order, a picture a second after each."""
    return [WAIT] + [step for one in inputs for step in (one, WAIT, SHOT)]


def played(name, steps, script, sequences=None, dials=(A, B, C, D)):
    """A slide whose first step, the clock's turn beside `steps(tree)[0]`, starts with it, the others
    on the clicks of `script`."""
    tree = Tree()
    first, *later = steps(tree)
    started = tree.click([tree.group([tree.effect(tree.turn(CLOCK, *SLOW)), *first])], auto=True)
    main = tree.main([started, *(tree.click([tree.group(effects)]) for effects in later)])
    more = sequences(tree) if sequences else []
    return Case(name, tree.timing(main, *more, clocked=False), events=None, dials=dials, length=None), script


def cases():
    def turning(tree, spid, **rest):
        return tree.effect(tree.turn(spid, *SLOW), **rest)

    def clicked(spid=BUTTON):
        return ends(on_shape("onClick", spid))

    press = click(BUTTON)
    out = []
    # The click that ends A: whether the show's next step, B, starts with it; then clicks with A ended.
    out.append(played("ends", lambda t: [[turning(t, A, ending=clicked())], [turning(t, B)], [turning(t, C)]], after(press, press, press)))
    out.append(played("plain", lambda t: [[turning(t, A)], [turning(t, B)], [turning(t, C)]], after(press, press)))
    # The same on the dial itself.
    out.append(played("ends-self", lambda t: [[turning(t, A, ending=clicked(A))], [turning(t, B)]], after(click(A), click(A))))
    # An end condition of a step that has not started when the click comes.
    out.append(
        played("ends-later", lambda t: [[], [turning(t, A, ending=clicked())], [turning(t, B)], [turning(t, C)]], after(press, press, press))
    )
    # A click on a trigger's shape, its sequence written with and without evtFilter.
    for name, filtered in (("trigger-filtered", True), ("trigger-plain", False)):
        out.append(
            played(
                name,
                lambda t: [[], [turning(t, A)], [turning(t, B)]],
                after(press, press),
                lambda t, filtered=filtered: [t.trigger(BUTTON, [t.group([turning(t, C)])], filtered=filtered)],
            )
        )
    # The back key: from the step after the one that plays, and from the one that plays.
    def ended_by_back(t):
        return [
            [],
            [turning(t, A, ending=ends(PREV)), turning(t, B, ending=ends(PREV), fill="remove"), turning(t, C)],
            [turning(t, D)],
        ]

    out.append(played("back", ended_by_back, after(RIGHT, RIGHT, LEFT, RIGHT)))
    out.append(played("back-own", ended_by_back, after(RIGHT, LEFT, RIGHT)))
    out.append(played("back-first", lambda t: [[turning(t, A, ending=ends(PREV)), turning(t, B)], [turning(t, C)]], after(LEFT, RIGHT)))
    # Repeats of 2 s a play until the next click.
    def repeating(t):
        attrs = ' repeatCount="indefinite"'
        return [
            [
                t.effect(t.turn(A, 90, 2000), attrs=attrs, ending=ends(NEXT)),
                t.effect(t.turn(B, 90, 2000), attrs=attrs, ending=ends(NEXT), fill="remove"),
            ],
            [turning(t, C)],
        ]

    out.append(played("next-repeats", repeating, after(RIGHT) + [WAIT, SHOT]))
    return out


def deck(path):
    made = cases()
    write([case for case, _ in made], path)
    plan = {
        "slides": [
            {"name": case.name, "background": background(i), "dials": list(case.dials), "script": script}
            for i, (case, script) in enumerate(made)
        ]
    }
    with open(os.path.splitext(path)[0] + ".json", "w", encoding="utf-8") as f:
        json.dump(plan, f, indent=1)
        f.write("\n")


def read(plan_path, folder):
    import numpy as np
    from PIL import Image

    from read import HEIGHT, WIDTH, dial_at, rgb

    with open(plan_path, encoding="utf-8") as f:
        slides = json.load(f)["slides"]
    with open(os.path.join(folder, "show.json"), encoding="utf-8") as f:
        shown = json.load(f)
    inputs = {show["slide"]: show["inputs"] for show in shown["shows"]}
    last = None
    for frame in shown["frames"]:
        slide = slides[frame["slide"] - 1]
        if frame["slide"] != last:
            last = frame["slide"]
            print(f"== {slide['name']}: " + ", ".join(f"{i['do']} {i['at']:.2f}" for i in inputs[last]))
        with Image.open(os.path.join(folder, frame["file"])) as picture:
            pixels = np.asarray(picture.convert("RGB").resize((WIDTH, HEIGHT), Image.Resampling.BOX))
        angles = "  ".join(
            f"{name} {dial_at(pixels, spid, rgb(slide['background']))[0]:6.1f}"
            for name, spid in (("clock", CLOCK), ("A", A), ("B", B), ("C", C), ("D", D))
            if spid == CLOCK or spid in slide["dials"]
        )
        print(f"  {frame['captured_at']:6.2f}  {angles}")


if __name__ == "__main__":
    if sys.argv[1] == "deck":
        deck(sys.argv[2])
    else:
        read(sys.argv[2], sys.argv[3])
