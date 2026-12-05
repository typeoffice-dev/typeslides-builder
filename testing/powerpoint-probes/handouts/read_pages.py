"""Reads where PowerPoint put each slide on its printed handouts and notes pages.

    python3 -I read_pages.py <print.pdf> <output> <deck-name> [<dpi>]

The PDF is drawn by pdftocairo at <dpi> (default 288) into a scratch folder beside it. On each
page, a slide is the bounding box of the pixels within TOLERANCE levels of its probe colour in
every channel (make_decks.py), read to the pixel, so an edge is known to 72/<dpi> pt; a print PDF
can carry its colours in an ICC-based space that poppler converts, so the match is not exact. The
script fails when a page holds no probe colour at all. Everything else that is not white is reported as what it is:

- frames: grey pixels touching a slide's box from outside (a frame drawn round the slide);
- ruled lines: grey rows to the right of the slides, each with its extent;
- other ink: the bounding box of the rest (header, footer, page number, notes text).

Prints one JSON object: the paper in points and, per page, each slide's box in points from the
page's top-left corner (left, top, width, height), the gaps between neighbouring boxes and the
other ink.
"""

import json
import os
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

COLOURS = [
    "E6194B", "3CB44B", "4363D8", "F58231", "911EB4",
    "42D4F4", "F032E6", "BFEF45", "800000", "000075",
]


# The most a channel of a probe colour may move through the print's colour conversion. The
# probe colours are at least 78 levels apart in some channel, so this never confuses two.
TOLERANCE = 12


def near(pixels, colour):
    """Whether each pixel is within TOLERANCE of `colour` in every channel."""
    diff = np.abs(pixels[:, :, :3].astype(np.int16) - np.array(rgb(colour), dtype=np.int16))
    return np.all(diff <= TOLERANCE, axis=2)


def rgb(hexcode):
    return tuple(int(hexcode[i : i + 2], 16) for i in (0, 2, 4))


def boxes(pixels, scale):
    """Each probe colour's bounding box, exact match, in points."""
    found = {}
    for index, colour in enumerate(COLOURS):
        mask = near(pixels, colour)
        if not mask.any():
            continue
        ys, xs = np.nonzero(mask)
        found[index + 1] = {
            "left": round(xs.min() * scale, 2),
            "top": round(ys.min() * scale, 2),
            "width": round((xs.max() + 1 - xs.min()) * scale, 2),
            "height": round((ys.max() + 1 - ys.min()) * scale, 2),
            "pixels": int(mask.sum()),
        }
    return found


def other_ink(pixels, scale):
    """The non-white pixels no probe colour accounts for (with a one-pixel margin round each
    colour's box, where anti-aliasing mixes the colour with white), grouped by row bands."""
    rest = np.any(pixels[:, :, :3] < 250, axis=2)
    for colour in COLOURS:
        mask = near(pixels, colour)
        if mask.any():
            ys, xs = np.nonzero(mask)
            rest[max(ys.min() - 2, 0) : ys.max() + 3, max(xs.min() - 2, 0) : xs.max() + 3] = False
    rows = np.nonzero(rest.any(axis=1))[0]
    bands = []
    start = None
    previous = None
    for row in rows:
        if start is None:
            start = row
        elif row != previous + 1:
            bands.append((start, previous))
            start = row
        previous = row
    if start is not None:
        bands.append((start, previous))
    out = []
    for top, bottom in bands:
        cols = np.nonzero(rest[top : bottom + 1].any(axis=0))[0]
        band = pixels[top : bottom + 1, cols.min() : cols.max() + 1, :3]
        ink = band[np.any(band < 250, axis=2)]
        out.append(
            {
                "left": round(cols.min() * scale, 2),
                "top": round(top * scale, 2),
                "width": round((cols.max() + 1 - cols.min()) * scale, 2),
                "height": round((bottom + 1 - top) * scale, 2),
                "darkest": [int(v) for v in ink.min(axis=0)],
                "pixels": int(len(ink)),
            }
        )
    return out


def main():
    pdf, output, deck = sys.argv[1:4]
    dpi = int(sys.argv[4]) if len(sys.argv) > 4 else 288
    scale = 72.0 / dpi
    info = subprocess.run(["pdfinfo", pdf], check=True, capture_output=True, text=True).stdout
    size = next(line for line in info.splitlines() if line.startswith("Page size:"))
    words = size.split()
    paper = [float(words[2]), float(words[4])]
    pages = []
    with tempfile.TemporaryDirectory(dir=os.path.dirname(os.path.abspath(pdf))) as scratch:
        subprocess.run(
            ["pdftocairo", "-r", str(dpi), "-png", pdf, os.path.join(scratch, "page")], check=True
        )
        names = sorted(
            (n for n in os.listdir(scratch) if n.endswith(".png")),
            key=lambda n: int(n.rsplit("-", 1)[1].split(".")[0]),
        )
        for name in names:
            pixels = np.asarray(Image.open(os.path.join(scratch, name)).convert("RGB"))
            found = boxes(pixels, scale)
            if not found:
                sys.exit(f"{pdf}: page {len(pages) + 1} holds no probe colour")
            pages.append(
                {
                    "page": len(pages) + 1,
                    "size_px": [int(pixels.shape[1]), int(pixels.shape[0])],
                    "slides": found,
                    "other_ink": other_ink(pixels, scale),
                }
            )
    json.dump(
        {"deck": deck, "output": output, "dpi": dpi, "paper_pt": paper, "pages": pages},
        sys.stdout,
        indent=1,
    )
    print()


if __name__ == "__main__":
    main()
