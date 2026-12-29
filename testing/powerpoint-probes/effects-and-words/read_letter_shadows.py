"""Reads how far the shadows of make_letter_shadows.py lie from the edges of what casts them.

Usage: python3 -I read_letter_shadows.py <letter-shadows.json> <deck.pdf> <readings.json> [<first page, from 1>]
Needs pdftocairo, NumPy and Pillow. Each page is drawn at 600 dpi. What is yellow or red and stands
apart is a piece: the square and the I of a slide of letters, or its shape. Of an inner shadow, `depth`
is how far the red reaches in from each side across the middle of the piece, in points: the sum of the
shares of red from the side inwards, so that a hard one gives its distance and a soft one the place its
middle has. `soft` is how far apart the shares of 0.8 and of 0.2 of its darkest lie. Of an outer one,
`offset` is how far the right and the lower end of the I's shadow stand from those of the I, each where
half of its colour is left.
"""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

STATED, PDF, DEST = sys.argv[1:4]
FIRST = int(sys.argv[4]) if len(sys.argv) > 4 else 1
DPI = 600
PT = DPI / 72
AREA = (60, 60, 600, 290)


def page(number, folder):
    x, y, w, h = (round(v * PT) for v in AREA)
    out = Path(folder) / f"{number}"
    subprocess.run(
        ["pdftocairo", "-png", "-r", str(DPI), "-f", str(number), "-l", str(number), "-x", str(x), "-y", str(y), "-W", str(w), "-H", str(h),
         "-singlefile", PDF, str(out)],
        check=True,
    )
    return np.asarray(Image.open(f"{out}.png").convert("RGB"))


def spans(on):
    """The first and the one past the last place of each run of `on`."""
    edges = np.flatnonzero(np.diff(np.concatenate(([0], on.astype(np.int8), [0]))))
    return list(zip(edges[::2], edges[1::2]))


def pieces(rgb):
    """The boxes of what is yellow or red and stands apart from side to side."""
    inked = rgb[:, :, 2] < 128
    for left, right in spans(inked.any(axis=0)):
        if right - left >= PT / 2:
            rows = np.flatnonzero(inked[:, left:right].any(axis=1))
            yield left, rows[0], right, rows[-1] + 1


def points(value):
    return round(float(value) / PT, 3)


def soft(share):
    """How far apart the shares of 0.8 and of 0.2 of the darkest lie, going in from the side."""
    top = share.max()
    if top < 0.05:
        return 0.0
    start = int(share.argmax())
    past = [np.flatnonzero(share[start:] < part * top) for part in (0.8, 0.2)]
    return points(past[1][0] - past[0][0]) if all(len(p) for p in past) else None


def inner(rgb, box):
    left, top, right, bottom = box
    red = 1 - rgb[top:bottom, left:right, 1] / 255
    height, width = red.shape
    row = red[height * 2 // 5 : height * 3 // 5].mean(axis=0)
    column = red[:, width * 2 // 5 : width * 3 // 5].mean(axis=1)
    sides = {
        "left": row[: width // 2],
        "right": row[::-1][: width // 2],
        "top": column[: height // 2],
        "bottom": column[::-1][: height // 2],
    }
    return {
        "size": [points(width), points(height)],
        "depth": {side: points(share.sum()) for side, share in sides.items()},
        "darkest": {side: round(float(share.max()), 3) for side, share in sides.items()},
        "soft": {side: soft(share) for side, share in sides.items()},
    }


def end(line):
    """Where the last of `line` falls to half of its largest share, between the middles of two places."""
    half = line.max() / 2
    last = int(np.flatnonzero(line >= half)[-1])
    return last + (line[last] - half) / (line[last] - line[last + 1])


def outer(rgb):
    ink = 1 - rgb[:, :, 2] / 255
    yellow = np.clip(rgb[:, :, 1] / 255 - (1 - ink), 0, None)
    left, right = spans((yellow > 0.5).any(axis=0))[-1]
    top, bottom = spans((yellow[:, left:right] > 0.5).any(axis=1))[0]
    row = slice(top + (bottom - top) * 2 // 5, top + (bottom - top) * 3 // 5)
    across = [plane[row].mean(axis=0) for plane in (yellow, ink)]
    # The column through the I that its shadow reaches as well.
    column = slice(right - max(2, (right - left) // 5), right - 1)
    down = [plane[:, column].mean(axis=1) for plane in (yellow, ink)]
    return [points(end(shadow) - end(own)) for own, shadow in (across, down)]


def main():
    stated = json.loads(Path(STATED).read_text())
    readings = []
    with tempfile.TemporaryDirectory() as folder:
        for i, case in enumerate(stated):
            rgb = page(FIRST + i, folder)
            if case["kind"] == "outer":
                readings.append({**case, "offset": outer(rgb)})
            else:
                readings.append({**case, "pieces": [inner(rgb, box) for box in pieces(rgb)]})
    Path(DEST).write_text("[\n" + ",\n".join(json.dumps(r) for r in readings) + "\n]\n")
    print(f"wrote {len(readings)} slides")


if __name__ == "__main__":
    main()
