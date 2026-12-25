"""Prints what a movie PowerPoint exported of a deck of make_deck.py shows over its time: for each run of
frames of one look, its start and its length in ms, and at the upper left, the middle and the lower
right of the frame the name of the slide seen there, `black`, or the colour of a mixture.

Usage: python3 -I read.py <movie.mp4> <deck.json>
Needs numpy, ffmpeg and ffprobe.
"""

import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "time-dials"))

from read import frames, rgb  # noqa: E402

# The points read, in points of the 960 x 540 frame, and how wide the area averaged there is.
POINTS = ((40, 40), (480, 270), (910, 490))
SIDE = 10
# How far, in levels, a flat colour may be from the slide's own in the movie.
SAME = 6


def main(movie, plan):
    with open(plan, encoding="utf-8") as f:
        slides = [(slide["name"], rgb(slide["background"])) for slide in json.load(f)]

    def seen(colour, near):
        """The slide of that colour, the nearest in the deck's order to the slide `near` where two share one."""
        if colour.max() <= SAME:
            return "black"
        like = [i for i, (_, own) in enumerate(slides) if np.abs(own - colour).max() <= SAME]
        if like:
            return slides[min(like, key=lambda i: (i < near, abs(i - near)))][0]
        return "".join(f"{round(v):02X}" for v in colour)

    names = [name for name, _ in slides]
    last, begun, near, end = None, 0.0, 0, 0.0
    for ms, frame in frames(movie):
        now = tuple(
            seen(frame[y - SIDE // 2:y + SIDE // 2, x - SIDE // 2:x + SIDE // 2].reshape(-1, 3).mean(0), near) for x, y in POINTS
        )
        if now != last:
            if last:
                print(f"{begun:7.0f} {ms - begun:6.0f}  {'  '.join(last)}")
            last, begun = now, ms
        if now[0] == now[1] == now[2] and now[0] in names:
            near = names.index(now[0])
        end = ms
    print(f"{begun:7.0f} {end - begun:6.0f}  {'  '.join(last)}")


if __name__ == "__main__":
    main(*sys.argv[1:])
