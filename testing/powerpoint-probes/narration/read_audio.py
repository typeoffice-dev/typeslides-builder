"""Reads the sound of a movie PowerPoint exported from a narration probe deck (make_deck.py): which
of the probe's tones plays in each 100 ms window, and how loud.

Usage: python3 -I read_audio.py <movie.mp4> <cases.json> [--levels]
Prints whether the movie has an audio stream, then each run of windows in which the same set of
tones sounds, with its first and last time and the clip each tone belongs to. With --levels also
prints every window's level per tone (dB below a full-scale sine), for fades. Needs ffmpeg and
ffprobe on PATH.
"""

import json
import math
import struct
import subprocess
import sys

RATE = 8000
WINDOW = RATE // 10
# A tone counts as sounding when its level is within this many dB of a full-scale sine.
PRESENT_DB = -40.0


def has_audio(movie):
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a", "-show_entries",
                          "stream=codec_name,sample_rate,channels", "-of", "csv=p=0", movie],
                         check=True, capture_output=True, text=True).stdout.strip()
    return out


def samples(movie):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", movie, "-vn", "-ac", "1", "-ar", str(RATE),
                          "-f", "s16le", "-"], check=True, capture_output=True).stdout
    return struct.unpack(f"<{len(raw) // 2}h", raw)


def level(block, freq):
    """The Goertzel power of `freq` in `block`, as dB relative to a full-scale sine."""
    k = 2 * math.cos(2 * math.pi * freq / RATE)
    s1 = s2 = 0.0
    for x in block:
        s0 = x / 32768 + k * s1 - s2
        s2, s1 = s1, s0
    power = s1 * s1 + s2 * s2 - k * s1 * s2
    amplitude = 2 * math.sqrt(max(power, 0.0)) / len(block)
    return 20 * math.log10(amplitude) if amplitude > 0 else -200.0


def main(movie, cases_json, per_window):
    tones = json.load(open(cases_json))["tones"]
    stream = has_audio(movie)
    print(f"audio stream: {stream or 'none'}")
    if not stream:
        return
    data = samples(movie)
    freqs = sorted(tones, key=float)
    rows = []
    for start in range(0, len(data) - WINDOW + 1, WINDOW):
        block = data[start:start + WINDOW]
        levels = {f: level(block, float(f)) for f in freqs}
        rows.append((start / RATE, levels))
    if per_window:
        for t, levels in rows:
            print(f"{t:7.1f} " + " ".join(f"{f}:{levels[f]:6.1f}" for f in freqs))
    run = 0
    for i in range(1, len(rows) + 1):
        now = None if i == len(rows) else {f for f in freqs if rows[i][1][f] > PRESENT_DB}
        first = {f for f in freqs if rows[run][1][f] > PRESENT_DB}
        if now != first:
            names = ", ".join(f"{f} Hz {tones[f]}" for f in sorted(first, key=float)) or "silence"
            print(f"{rows[run][0]:7.1f}-{rows[i - 1][0] + WINDOW / RATE:7.1f} s  {names}")
            run = i
    print(f"{len(rows)} windows of {WINDOW / RATE:.1f} s")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], "--levels" in sys.argv[3:])
