"""Names the transition PowerPoint drew for each `p:random` slide of the picks movie by the nearest
transition of the choices movie.

Usage: python3 -I read.py <work dir> <readings.json> [<picks movie>...]
(the picks movies default to picks.mp4; each further movie of picks.pptx adds its transitions)

Both movies are decoded at 64 x 36 (ffmpeg). A frame is steady when it shows one slide: the
choices movie's first frame (the red slide) or its first bluer frame the next frame repeats (the
blue slide); the frames between two steady runs are a transition. Each
frame of a transition is turned so that the slide it leaves is red, and the transition is sampled
at eight even points of its run; a transition with no frames between the slides is a plain cut.
Each picks transition takes the choice whose samples lie nearest (mean absolute difference over
the samples), and the reading keeps the nearest and the second nearest distance.
"""

import json
import os
import subprocess
import sys

W, H = 64, 36
SAMPLES = 8


def frames(movie):
    proc = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-i", movie, "-vf", f"scale={W}:{H}:flags=area", "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], stdout=subprocess.PIPE)
    size = W * H * 3
    out = []
    while True:
        data = proc.stdout.read(size)
        if len(data) < size:
            break
        out.append(data)
    proc.wait()
    return out


def near(a, b):
    """Whether two frames differ by less than 3 levels a channel on average."""
    return sum(abs(x - y) for x, y in zip(a, b)) < 3 * len(a)


def bluish(frame):
    return sum(frame[2::3]) > sum(frame[0::3])


def references(fs):
    """The red slide (the first frame) and the blue slide: the first frame bluer than red that
    the frame after it repeats."""
    blue = next(f for f, g in zip(fs, fs[1:]) if bluish(f) and near(f, g))
    return fs[0], blue


def transitions(movie, steady=None):
    """Each transition between two steady runs: (from colour, frames between). `steady` gives the
    red and the blue slide's frames; without it they are read from this movie."""
    fs = frames(movie)
    red, blue = steady or references(fs)
    states = ["red" if near(f, red) else "blue" if near(f, blue) else None for f in fs]
    out = []
    i = 0
    while i < len(fs) and states[i] is None:
        i += 1
    while i < len(fs):
        here = states[i]
        j = i
        while j < len(fs) and states[j] == here:
            j += 1
        k = j
        while k < len(fs) and states[k] is None:
            k += 1
        if k >= len(fs):
            break
        if states[k] != here:
            out.append((here, fs[j:k]))
        i = k
    return out


def turned(frame, leaving):
    """The frame with the slide it leaves made red, as floats 0..1."""
    v = [x / 255 for x in frame]
    if leaving == "blue":
        for i in range(0, len(v), 3):
            v[i], v[i + 2] = v[i + 2], v[i]
    return v


def samples(leaving, run):
    if not run:
        return None
    picked = [run[min(len(run) - 1, int((s + 0.5) * len(run) / SAMPLES))] for s in range(SAMPLES)]
    return [turned(f, leaving) for f in picked]


def distance(a, b):
    if a is None or b is None:
        return 0.0 if a is None and b is None else 1.0
    total = sum(abs(x - y) for fa, fb in zip(a, b) for x, y in zip(fa, fb))
    return total / (SAMPLES * W * H * 3)


def main():
    work, out = sys.argv[1], sys.argv[2]
    names = json.load(open(os.path.join(work, "choices.json")))
    # Every movie is of the same two slides: the steady frames read from the choices movie name
    # the steady frames of each picks movie.
    steady = references(frames(os.path.join(work, "choices.mp4")))
    choices = transitions(os.path.join(work, "choices.mp4"), steady)
    movies = sys.argv[3:] or ["picks.mp4"]
    picks = [t for m in movies for t in transitions(os.path.join(work, m), steady)]
    if len(choices) != len(names):
        print(f"choices: {len(choices)} transitions read for {len(names)} slides", file=sys.stderr)
    reference = [(name, samples(leaving, run), len(run)) for name, (leaving, run) in zip(names, choices)]
    readings = []
    for leaving, run in picks:
        s = samples(leaving, run)
        ranked = sorted((distance(s, ref), name) for name, ref, _ in reference)
        readings.append({"frames": len(run), "nearest": ranked[0][1], "distance": round(ranked[0][0], 4),
                         "second": ranked[1][1], "second_distance": round(ranked[1][0], 4)})
    json.dump({"choice_frames": {n: c for n, _, c in reference}, "picks": readings}, open(out, "w"), indent=1)
    for i, r in enumerate(readings, start=1):
        print(i, r["nearest"], r["distance"], r["second"], r["second_distance"], r["frames"])


main()
