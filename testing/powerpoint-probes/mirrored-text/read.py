"""Reads where PowerPoint set the words of a mirrored shape out of its PDF export.

For each slide the reader prints, for the shape as it is and mirrored by `flipH`, `flipV` and both,
where the words begin and the angle they run at. The place is in points from the corner of the
shape's box, turned back by the shape's own turn. A slide of lines cut off gives the ends of what
is left of them.

Usage: python3 -I read.py <cases.json> <deck.pdf> [<readings.json>]
"""

import json
import math
import sys

import pymupdf

MIRRORINGS = ("none", "flipH", "flipV", "both")


def begins(page):
    """Each run of words: its text, where it begins and the direction it runs in."""
    for span in page.get_texttrace():
        text = "".join(chr(c[0]) for c in span["chars"]).strip()
        if text:
            yield text, span["chars"][0][2], span["dir"]


def main():
    with open(sys.argv[1]) as f:
        cases = json.load(f)
    readings = []
    for case, page in zip(cases, pymupdf.open(sys.argv[2]), strict=True):
        runs = list(begins(page))
        found = {}
        for k, name in enumerate(case["words"]):
            at = next(((p, d) for text, p, d in runs if text.startswith(name)), None)
            if at is None:
                continue
            (x, y), (across, down) = at
            (left, top), (width, height) = case["corners"][k], case["size"]
            middle = (left + width / 2, top + height / 2)
            turn = math.radians(-case["rot"])
            dx, dy = x - middle[0], y - middle[1]
            found[MIRRORINGS[k]] = {
                "begins": [
                    round(dx * math.cos(turn) - dy * math.sin(turn) + width / 2, 1),
                    round(dx * math.sin(turn) + dy * math.cos(turn) + height / 2, 1),
                ],
                "angle": round(math.degrees(math.atan2(down, across))),
            }
        corner = "last" if case["last"] else "first"
        readings.append({"slide": case["slide"], "name": case["name"], "corner": corner, "words": found})
        print(f"{case['slide']:3} {case['name']}, {corner} corner")
        for mirroring, at in found.items():
            print(f"      {mirroring:5} begins at {at['begins']}, runs at {at['angle']}")
    if len(sys.argv) > 3:
        with open(sys.argv[3], "w") as f:
            json.dump(readings, f, indent=1)


main()
