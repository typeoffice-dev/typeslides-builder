"""Reads what PowerPoint did with each probe deck into readings.json.

Usage: python3 -I read.py <out dir> <readings.json>
<out dir> is what run.sh wrote: <deck>/opened.txt (the name PowerPoint opened the deck under and its
slide count) and <deck>/saved.pptx (the deck PowerPoint saved after opening it). The readings hold,
per deck, the opened name, whether PowerPoint repaired the deck (it opens a repaired deck under a
name of its own), the `a:hlinkClick` elements of the first slide as PowerPoint wrote them and the
relationships of that slide.
"""

import json
import os
import re
import sys
import zipfile

folder, out = sys.argv[1:3]
readings = {}
for deck in sorted(os.listdir(folder)):
    opened = open(os.path.join(folder, deck, "opened.txt")).read().strip()
    z = zipfile.ZipFile(os.path.join(folder, deck, "saved.pptx"))
    slide = z.read("ppt/slides/slide1.xml").decode()
    rels = z.read("ppt/slides/_rels/slide1.xml.rels").decode()
    name = opened.split(" | ")[0]
    readings[deck] = {
        "opened_as": opened,
        "repaired": name != f"{deck}.pptx",
        "written_clicks": re.findall(r"<a:hlinkClick[^>]*/>", slide),
        "written_relationships": len(re.findall(r"<Relationship ", rels)),
    }
with open(out, "w") as f:
    json.dump(readings, f, indent=1)
