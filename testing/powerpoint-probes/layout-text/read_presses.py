"""Reads a show of a deck of make_deck.py that ../slideshow/record.py recorded with `--press`: which
paragraphs each press brings and takes, how long after it, and how long their fades last.

Usage: python3 -I read_presses.py <movie.mp4> <record.json> <deck.json> [<slide name> ...]

A line a slide, its presses in turn, the paragraphs numbered from 0 (`t` the title), an exit written
with a minus:

    first-level-flat: at once t | 0 +20 | 1 +18 | 2 +21, -0 +520..1010

`+20` is the ms from the press to the paragraph's first change, `..` the end of its fade. What shows
before the first press stands first. Needs numpy, ffmpeg and ffprobe.
"""

import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "time-dials"))

from read import slides  # noqa: E402

# How much of a paragraph's full colour counts as nothing and as all of it.
NOTHING, WHOLE = 0.08, 0.92


def changes(times, colours):
    """When the band goes from nothing to its whole colour and back: `(comes, first ms, last ms)`, and
    whether it shows in the first frame."""
    colours = np.array(colours)
    # The empty band is the background, which is the darkest any of them is.
    level = colours.sum(axis=1)
    low, high = level.min(), level.max()
    if high - low < 30:
        return None
    share = (level - low) / (high - low)
    out = []
    here = share[0] > 0.5
    begin = None
    for i in range(1, len(share)):
        if begin is None and (share[i] < WHOLE if here else share[i] > NOTHING):
            begin = i
        if begin is not None and (share[i] < NOTHING if here else share[i] > WHOLE):
            out.append((not here, times[begin], times[i]))
            here, begin = not here, None
    return share[0] > 0.5, out


def main(args):
    movie, record_path, plan_path, *only = args
    with open(record_path, encoding="utf-8") as f:
        record = json.load(f)
    with open(plan_path, encoding="utf-8") as f:
        plan = json.load(f)
    first, last = record["slides"]
    plan = plan[first - 1:last]
    read = slides(movie, [*plan, {"name": "end", "background": "000000", "dials": [], "samples": {}}])
    pressed = [s * 1000 for s in record["pressed_s"]]
    for entry in plan:
        name = entry["name"]
        if only and name not in only:
            continue
        if name not in read:
            print(f"{name}: no frame")
            continue
        times, _, colours, _ = read[name]
        presses = [p for p in pressed if times[0] < p <= times[-1]]
        said = [[] for _ in range(len(presses) + 1)]
        for band, values in colours.items():
            label = band.replace("paragraph ", "").replace("title", "t")
            found = changes(times, values)
            if found is None:
                said[0].append(f"{label}?")
                continue
            shown, moved = found
            if shown:
                said[0].append(label)
            for comes, begins, ends in moved:
                k = sum(p <= begins for p in presses)
                since = presses[k - 1] if k else times[0]
                fade = f"..{ends - since:.0f}" if ends - begins > 60 else ""
                said[k].append(f"{'' if comes else '-'}{label} +{begins - since:.0f}{fade}")
        print(f"{name}: at once {', '.join(said[0]) or 'nothing'}" + "".join(f" | {', '.join(s) or 'nothing'}" for s in said[1:]))


if __name__ == "__main__":
    main(sys.argv[1:])
