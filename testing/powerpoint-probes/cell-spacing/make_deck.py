"""Writes cell-spacing.pptx and cases.json into <out-dir>: where the lines of a table's cell stand under a line spacing in
percent, and how high the row is they make.

Tables of one column whose rows state 5 pt, so each is as high as its words make it: a cell of one, two or three lines (or
of two paragraphs) under a spacing, and after it a cell of one line without one, whose letters tell where the row before it
ends. Then rows of 100 pt with the words at the top, the middle and the foot.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, paragraph, run, write_decks  # noqa: E402

SPACINGS = (70, 80, 90, 95, 107, 110, 120, 130, 150, 175, 200, 250)
FACES = (("Arial", 16), ("Calibri", 20))
NONE = (0, 0, 0, 0)


def lines(count, size, face, **props):
    return paragraph(run("\n".join("Hx" for _ in range(count)), size, face), **props)


def column(counts, size, face, spacing):
    """The rows of a table that tells how high cells of `counts` lines are under `spacing`; the column of the longest cells
    goes on with two paragraphs, and with words of two sizes."""
    plain = [[("l", lines(1, size, face))]]
    rows = [plain]
    for count in counts:
        rows += [[[("l", lines(count, size, face, spacing=spacing))]], plain]
    if 3 in counts and spacing <= 150:
        rows += [[[("l", lines(1, size, face, spacing=spacing)), ("l", lines(1, size, face, spacing=spacing))]], plain]
    if 3 in counts and spacing <= 110:
        rows += [[[("l", paragraph(run("H", size, face), run("H", size + 8, face), spacing=spacing))]], plain]
    return rows


def main():
    deck = Deck()
    for insets in (NONE, (7.2, 3.6, 7.2, 3.6)):
        for face, size in FACES:
            for counts in ((1, 2), (3,)):
                deck.add(f"{face} {size}", [
                    box
                    for i, spacing in enumerate(SPACINGS)
                    for box in deck.cells(column(counts, size, face, spacing), wide=56, high=5, at=(8 + i * 59, 8), insets=insets)
                ])
    for anchor in ("t", "ctr", "b"):
        for count in (1, 3):
            row = [[("l", lines(count, 16, "Arial", spacing=spacing))] for spacing in SPACINGS]
            other = [[("l", lines(count, 20, "Calibri", spacing=spacing))] for spacing in SPACINGS]
            deck.add(f"{anchor}, {count}", deck.cells([row, other], wide=57, high=190, at=(8, 8), cell=f'anchor="{anchor}"'))
    write_decks(sys.argv[1], {"cell-spacing": deck})


if __name__ == "__main__":
    main()
