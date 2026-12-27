"""Reads the transitions a deck's slides hold into readings.json: the slides of a deck saved after a
tile of the gallery and a row of its options were picked on each (README.md).

    python3 -I read.py <picked.tsv> <deck.pptx> [<picked.tsv> <deck.pptx>...] > readings.json

`<picked.tsv>` names what was picked, a line a slide: the slide's number, the tile and the row, the
row left empty where the tile alone was picked.
"""

import json
import re
import sys
import zipfile

# What `spd` states in milliseconds where a transition states no `p14:dur`.
SPEEDS = {"slow": 1000, "med": 750, "fast": 500}


def transition(slide):
    """The element the slide's transition holds, and its length in milliseconds."""
    found = re.search(r"<p:transition([^>]*)>(.*?)</p:transition>", slide, re.S)
    if not found:
        return None
    attributes, element = found.groups()
    length = re.search(r'p14:dur="(\d+)"', attributes)
    speed = re.search(r'\bspd="(\w+)"', attributes)
    element = re.sub(r'\s+xmlns:\w+="[^"]*"', "", element)
    return element, int(length.group(1)) if length else SPEEDS[speed.group(1) if speed else "fast"]


def main():
    readings = []
    for picked, deck in zip(sys.argv[1::2], sys.argv[2::2]):
        with zipfile.ZipFile(deck) as parts, open(picked, encoding="utf-8") as lines:
            for line in lines:
                slide, tile, row = line.rstrip("\n").split("\t")
                got = transition(parts.read(f"ppt/slides/slide{slide}.xml").decode("utf-8"))
                if got:
                    readings.append({"tile": tile, "row": row or None, "xml": got[0], "duration": got[1]})
    print("[\n" + ",\n".join(json.dumps(r, ensure_ascii=False) for r in readings) + "\n]")


if __name__ == "__main__":
    main()
