"""Reads what is heard in a movie PowerPoint exported of a deck of media.py or waits.py: the pitches
that sound over each slide's time, told by the slide's clock.

    seek-playing     40..500: silent; 520..1510: 400; 1520..2010: 600; 2020..3010: 1600

Usage: python3 -I hear.py <movie.mp4> <deck.json> [<slide name> ...]
Needs numpy, ffmpeg and ffprobe.
"""

import json
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import CLOCK  # noqa: E402
from read import slide_time, slides  # noqa: E402

RATE = 16000
# A pitch is read in a window this long, one after each step.
WINDOW_MS, STEP_MS = 50, 10
# A pitch sounds when it is this loud, against a whole sine, and pitches this near each other are one.
LOUD, NEAR_HZ = 0.02, 25


def heard(movie):
    """The movie's sound as one channel of floats."""
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", movie, "-vn", "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"],
        check=True, capture_output=True,
    ).stdout
    return np.frombuffer(raw, np.float32)


def pitches(block):
    """The pitches of `block`, each `(Hz, loudness)`, the peaks of its spectrum."""
    window = np.hanning(len(block))
    level = np.abs(np.fft.rfft(block * window, 8 * len(block))) * 2 / window.sum()
    step = RATE / (8 * len(block))
    peak = (level[1:-1] > level[:-2]) & (level[1:-1] >= level[2:]) & (level[1:-1] > max(LOUD, level.max() / 5))
    return [((i + 1) * step, level[i + 1]) for i in np.nonzero(peak)[0]]


def main(movie, plan_path, names):
    with open(plan_path, encoding="utf-8") as f:
        plan = json.load(f)
    sound = heard(movie)
    size, step = RATE * WINDOW_MS // 1000, RATE * STEP_MS // 1000
    for name, (times, dials, _, _) in slides(movie, plan).items():
        if name == "end" or names and name not in names:
            continue
        told = slide_time(times, dials[CLOCK])
        offset = told[0] - times[0] if told is not None else -times[0]
        parts = []
        for at in range(int(times[0] * RATE / 1000), int(times[-1] * RATE / 1000), step):
            block = sound[at:at + size]
            if len(block) < size:
                break
            now = tuple(hz for hz, _ in pitches(block))
            ms = at * 1000 / RATE + WINDOW_MS / 2 + offset
            same = parts and len(parts[-1][2]) == len(now) and all(abs(a - b) < NEAR_HZ for a, b in zip(parts[-1][2], now))
            if same:
                parts[-1][1] = ms
            else:
                parts.append([ms, ms, now])
        shown = "; ".join(
            f"{a:.0f}..{b:.0f}: {' '.join(f'{hz:.0f}' for hz in now) or 'silent'}" for a, b, now in parts if b - a >= 2 * STEP_MS
        )
        print(f"{name:16} {'' if told is not None else '(by the frames) '}{shown}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
