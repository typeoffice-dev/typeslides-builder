"""Reads a movie PowerPoint exported from the playback probe deck (make_deck.py) frame by frame and
prints, per frame, its presentation time and what it shows: the slide named by the background
pixel at (8, 8) or `mix` while a transition blends two, and the samples the cases read (the
centre of each of the three shape boxes, and the white share of the middle box's row).

Usage: python3 -I read_movie.py <movie.mp4> <deck.json> [--frames]
Without --frames prints the spans: each run of frames showing one state, with its first and last
time. Needs ffprobe and ffmpeg on PATH.
"""

import json
import subprocess
import sys

W, H = 1920, 1080
PT = W / 960  # pixels per point


def frame_times(movie):
    out = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "frame=best_effort_timestamp_time",
         "-of", "csv=p=0", movie], check=True, capture_output=True, text=True).stdout
    return [float(line.strip().rstrip(",")) for line in out.splitlines() if line.strip()]


def frames(movie):
    proc = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-i", movie, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        stdout=subprocess.PIPE)
    size = W * H * 3
    while True:
        data = proc.stdout.read(size)
        if len(data) < size:
            break
        yield data
    proc.wait()


def pixel(data, x, y):
    i = (y * W + x) * 3
    return data[i], data[i + 1], data[i + 2]


def near(a, b, tol=40):
    return all(abs(p - q) <= tol for p, q in zip(a, b))


def hexrgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def describe(data, backgrounds):
    corner = pixel(data, 8, 8)
    slide = "mix"
    for i, bg in enumerate(backgrounds):
        if near(corner, hexrgb(bg)):
            slide = str(i + 1)
    # Box centres: left (80..280 pt), middle (380..580), right (680..880), all at y 170..370.
    y = int(270 * PT)
    samples = [pixel(data, int(x * PT), y) for x in (180, 480, 780)]
    # The middle row's white share across the slide's width (fly-in and wipe positions).
    row = [pixel(data, x, y) for x in range(0, W, 4)]
    white = [i * 4 for i, p in enumerate(row) if min(p) > 200]
    span = f"{round(white[0] / PT)}-{round(white[-1] / PT)}pt" if white else "-"
    return slide, ["%02x%02x%02x" % s for s in samples], span


def main(movie, deck_json, per_frame):
    backgrounds = json.load(open(deck_json))["backgrounds"]
    times = frame_times(movie)
    rows = []
    for t, data in zip(times, frames(movie)):
        slide, samples, span = describe(data, backgrounds)
        rows.append((t, slide, samples, span))
    if per_frame:
        for t, slide, samples, span in rows:
            print(f"{t:8.3f} slide {slide:>3} boxes {' '.join(samples)} white {span}")
        return
    start = 0
    for i in range(1, len(rows) + 1):
        if i == len(rows) or rows[i][1:] != rows[start][1:]:
            t0, slide, samples, span = rows[start]
            print(f"{t0:8.3f}-{rows[i - 1][0]:8.3f} ({i - start:3} frames) slide {slide:>3} "
                  f"boxes {' '.join(samples)} white {span}")
            start = i
    print(f"{len(rows)} frames, {len(times)} timestamps")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], "--frames" in sys.argv[3:])
