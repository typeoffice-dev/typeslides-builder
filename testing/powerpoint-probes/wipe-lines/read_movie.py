"""Reads the movie PowerPoint exported from the wipe-lines deck (make_deck.py): per slide, the box
the dark pixels of the shape cover in each frame, so how the wipe reveals a line, a vertical line,
a point and a box is read from the first frame the shape shows to the last.

Usage: python3 -I read_movie.py <movie.mp4> <deck.json> [--frames]
Prints per slide the span of the shape's box as it grows: the time, the box in points
(x0-x1 and y0-y1) and the dark pixel count. Needs ffprobe and ffmpeg on PATH.
"""

import json
import sys

HERE = __import__("os").path.dirname(__import__("os").path.abspath(__file__))
sys.path.insert(0, __import__("os").path.join(HERE, "..", "playback"))
import read_movie as movie  # noqa: E402

W, H, PT = movie.W, movie.H, movie.PT


def slide_of(data, backgrounds):
    corner = movie.pixel(data, 8, 8)
    best = None
    for i, bg in enumerate(backgrounds):
        d = sum(abs(a - b) for a, b in zip(corner, movie.hexrgb(bg)))
        if best is None or d < best[0]:
            best = (d, i)
    return best[1] if best[0] < 60 else None


def dark_box(data):
    """The box in points that the dark pixels cover and how many there are."""
    x0 = y0 = None
    x1 = y1 = -1
    count = 0
    for y in range(0, H, 2):
        row = data[y * W * 3:(y + 1) * W * 3]
        for x in range(0, W, 2):
            if row[x * 3] < 60 and row[x * 3 + 1] < 60 and row[x * 3 + 2] < 60:
                count += 1
                x0 = x if x0 is None or x < x0 else x0
                y0 = y if y0 is None or y < y0 else y0
                x1, y1 = max(x1, x), max(y1, y)
    if count == 0:
        return None, 0
    return (round(x0 / PT), round(x1 / PT), round(y0 / PT), round(y1 / PT)), count


def main(path, deck_json, per_frame):
    deck = json.load(open(deck_json))
    names, backgrounds = deck["slides"], deck["backgrounds"]
    times = movie.frame_times(path)
    last = {}
    first = {}
    for t, data in zip(times, movie.frames(path)):
        index = slide_of(data, backgrounds)
        if index is None:
            continue
        box, count = dark_box(data)
        first.setdefault(index, t)
        key = (box, count)
        if per_frame:
            print(f"{t:8.3f} {names[index]:>12} box {box} dark {count}")
        elif last.get(index) != key:
            print(f"{t - first[index]:6.3f}s {names[index]:>12} box {box} dark {count}")
            last[index] = key


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], "--frames" in sys.argv[3:])
