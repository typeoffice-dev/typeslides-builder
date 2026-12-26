"""Reads a movie PowerPoint exported of a deck of make_deck.py: when each transition starts and ends,
by the dials of the slides around it, and when the frame shows it doing so (README.md).

Usage: python3 -I read.py <movie.mp4> <deck.json> [--spans <out.json>] [--rows]
Prints for each transition its start and end in the movie's ms, the time between them, where in its
stated length the frame first and last changes, and the frames' places: the times since the start of
the frames that show it. The time between the dials is about 110 ms longer than the stated length,
whatever that is, and the transition stands in its middle, so the shares count from half of the rest.
The change is what the reference tool sees (`testing/reference/src/playback.rs`):
thumbnails of 8 by 8 pixel means, past DETECT levels from the still slide on either side.
`--spans` writes the shares into a file by the transition's name, beside those of transitions another
deck held; `--rows` prints each fade's frames, their time since its start and the share of the incoming
slide they show. Needs numpy, ffmpeg and ffprobe.
"""

import json
import math
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "time-dials"))

from dials import A, BUTTONS, CELL, CELLS, CLOCK, CLOCK_AT, CLOCK_MS, CLOCK_TURN  # noqa: E402
from read import HEIGHT, WIDTH, dial_at, frames, rgb  # noqa: E402

# The reference tool's thumbnail cell in a frame half the movie's size, and its thresholds.
SIDE = 4
STILL, DETECT = 2, 4
# How many frames in a row hold still on a slide that is at rest: a transition that settles slowly
# changes less than STILL from one frame to the next before it ends.
REST = 15


def thumbnail(frame):
    """The frame's cell means."""
    cells = frame.reshape(HEIGHT // SIDE, SIDE, WIDTH // SIDE, SIDE, 3)
    return cells.mean(axis=(1, 3))


def outside_dials():
    """The thumbnail cells no dial touches."""
    keep = np.ones((HEIGHT // SIDE, WIDTH // SIDE), bool)
    for spid in (A, CLOCK):
        x, y = CELLS[spid]
        keep[y // SIDE:(y + CELL[1]) // SIDE + 1, x // SIDE:(x + CELL[0]) // SIDE + 1] = False
    return keep


def stopped(times, angles):
    """The movie's time a dial that turned to a stop stopped at: where its line reaches the angle it
    rests at."""
    angles = np.array(angles)
    times = np.array(times)
    rest = np.median(angles[-4:]) if len(angles) > 6 else angles[-1]
    turning = (angles > 2) & (angles < rest - 1.5)
    if turning.sum() < 5:
        return math.nan
    slope, at0 = np.polyfit(times[turning], angles[turning], 1)
    return (rest - at0) / slope


def started(times, angles):
    """The movie's time a dial's line leaves 0 at."""
    angles, times = np.array(angles), np.array(times)
    turning = (angles > 2) & (angles < angles.max() - 2)
    if turning.sum() < 5:
        return math.nan
    slope, at0 = np.polyfit(times[turning], angles[turning], 1)
    return -at0 / slope


def main(args):
    rows = "--rows" in args
    args = [a for a in args if a != "--rows"]
    spans_path = None
    if "--spans" in args:
        at = args.index("--spans")
        spans_path = args[at + 1]
        del args[at:at + 2]
    movie, plan_path = args
    with open(plan_path, encoding="utf-8") as f:
        plan = json.load(f)
    backs = [rgb(entry["background"]) for entry in plan]
    keep = outside_dials()
    # The still slide as PowerPoint drew it: the frame that has held still long enough on its background.
    at = -1
    stills = [None] * len(plan)
    seen = [([], [], []) for _ in plan]
    between = [[] for _ in plan]
    last = None
    held = 0
    for ms, frame in frames(movie):
        small = thumbnail(frame)
        quiet = last is not None and abs(small - last)[keep].max() <= STILL
        held = held + 1 if quiet else 0
        last = small
        following = at + 1
        if following < len(plan) and held >= REST:
            corners = np.array([small[y, x] for y in (1, -2) for x in (1, -2)])
            if abs(corners - backs[following]).max() <= 6:
                at = following
                stills[at] = small
                # The frames that led up to it and show the slide as it rests are the slide's; its
                # dials may still be coming in with the slide there, so they are not read.
                lead = between[at]
                first = len(lead)
                while first and abs(lead[first - 1][1] - small)[keep].max() <= DETECT:
                    first -= 1
                for earlier, _ in lead[first:]:
                    for kept, value in zip(seen[at], (earlier, math.nan, math.nan)):
                        kept.append(value)
                del lead[first:]
        if at >= 0 and abs(small - stills[at])[keep].max() <= DETECT:
            times, first, second = seen[at]
            times.append(ms)
            first.append(dial_at(frame, A, backs[at])[0])
            second.append(dial_at(frame, CLOCK, backs[at])[0])
        elif at + 1 < len(plan):
            between[at + 1].append((ms, small))
    spans = {}
    for i in range(1, len(plan)):
        times, first, _ = seen[i - 1]
        after, second, clock = seen[i]
        moving = [(ms, small) for ms, small in between[i]]
        begun = stopped(times, np.nan_to_num(first))
        ended = started(after, np.nan_to_num(second))
        by_click = started(after, np.nan_to_num(clock)) - CLOCK_AT
        # The frames before the slide was known still are the slide's when they show it.
        inside = [(ms, small) for ms, small in moving if stills[i] is None or abs(small - stills[i])[keep].max() > DETECT]
        name = plan[i]["name"]
        if not inside or math.isnan(begun) or math.isnan(ended):
            print(f"{name}: not read ({len(times)} still frames before, {len(moving)} between, {len(after)} after)")
            continue
        all_ms = sorted(times + [ms for ms, _ in moving] + after)
        before = max(ms for ms in all_ms if ms < inside[0][0])
        behind = min(ms for ms in all_ms if ms > inside[-1][0])
        length, stated = ended - begun, plan[i]["transition_ms"]
        first_ms = begun + (length - stated) / 2
        shown = tuple(
            min(max((sum(pair) / 2 - first_ms) / stated, 0.0), 1.0)
            for pair in ((before, inside[0][0]), (inside[-1][0], behind))
        )
        spans.setdefault(name.split(" ", 1)[1], []).append(shown)
        print(
            f"{name}: {begun:.0f}..{ended:.0f} ms ({by_click:.0f} by the click), {length:.0f} for {stated}, "
            f"shown {shown[0]:.3f}..{shown[1]:.3f}, first frames at "
            + " ".join(f"{ms - begun:.0f}" for ms in all_ms if begun - 40 < ms < begun + 110)
        )
        if rows and name.split(" ", 1)[1] == "fade":
            a, b = stills[i - 1][keep].mean(axis=0), stills[i][keep].mean(axis=0)
            for ms, small in moving:
                share = ((small[keep].mean(axis=0) - a) @ (b - a)) / ((b - a) @ (b - a))
                print(f"    {ms - begun:7.1f}  {share:.4f}  {math.acos(max(-1, min(1, 1 - 2 * share))) / math.pi * stated:.1f}")
    if spans_path:
        kept = {}
        if os.path.exists(spans_path):
            with open(spans_path, encoding="utf-8") as f:
                kept = json.load(f)
        for name, found in spans.items():
            kept[name] = [round(float(np.mean([s[k] for s in found])), 3) for k in (0, 1)]
        with open(spans_path, "w", encoding="utf-8") as f:
            json.dump(dict(sorted(kept.items())), f, indent=1)
            f.write("\n")


if __name__ == "__main__":
    main(sys.argv[1:])
