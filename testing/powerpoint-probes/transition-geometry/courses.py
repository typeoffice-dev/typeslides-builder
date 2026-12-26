"""Reads how far the moving slide has gone in the cover, the pull and the comb of the `classic` movie
(README.md 「Courses」): the edge between the two slides along a strip of 16 rows or columns, to under a
pixel, since the greater of green and blue names the slide.

Usage: python3 -I courses.py <classic.mp4> <classic.json>
Prints for each cover and pull the ease that lies nearest to its way by least squares, the part of its
length it runs over and the numbers of the CSS `cubic-bezier`, with how far the readings lie from it; and
for each band of a comb the start and the length of its even speeding up. Needs numpy, scipy and ffmpeg.
"""

import json
import re
import subprocess
import sys

import numpy as np
from scipy.optimize import least_squares

SIZE = (1920, 1080)
STRIP = 16
# The movie takes this much longer over each transition than the deck says, and starts it so much late.
LATE_MS, LONGER_MS = 15, 88
# A corner pull is over at this share of its length.
CORNER_PULL = 23 / 47
# Where the search for an ease starts: from, to, x1, y1, x2, y2; and how far it goes.
STARTS = ((0, 1, 0.5, 0, 0.5, 1), (0, 0.9, 0.6, 0.2, 0.2, 1), (0.05, 1, 0.4, 0.5, 0.3, 1))
LOWEST, HIGHEST = (-0.3, 0.5, 0, -1, 0, -1), (0.4, 1.4, 1, 2, 1, 2)
# The strips a course is read along: `x` a row of pixels, `y` a column, each at a pixel where the moving
# slide passes.
TOP, BOTTOM, LEFT, RIGHT = 8, 1056, 8, 1896
STRIPS = {
    "cover-l": (("x", TOP),), "cover-u": (("y", LEFT),), "pull-l": (("x", TOP),), "pull-u": (("y", LEFT),),
    "cover-ld": (("x", TOP), ("y", RIGHT)), "cover-ru": (("x", BOTTOM), ("y", LEFT)),
    "pull-ld": (("x", BOTTOM), ("y", LEFT)), "pull-ru": (("x", TOP), ("y", RIGHT)),
}
COMBS = {"comb-horz": ("x", 7), "comb-vert": ("y", 10)}


def starts(plan):
    """When each transition of the movie starts, in ms, and how long the deck says it takes."""
    at, seen, out = 0, 0, {}
    for entry in plan:
        if entry["transition_ms"]:
            out[entry["name"]] = (at + LATE_MS + LONGER_MS * seen, entry["transition_ms"])
            seen += 1
        at += entry["transition_ms"] + entry["rest_ms"]
    return out


def edge(levels):
    """How much of a strip the incoming slide takes, whose level is negative: the place between two
    pixels by their levels."""
    under = levels < 0
    changes = np.flatnonzero(under[1:] != under[:-1])
    if len(changes) != 1:
        return under.mean()
    i = changes[0]
    a, b = abs(levels[i]), abs(levels[i + 1])
    cut = i + 0.5 + a / (a + b)
    return (len(levels) - cut if under[-1] else cut) / len(levels)


def course(movie, start, length, axis, at):
    """The share of the strip the incoming slide takes, by the progress of the transition."""
    w, h = (SIZE[0], STRIP) if axis == "x" else (STRIP, SIZE[1])
    x, y = (0, at) if axis == "x" else (at, 0)
    begin = start / 1000 - 0.25
    run = subprocess.run(
        ["ffmpeg", "-hide_banner", "-ss", f"{begin:.3f}", "-i", movie, "-t", f"{length / 1000 + 0.6:.3f}", "-fps_mode", "passthrough",
         "-vf", f"crop={w}:{h}:{x}:{y},scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int,showinfo",
         "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        check=True, capture_output=True,
    )
    times = np.array([float(t) for t in re.findall(r"pts_time:\s*([\d.]+)", run.stderr.decode())]) * 1000 + begin * 1000
    pixels = np.frombuffer(run.stdout, np.uint8).reshape(-1, h, w, 3).astype(np.float32).mean(1 if axis == "x" else 2)
    levels = pixels[..., 1] - pixels[..., 2]
    levels *= np.sign(levels[2].mean())
    shares = np.array([edge(row) for row in levels])
    kept = min(len(times), len(shares))
    return (times[:kept] - start) / length, shares[:kept]


def eased(ease, u):
    """The share of the way done at `u` on the CSS timing curve of `ease` between its two ends."""
    start, end, x1, y1, x2, y2 = ease
    s = np.linspace(0, 1, 2001)
    r = 1 - s
    x, y = (3 * r * r * s * a + 3 * r * s * s * b + s**3 for a, b in ((x1, x2), (y1, y2)))
    return np.interp(np.clip((u - start) / (end - start), 0, 1), x, y)


def fitted(u, share):
    """The ease nearest to the readings while the edge is on the slide, and how far they lie from it."""
    on = (share > 0.0012) & (share < 0.9988)
    found = min((least_squares(lambda e: eased(e, u[on]) - share[on], start, bounds=(LOWEST, HIGHEST)) for start in STARTS), key=lambda r: r.cost)
    return found.x, np.sqrt(np.mean(found.fun**2)), np.abs(found.fun).max()


def main(movie, plan):
    with open(plan, encoding="utf-8") as f:
        at = starts(json.load(f))
    np.set_printoptions(precision=4, suppress=True, linewidth=110)
    for name, strips in STRIPS.items():
        span = CORNER_PULL if name in ("pull-ld", "pull-ru") else 1.0
        for axis, pixel in strips:
            u, share = course(movie, *at[name], axis, pixel)
            ease, mean, most = fitted(u / span, share)
            print(f"{name} {axis}: {ease}, left over {mean:.4f}, at most {most:.4f}")
    for name, (axis, bands) in COMBS.items():
        for band in range(bands):
            along = SIZE[1] if axis == "x" else SIZE[0]
            u, share = course(movie, *at[name], axis, int(along * (band + 0.5) / bands - STRIP / 2) // 2 * 2)
            on = (share > 0.002) & (share < 0.998)
            a, b, c = np.polyfit(u[on], share[on], 2)
            left = np.sqrt(np.mean((np.polyval((a, b, c), u[on]) - share[on]) ** 2))
            print(f"{name} band {band}: from rest at {-b / 2 / a:.4f} for {a ** -0.5:.4f}, left over {left:.5f}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
