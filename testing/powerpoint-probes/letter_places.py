"""Reads where PowerPoint put the letters of the boxes text_boxes.py wrote, from the PDFs it saved of their decks.

Usage: python3 letter_places.py <cases.json> <folder that holds <deck>.pdf of each deck> <readings.json>

Each box of cases.json is written with `lines`, one for each line of its words from the top: `[baseline, letters, places]`,
the baseline in points below the top of the box's text and the places in points right of its left edge, one for each letter
in the order they stand on the page. A box whose words are not set along lines across the page (stacked, turned and
upright bodies) is written with `letters` instead, `[right, down, letter]` for each from the top. Letters along a preset
warp are paths in the PDF and are not read. Spaces, tabs and marks that draw nothing are left out: PowerPoint writes no
character where a space is spread.

A letter belongs to the box whose text it stands nearest to, the boxes taken in the order PowerPoint draws them, one after
another: the last lines of a text that runs out of its box stay with it and do not go to the box they reach into. A place is
the origin of a glyph, on the PDF's grid of 0.24 pt; the letters one glyph draws are written at one place.
"""

import json
import os
import sys

import pymupdf

FLAGS = pymupdf.TEXT_PRESERVE_WHITESPACE | pymupdf.TEXT_PRESERVE_LIGATURES
# Letters that stand as far from a line's baseline as this are of the same line.
SAME_LINE = 1.6
# A letter this far from every box's text is of none.
REACH = 40


def page_letters(page):
    """`(x, y, letter, the edge it ends at)` of every letter a page draws, in the order it draws them."""
    return [
        (*c["origin"], c["c"], c["bbox"][2])
        for block in page.get_text("rawdict", flags=FLAGS)["blocks"]
        for line in block.get("lines", [])
        for span in line["spans"]
        for c in span["chars"]
        if not c.get("synthetic") and not c["c"].isspace() and c["c"] not in "\u200b\u200e\u200f\u00a0"
    ]


def text_place(case):
    x, y, wide, high = case["place"]
    left, top, right, bottom = case["insets"]
    return x + left, y + top, x + wide - right, y + high - bottom


def beyond(box, letter):
    """How far a letter stands from a box's text, across and down. A line may begin before its box, so that a letter there
    counts from where it ends; the columns of a body that stands run on behind it."""
    (left, top, right, bottom), lines = box
    x, y, _, end = letter
    return max(left - (max(x, end) if lines else x), x - right, 0) + max(top - y, y - bottom, 0)


def boxes_of(letters, boxes):
    """For each of `letters` the index in `boxes` of the one it belongs to, never before the one of the letter before it:
    the choice whose letters stand the least beyond their boxes, all of them together."""
    least = [0.0] * len(boxes)
    came_from = []
    for letter in letters:
        best, row = 0, []
        for box in range(len(boxes)):
            if least[box] < least[best]:
                best = box
            row.append(best)
        least = [least[of_letter_before] + beyond(box, letter) for of_letter_before, box in zip(row, boxes)]
        came_from.append(row)
    chosen = []
    box = min(range(len(boxes)), key=least.__getitem__, default=None)
    for row in reversed(came_from):
        chosen.append(box)
        box = row[box]
    return chosen[::-1]


def across(case):
    body = case["body"]
    return "vert=" not in body and not case["turn"]


def lines_of(letters):
    lines = []
    for x, y, letter in sorted(letters, key=lambda l: l[1]):
        if lines and y - lines[-1][0] < SAME_LINE:
            lines[-1][1].append((x, letter))
        else:
            lines.append((y, [(x, letter)]))
    return [[y, "".join(l for _, l in sorted(on, key=lambda o: o[0])), sorted(x for x, _ in on)] for y, on in lines]


def read_boxes(pdf, cases):
    """`cases`, the boxes of one deck, each with what `pdf` holds of it."""
    document = pymupdf.open(pdf)
    read = []
    for number, page in enumerate(document, 1):
        on_slide = [case for case in cases if case["slide"] == number]
        boxes = [(text_place(case), across(case)) for case in on_slide]
        on_page = [letter for letter in page_letters(page) if any(beyond(box, letter) < REACH for box in boxes)]
        held = [[] for _ in boxes]
        for letter, box in zip(on_page, boxes_of(on_page, boxes)):
            held[box].append(letter)
        for case, ((left, top, _, _), _), letters in zip(on_slide, boxes, held):
            letters = [(round(x - left, 2), round(y - top, 2), letter) for x, y, letter, _ in letters]
            places = {"lines": lines_of(letters)} if across(case) else {"letters": sorted(letters, key=lambda l: (l[1], l[0]))}
            read.append({**case, **places})
    return read


def write_boxes(out, read):
    with open(out, "w") as f:
        f.write("[\n" + ",\n".join(json.dumps(box, ensure_ascii=False, separators=(",", ":")) for box in read) + "\n]\n")
    print(len(read), "boxes,", sum(len(box.get("lines", ())) for box in read), "lines")


def main():
    cases_json, folder, out = sys.argv[1:]
    cases = json.load(open(cases_json))
    read = []
    for deck in dict.fromkeys(case["deck"] for case in cases):
        read += read_boxes(os.path.join(folder, f"{deck}.pdf"), [case for case in cases if case["deck"] == deck])
    write_boxes(out, read)


if __name__ == "__main__":
    main()
