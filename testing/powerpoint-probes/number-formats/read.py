"""Reads the words of the probe's charts from the PDFs PowerPoint saved.

Usage: python3 -I read.py <work-dir> <readings.json> [<deck> ...]

<work-dir> holds cases.json (make_decks.py) and `<deck>.ref.pdf` for every deck. The runs of a page stand in the PDF in the
order they are drawn, each character with its place: a label is every character from its name to the next one, and one that
shows its value alone every character of the row it stands on. A gap no character fills is written as `<n>`, n its width in
hundredths of the size of the words; a new line as `|n|`.

Written for a deck of labels: {group: {"look": ..., "rows": [[code, value, words(, colour)], ...]}}, the colour where the
words are not black; for the other charts a list of what each states with the `size` of its frame and its `words`, (words, x,
baseline(, colour)) each, x and the baseline in points from the corner of the frame.
"""

import json
import os
import re
import sys
import unicodedata

import pymupdf

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from labels import BASES, ROWS  # noqa: E402

NAME = re.compile(r"k\d{4}\[")
# How far inside its bar a label starts, in points.
INSET = 3
BLACK = "000000"


def runs(page):
    """The characters of a page in drawing order: (character, x, right, baseline, size, colour). A compatibility ideograph,
    which the map of a font names in place of the common one, is read as that one."""
    for span in page.get_texttrace():
        colour = "".join(f"{round(part * 255):02X}" for part in span["color"]) if span["color"] else BLACK
        colour = colour * 3 if len(colour) == 2 else colour
        for code, _, (x, y), box in span["chars"]:
            char = chr(code)
            char = unicodedata.normalize("NFC", char) if "\uf900" <= char <= "\ufaff" else char
            yield char, x, box[2], y, span["size"], colour


def joined(chars, after=None):
    """The words of `chars` with the gaps between them, and with that from the character `after`."""
    out, before = [], after and (after[2], after[3])
    for char, x, right, y, size, _ in chars:
        if before is not None:
            end, line = before
            if abs(y - line) > size * 0.3:
                out.append("|n|")
            elif abs(x - end) > size * 0.06:
                out.append(f"<{round((x - end) / size * 100)}>")
        out.append(char)
        before = (right, y)
    return "".join(out)


def colours(chars):
    """The colours of `chars` in their order, each once in a row."""
    held = []
    for *_, colour in chars:
        if not held or held[-1] != colour:
            held.append(colour)
    return held


def labels(page, stated):
    """The words after each label's name, of the charts of one slide."""
    chars = list(runs(page))
    text = "".join(char for char, *_ in chars)
    starts = [(m.start(), m.end(), m.group()[:-1]) for m in NAME.finditer(text)]
    ends = [start for start, _, _ in starts[1:]] + [len(chars)]
    found = {name: chars[after - 1 : end] for (_, after, name), end in zip(starts, ends)}
    for chart in stated:
        for name, (code, value) in chart["rows"].items():
            if name not in found:
                yield chart, [code, value, None]
                continue
            mark, *held = found[name]
            shown = colours(held)
            yield chart, [code, value, joined(held, mark), *([] if shown in ([], [BLACK]) else [" ".join(shown)])]


def plain_labels(page, stated):
    """The words of the labels that show their value alone, by the row each stands on beside the start of its chart's bars. A
    gap before them is told of those that begin there, the ones of numbers above zero."""
    chars = list(runs(page))
    pitch, reach = page.rect.height / ROWS, page.rect.width * (BASES[1] - BASES[0]) / 2
    for base, chart in zip(BASES, stated):
        if chart is None:
            continue
        rows = {}
        for char in chars:
            if -reach < char[1] - base * page.rect.width < reach:
                rows.setdefault(int(char[3] // pitch), []).append(char)
        start = base * page.rect.width + INSET
        for row, (code, value) in enumerate(chart["rows"].values()):
            held = rows.get(row, [])
            begins = held and float(value) > 0
            yield chart, [code, value, joined(held, ("", start, start, held[0][3]) if begins else None)]


def lines(page):
    """The characters of a page in the runs they stand in one after another, a new one where the colour changes."""
    held, before = [], None
    for char in runs(page):
        _, x, right, y, size, colour = char
        if before is None or abs(y - before[1]) > size * 0.3 or abs(x - before[0]) > size * 0.12 or colour != before[2]:
            held.append([])
        held[-1].append(char)
        before = (right, y, colour)
    return held


def places(page, stated):
    """The lines whose middles stand in each chart's frame."""
    drawn = [(line, (line[0][1] + line[-1][2]) / 2) for line in lines(page)]
    for chart in stated:
        x0, y0, wide, high = chart["box"]
        words = [
            [joined(line), round(line[0][1] - x0, 2), round(line[0][3] - y0, 2), *([] if line[0][5] == BLACK else [line[0][5]])]
            for line, middle in drawn
            if x0 <= middle < x0 + wide and y0 - 0.5 <= line[0][3] < y0 + high + 0.5
        ]
        yield {**{key: value for key, value in chart.items() if key != "box"}, "size": [wide, high], "words": words}


def read(path, slides):
    with pymupdf.open(path) as pdf:
        if len(pdf) != len(slides):
            raise SystemExit(f"{path} holds {len(pdf)} pages of {len(slides)} slides")
        if "rows" not in slides[0][0]:
            return [chart for page, stated in zip(pdf, slides) for chart in places(page, stated)]
        groups = {}
        for page, stated in zip(pdf, slides):
            named = [chart for chart in stated if chart["look"].get("named", True)]
            alone = [chart if chart not in named else None for chart in stated]
            for chart, row in [*labels(page, named), *plain_labels(page, alone)]:
                groups.setdefault(chart["group"], {"look": chart["look"], "rows": []})["rows"].append(row)
        return groups


def main():
    work, out, *wanted = sys.argv[1:]
    with open(os.path.join(work, "cases.json"), encoding="utf-8") as f:
        cases = json.load(f)
    readings = {}
    for deck, slides in cases.items():
        path = os.path.join(work, f"{deck}.ref.pdf")
        if (not wanted or deck in wanted) and os.path.exists(path):
            readings[deck] = read(path, slides)
    with open(out, "w", encoding="utf-8") as f:
        json.dump(readings, f, ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
