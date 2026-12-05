"""Reads what PowerPoint drew for the decks of make_decks.py into readings.json.

Per case: the red ink of the filled shape (`fill_px`, in the shape's box), the green ink of the
outlined shape (`line_px`), the colour at the filled shape's centre (`centre`), whether the white
word `Txt` is on the slide (`words_px`, white ink in the filled shape's box), and `drawn`, whether
the fill or the line left any ink.

Usage: python3 -I read.py <work dir> <readings.json>
A deck PowerPoint answered with its repair prompt has no render and reads as `repair_prompt`.
<work dir> holds decks/manifest.json and out/<deck>/slide-N.png from `testing/reference render`.
"""

import json
import os
import sys

from PIL import Image

WORK, OUT = sys.argv[1:3]
MANIFEST = json.load(open(os.path.join(WORK, "decks", "manifest.json")))
EMU_PX = 96 / 914400


def box(x):
    return tuple(round(v * EMU_PX) for v in (x, 1400000, x + 4000000, 1400000 + 4000000))


def count(im, region, test):
    return sum(
        1
        for y in range(region[1], region[3])
        for x in range(region[0], region[2])
        if test(im.getpixel((x, y)))
    )


readings = {}
for deck, cases in MANIFEST.items():
    readings[deck] = {}
    for n, name in enumerate(cases, 1):
        png = os.path.join(WORK, "out", deck, f"slide-{n}.png")
        if not os.path.exists(png):
            # PowerPoint stopped at its repair prompt and drew nothing.
            readings[deck][name] = {"repair_prompt": True}
            continue
        im = Image.open(png).convert("RGB")
        left, right = box(800000), box(6800000)
        fill_px = count(im, left, lambda p: p[0] > 200 and p[1] < 60 and p[2] < 60)
        line_px = count(im, right, lambda p: p[1] > 200 and p[0] < 60 and p[2] < 60)
        words_px = count(im, left, lambda p: min(p) > 230)
        cx, cy = (left[0] + left[2]) // 2, (left[1] + left[3]) // 2
        centre = "%02X%02X%02X" % im.getpixel((cx, cy))
        readings[deck][name] = {
            "fill_px": fill_px,
            "line_px": line_px,
            "centre": centre,
            "words_px": words_px,
            "drawn": fill_px > 100 or line_px > 100,
        }
json.dump(readings, open(OUT, "w"), indent=1)
open(OUT, "a").write("\n")
print("wrote", OUT)
