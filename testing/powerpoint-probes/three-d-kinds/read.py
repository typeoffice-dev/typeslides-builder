"""Reads what PowerPoint drew of the decks of this probe into readings.json.

    python3 -I read.py <dir> [--prefix <text>] [--out <readings.json>]

<dir> holds the decks' <deck>.json as `make_decks.py` wrote them and PowerPoint's <deck>.ref.pdf.
PowerPoint embeds each solid in its PDF as one 300 ppi image with a soft mask, and two shapes drawn alike
as one image object; the readings take those images, never a page raster. Lengths are in pixels at 96 dpi,
of which one is 3.125 pixels of an image. Needs PyMuPDF, NumPy, SciPy and Pillow.
"""

import json
import os
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import map_coordinates

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import pymupdf  # noqa: E402

from cases import PRESETS  # noqa: E402

SCALE = 3.125
# The decks whose cases come in pairs, a picture and a shape filled with it.
PAIRED = ("pictures", "flats")


def turn(lat, lon, rev=0):
    """The rotation of a camera turned by (lat, lon, rev) degrees."""
    a, o, r = np.radians([lat, lon, rev])
    ry = np.array([[np.cos(o), 0, -np.sin(o)], [0, 1, 0], [np.sin(o), 0, np.cos(o)]])
    rx = np.array([[1, 0, 0], [0, np.cos(a), np.sin(a)], [0, -np.sin(a), np.cos(a)]])
    rz = np.array([[np.cos(r), np.sin(r), 0], [-np.sin(r), np.cos(r), 0], [0, 0, 1]])
    return rz @ rx @ ry


class Deck:
    """The images of one deck, by the name of the case whose cell holds the image's middle."""

    def __init__(self, folder, prefix, name):
        self.doc = pymupdf.open(os.path.join(folder, f"{prefix}{name}.ref.pdf"))
        with open(os.path.join(folder, f"{prefix}{name}.json")) as f:
            self.pages = json.load(f)
        self.cases = {}
        for page, cases in zip(self.doc, self.pages):
            infos = page.get_image_info(xrefs=True)
            for case in cases:
                x, y, w, h = case["cell"]
                for info in infos:
                    x0, y0, x1, y1 = (v / 0.75 for v in info["bbox"])
                    if x <= (x0 + x1) / 2 < x + w and y <= (y0 + y1) / 2 < y + h:
                        self.cases[case["name"]] = (info["xref"], np.array([x0 - x, y0 - y, x1 - x, y1 - y]))

    def image(self, name):
        """The image of a case as floats, red, green, blue and alpha, and its place in its cell."""
        xref, place = self.cases[name]
        base = pymupdf.Pixmap(self.doc, xref)
        rgb = np.frombuffer(base.samples, np.uint8).reshape(base.height, base.width, base.n)[..., :3]
        mask = self.doc.extract_image(xref)["smask"]
        alpha = np.full(rgb.shape[:2], 255, np.uint8)
        if mask:
            soft = pymupdf.Pixmap(self.doc, mask)
            held = Image.frombytes("L", (soft.width, soft.height), soft.samples)
            alpha = np.asarray(held.resize((base.width, base.height)))
        return np.dstack([rgb, alpha]).astype(float), place


def alike(deck):
    """The pairs of a deck drawn as one image; the others with the share of their pixels, laid over one
    another, that differ by more than two levels in any channel, or their two sizes."""
    told = {"one image": [], "two images": {}}
    for name in deck.cases:
        other = name.removesuffix("picture") + "shape"
        if not name.endswith(", picture") or other not in deck.cases:
            continue
        pair = name.removesuffix(", picture")
        if deck.cases[name][0] == deck.cases[other][0]:
            told["one image"].append(pair)
            continue
        a, b = (deck.image(n)[0] for n in (name, other))
        if a.shape != b.shape:
            told["two images"][pair] = [list(a.shape[1::-1]), list(b.shape[1::-1])]
            continue
        a, b = (i[..., :] * np.dstack([i[..., 3:] / 255] * 3 + [np.ones(i.shape[:2])]) for i in (a, b))
        told["two images"][pair] = round(float((np.abs(a - b).max(axis=2) > 2).mean()), 4)
    return told


def extent(deck, name):
    """The box a case is more than half opaque in, relative to its cell."""
    image, place = deck.image(name)
    opaque = image[..., 3] > 127.5
    ys, xs = np.flatnonzero(opaque.any(axis=1)), np.flatnonzero(opaque.any(axis=0))
    step = (place[2] - place[0]) / image.shape[1], (place[3] - place[1]) / image.shape[0]
    return [round(float(v), 2) for v in (place[0] + xs[0] * step[0], place[1] + ys[0] * step[1],
                                         place[0] + (xs[-1] + 1) * step[0], place[1] + (ys[-1] + 1) * step[1])]


# -- The height of each bevel preset ---------------------------------------------------------------

# The bevels of `profiles` are 60 px wide and high; the columns laid over the shape repeat every 9 px, and
# seen from 20 degrees to the side a point at depth z stands z sin 20 beside its place.
BEVEL, REPEAT, SIDE = 60, 9, np.radians(20)
# One repeat of the columns in heights: the phase tells a height to a multiple of it.
CYCLE = REPEAT * np.cos(SIDE) / np.sin(SIDE) / BEVEL
# The upright walls of a profile, which hide more than half a repeat: the rows of the band past each wall
# and the repeats the phase lost there, told by the outline standing at -1 and by the wall's width in the
# bands at the left and right.
WALLS = {"cross": [(0, 94, -2)], "divot": [(105, 161, -1)]}


def heights(deck, preset):
    """The height at every row of the band under the upper and lower edge, averaged, and the share of the
    bevel's width each row stands at. Told by the phase of the columns, row by row from the face outward."""
    image, _ = deck.image(preset)
    period = REPEAT * np.cos(SIDE) * SCALE
    third = np.exp(2j * np.pi / 3)
    hue = image[..., 0] + image[..., 1] * third + image[..., 2] * third**2
    columns = np.arange(300, 300 + round(period * 9))
    wave = np.exp(-2j * np.pi * (columns + 0.5) / period)
    rows = [y for y in range(image.shape[0]) if (image[y, columns, 3] > 250).mean() >= 0.99]
    phase = np.angle((hue[np.ix_(rows, columns)] * wave).mean(axis=1))
    middle = len(rows) // 2
    held = np.concatenate([np.unwrap(phase[middle::-1])[::-1], np.unwrap(phase[middle:])[1:]])
    z = (held - held[middle]) * period / (2 * np.pi) / SCALE / np.sin(SIDE) / BEVEL
    n = int(BEVEL * SCALE) + 2
    z = (z[:n] + z[::-1][:n]) / 2
    for first, last, repeats in WALLS.get(preset, []):
        z[first:last] += repeats * CYCLE
    # The first row is covered 0.31 of a pixel: `angle` is straight through -1 at the outline with it.
    return (np.arange(n) + 0.31) / (BEVEL * SCALE), z


def knots(f, z, within):
    """The corners of the polyline through (f, z) that strays at most `within` from it."""
    kept = [0, len(f) - 1]
    left = [(0, len(f) - 1)]
    while left:
        a, b = left.pop()
        if b <= a + 1:
            continue
        line = z[a] + (f[a + 1:b] - f[a]) / (f[b] - f[a]) * (z[b] - z[a])
        off = np.abs(line - z[a + 1:b])
        k = int(off.argmax())
        if off[k] > within:
            kept.append(a + 1 + k)
            left += [(a, a + 1 + k), (a + 1 + k, b)]
    return [(round(float(f[k]), 3), round(float(z[k]), 3)) for k in sorted(kept)]


def profiles(deck):
    told = {}
    for preset in PRESETS:
        f, z = heights(deck, preset)
        if preset == "circle":
            arc = np.sqrt(np.maximum(0, 1 - (1 - f) ** 2)) - 1
            told["circle strays from a quarter circle"] = round(float(np.abs(z - arc)[3:187].max()), 3)
        if preset == "angle":
            slope, start = np.polyfit(f[5:180], z[5:180], 1)
            told["angle, slope and height at the outline"] = [round(float(slope), 3), round(float(start), 3)]
        z = z - z.max()
        inside = f < 1
        f = np.concatenate([[0], f[inside], [1]])
        z = np.concatenate([[-1], z[inside], [z[inside][-1]]])
        told[preset] = {"face": round(float(z[-1]), 3), "knots": knots(f, z, 0.004)}
    return told


# -- The contour's tube ----------------------------------------------------------------------------

# The contour of `edges` is 32 px wide on a shape 240 by 160 px whose middle stands at (320, 170) of its
# cell, 100 px deep where it is a block; the camera's centre is the shape's.
WIDTH, HALF, MIDDLE, DEEP = 32, (120, 80), np.array([320, 170]), 100
TUBES = {"no depth, 0 30": (0, 30, 0), "no depth, 0 60": (0, 60, 0), "deep, 0 90": (0, 90, 0), "deep, 0 45": (0, 45, 0),
         "deep, 20 30": (20, 30, 0), "deep, 45 45": (45, 45, 0)}


def edges_of(depth):
    """The edges of the block: its ends, and the direction the corners of the tube's hexagon point along.
    The front lies back by half the contour's width, so that the tube ends at the front of the space."""
    (x, y), f = HALF, -WIDTH / 2
    k = f - depth
    faces = {"front": f, "back": k} if depth else {"front": f}
    for face, z in faces.items():
        yield f"{face} left", (-x, -y, z), (-x, y, z), (1, 0, 0)
        yield f"{face} right", (x, -y, z), (x, y, z), (1, 0, 0)
        yield f"{face} top", (-x, -y, z), (x, -y, z), (0, 1, 0)
        yield f"{face} bottom", (-x, y, z), (x, y, z), (0, 1, 0)
    if depth:
        for name, sx, sy in (("left top", -1, -1), ("right top", 1, -1), ("left bottom", -1, 1), ("right bottom", 1, 1)):
            yield f"depth {name}", (sx * x, sy * y, f), (sx * x, sy * y, k), (0, 1, 0)


def tubes(deck):
    """For each edge, where the contour begins and ends across it, in widths from the edge's middle line, and
    half the width of a hexagon of the contour's width between opposite corners seen from there."""
    told = {}
    for name, view in TUBES.items():
        image, place = deck.image(name)
        shown = turn(*view)
        red = np.clip(image[..., 0] - np.maximum(image[..., 1], image[..., 2]), 0, 255) / 255 * image[..., 3] / 255
        seen = {}
        for edge, a, b, corner in edges_of(DEEP if name.startswith("deep") else 0):
            a, b, corner = (np.array(v, float) for v in (a, b, corner))
            pa, pb = ((shown @ v)[:2] + MIDDLE - place[:2] for v in (a, b))
            length = np.hypot(*(pb - pa))
            if length < 2:
                continue
            along = (pb - pa) / length
            across = np.array([-along[1], along[0]])
            t = np.arange(-1.1, 1.1, 0.0005)
            at = ((pa + pb) / 2 + t[:, None] * WIDTH * across) * SCALE - 0.5
            held = map_coordinates(red, [at[:, 1], at[:, 0]], order=1, mode="constant") > 0.5
            sides = [round(float(t[k]), 3) for k in np.flatnonzero(np.diff(held.astype(int)))]
            way = (b - a) / np.linalg.norm(b - a)
            other = np.cross(way, corner)
            spans = [abs(np.dot((shown @ (np.cos(q) * corner + np.sin(q) * other))[:2], across)) for q in np.radians([0, 60, 120])]
            seen[edge] = {"seen": sides, "hexagon": round(max(spans) / 2, 3)}
        told[name] = seen
    return told


# The cases whose line, fill behind or outline settles a rule by the box they are opaque in.
EXTENTS = ("turned, lifted, line", "turned, metal, line", "turned, contour, line", "turned alone, inner line, picture",
           "turned alone, inner line, shape", "bevel, inner line, picture", "turned alone, dash, triangle", "turned, bevel, dash, triangle",
           "arc", "arc, filled", "arc, filled, no line", "bracket", "bracket, filled", "brackets, filled")


def main():
    args = sys.argv[1:]
    options = {}
    for flag in ("--prefix", "--out"):
        if flag in args:
            at = args.index(flag)
            options[flag] = args[at + 1]
            del args[at:at + 2]
    folder, prefix = args[0], options.get("--prefix", "")
    decks = {name: Deck(folder, prefix, name) for name in ("pictures", "flats", "profiles", "edges")}
    told = {"alike": {name: alike(decks[name]) for name in PAIRED},
            "extents": {name: extent(decks["flats"], name) for name in EXTENTS},
            "heights": profiles(decks["profiles"]), "tubes": tubes(decks["edges"])}
    with open(options.get("--out", os.path.join(HERE, "readings.json")), "w") as f:
        json.dump(told, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
