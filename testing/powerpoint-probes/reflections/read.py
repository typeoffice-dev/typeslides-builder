"""Reads the pictures PowerPoint lays for the reflections of a deck out of its PDF export.

A reflection's picture is what the copy covers on the slide, its fade's box where the fade runs
down the page: over black, the opacity falls from `stA` at the box's first row to `endA` at its
last. The PDF rounds a box outwards to 0.24 pt. For each slide the reader prints the element's box
as the deck states it and every picture's sides, in points.

Usage: python3 -I read.py <cases.json> <deck name> <deck.pdf> [<readings.json>]
"""

import json
import sys

import pymupdf


def main():
    cases, deck, pdf = sys.argv[1:4]
    with open(cases) as f:
        stated = json.load(f)[deck]
    readings = []
    for case, page in zip(stated, pymupdf.open(pdf), strict=True):
        pictures = [[round(v, 2) for v in image["bbox"]] for image in page.get_image_info()]
        readings.append({"slide": case["slide"], "name": case["name"], "pictures": pictures})
        print(f"{case['slide']:3} {case['name']}: {case['box']}")
        for left, top, right, foot in pictures:
            print(f"      {left:7.2f} to {right:7.2f} across, {top:7.2f} to {foot:7.2f} down")
    if len(sys.argv) > 4:
        with open(sys.argv[4], "w") as f:
            json.dump(readings, f, indent=1)


main()
