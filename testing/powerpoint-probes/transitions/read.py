"""Reads what PowerPoint saved for each transition case (README.md) into readings.json.

Usage: python3 -I read.py <work-dir> <readings.json>
"""

import json
import os
import re
import sys
import zipfile


def main(work, out):
    names = json.load(open(os.path.join(work, "cases.json")))
    readings = {}
    for name in names:
        path = os.path.join(work, "saved", name + ".pptx")
        if not os.path.exists(path):
            readings[name] = {"saved": False}
            continue
        with zipfile.ZipFile(path) as z:
            slide = z.read("ppt/slides/slide1.xml").decode("utf-8")
            app = z.read("docProps/app.xml").decode("utf-8")
        block = re.search(r"<mc:AlternateContent[^>]*>(?:(?!</mc:AlternateContent>).)*<p:transition.*?</mc:AlternateContent>", slide, re.S)
        reading = {"application": re.search(r"<Application>(.*?)</Application>", app).group(1)}
        if block:
            choice = re.search(r"<mc:Choice([^>]*)>(.*?)</mc:Choice>", block.group(0), re.S)
            fallback = re.search(r"<mc:Fallback>(.*?)</mc:Fallback>", block.group(0), re.S)
            reading["requires"] = re.search(r'Requires="([^"]+)"', choice.group(1)).group(1)
            reading["choice"] = choice.group(2)
            reading["fallback"] = fallback.group(1) if fallback else None
        else:
            bare = re.search(r"<p:transition\b[^>]*/>|<p:transition\b.*?</p:transition>", slide, re.S)
            reading["bare"] = bare.group(0) if bare else None
        readings[name] = reading
    with open(out, "w") as f:
        json.dump(readings, f, indent=2, ensure_ascii=False)
        f.write("\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
