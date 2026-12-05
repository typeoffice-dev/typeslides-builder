"""Prints the timing tree of each slide of a deck PowerPoint saved (add_effects.applescript), one
slide after another, with the namespace declarations left out so decks compare as text.

Usage: python3 -I extract.py <deck.pptx> [<slide number>...]
"""

import re
import sys
import zipfile


def slide_number(name):
    return int(re.search(r"slide(\d+)\.xml$", name).group(1))


def main(path, wanted):
    with zipfile.ZipFile(path) as z:
        names = sorted(
            (n for n in z.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)),
            key=slide_number,
        )
        for name in names:
            n = slide_number(name)
            if wanted and n not in wanted:
                continue
            xml = z.read(name).decode("utf-8")
            timing = re.search(r"<p:timing>.*</p:timing>", xml, re.S)
            print(f"== slide {n}")
            print(timing.group(0) if timing else "(no timing)")


if __name__ == "__main__":
    main(sys.argv[1], {int(a) for a in sys.argv[2:]})
