"""Reads what PowerPoint drew of overlay-blends.pptx into readings.json: for each slide the colour in the
middle of every box, and under a gradient or on a fill of rising opacity the colours at an eighth, a half
and seven eighths of its width.

Usage: python3 -I read.py <cases.json> <folder of slide-N.png> <readings.json>
"""

import json
import sys

import pymupdf

SHARES = (0.125, 0.5, 0.875)
SLIDE_WIDTH = 720


def main():
    cases, pictures, out = sys.argv[1:4]
    with open(cases) as f:
        cases = json.load(f)
    readings = []
    for case in cases:
        picture = pymupdf.Pixmap(f"{pictures}/slide-{case['slide']}.png")
        scale = picture.width / SLIDE_WIDTH
        shares = SHARES if case["overlay"][0] == "gradient" or case["fill"] == "rising" else (0.5,)
        boxes = {}
        for box in case["boxes"]:
            x, y, w, h = box["box"]
            row = int((y + h / 2) * scale)
            colours = ["%02X%02X%02X" % picture.pixel(int((x + w * share) * scale), row)[:3] for share in shares]
            boxes[" ".join(str(part) for part in box["fill"])] = " ".join(colours)
        readings.append({"blend": case["blend"], "overlay": case["overlay"], "shape": case["shape"], "fill": case["fill"], "boxes": boxes})
    with open(out, "w") as f:
        f.write("[\n" + ",\n".join(json.dumps(r) for r in readings) + "\n]\n")


if __name__ == "__main__":
    main()
