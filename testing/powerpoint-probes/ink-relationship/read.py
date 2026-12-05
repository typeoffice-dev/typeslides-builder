"""Counts the pixels PowerPoint inked on each deck's slide into readings.json: every pixel of
the 96 dpi PNG with a channel under 240, on the slide and inside the content part's frame.

Usage: python3 -I read.py <manifest.json> <render root> <readings.json>
<render root> is the `--out` of `testing/reference render`: <case>/slide-1.png and report.json.
"""

import json
import os
import sys

from PIL import Image

EMU_PER_PX = 9525


def main():
    manifest_path, root, readings_path = sys.argv[1:]
    cases = []
    for case in json.load(open(manifest_path)):
        image = Image.open(os.path.join(root, case["case"], "slide-1.png")).convert("RGB")
        x, y, cx, cy = (round(v / EMU_PER_PX) for v in case["frame_emu"])
        inked = [(i % image.width, i // image.width)
                 for i, p in enumerate(image.getdata()) if min(p) < 240]
        inside = sum(1 for px, py in inked if x <= px < x + cx and y <= py < y + cy)
        cases.append({**case, "inked_px": len(inked), "inked_in_frame_px": inside})
    report = json.load(open(os.path.join(root, "report.json")))
    with open(readings_path, "w") as out:
        json.dump({"powerpoint": report["powerpoint"], "macos": report["macos"],
                   "rasterizer": report.get("rasterizer_version"), "cases": cases}, out, indent=1)
        out.write("\n")
    for c in cases:
        print(c["case"], c["inked_px"], c["inked_in_frame_px"])


if __name__ == "__main__":
    main()
