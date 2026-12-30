"""Reads where PowerPoint put the lines of the tables make_deck.py wrote, from the PDF it saved of the deck.

Usage: python3 read_rows.py <cases.json> <cell-spacing.pdf> <readings.json>

The rows of slides 1 to 8 grow with their words, so a cell does not stand where the deck states it: the lines of a column of
those slides go to its cells from the top, as many to each as it holds. Every cell is written with `lines` as
letter_places.py writes them, but their baselines are measured from the top of the table, which `from` says; those of slides
9 to 14, whose rows state their height, are measured from the top of the cell's text, as they are there.
"""

import json
import os
import sys
from itertools import groupby

import pymupdf

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from letter_places import across, beyond, lines_of, page_letters, text_place, write_boxes  # noqa: E402

GROWING = range(1, 9)


def count_of(case):
    return sum(1 + sum(run["text"].count("\n") for run in p["runs"]) for p in case["paragraphs"])


def read_column(cases, letters):
    """`cases`, the cells of one column from the top, each with its lines."""
    left, top = cases[0]["place"][0] + cases[0]["insets"][0], cases[0]["place"][1]
    lines = lines_of([(round(x - left, 2), round(y - top, 2), letter) for x, y, letter, _ in letters])
    if len(lines) != sum(map(count_of, cases)):
        sys.exit(f"slide {cases[0]['slide']}, column at {left}: {len(lines)} lines")
    for case in cases:
        own, lines = lines[: count_of(case)], lines[count_of(case) :]
        yield {**case, "from": "table", "lines": own}


def read_growing(page, cases):
    letters = page_letters(page)
    for (x, wide), column in groupby(cases, key=lambda case: (case["place"][0], case["place"][2])):
        yield from read_column(list(column), [letter for letter in letters if x <= letter[0] < x + wide])


def read_stated(page, cases):
    boxes = [(text_place(case), across(case)) for case in cases]
    letters = [letter for letter in page_letters(page) if any(beyond(box, letter) == 0 for box in boxes)]
    held = [[] for _ in boxes]
    for x, y, letter, _ in letters:
        at = min(range(len(boxes)), key=lambda box: beyond(boxes[box], (x, y, letter, x)))
        (left, top, _, _), _ = boxes[at]
        held[at].append((round(x - left, 2), round(y - top, 2), letter))
    for case, own in zip(cases, held):
        yield {**case, "lines": lines_of(own)}


def main():
    cases_json, pdf, out = sys.argv[1:]
    cases = json.load(open(cases_json))
    read = []
    for number, page in enumerate(pymupdf.open(pdf), 1):
        on_slide = [case for case in cases if case["slide"] == number]
        read += (read_growing if number in GROWING else read_stated)(page, on_slide)
    write_boxes(out, read)


if __name__ == "__main__":
    main()
