"""Writes small-capitals.pptx and cases.json into <out-dir>: at what size PowerPoint draws the letters `cap="small"` turns into
capitals, which signs between them it draws small, and how high the lines are.

Lines of upper and lower case letters, digits, signs and spaces at sizes from 8 to 72 pt, then other faces, scripts and
properties of the run at 20 and 30 pt.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, korean, paragraph, run, write_decks  # noqa: E402

SMALL_SIZES = (8, 9, 10, 10.5, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22)
LARGE_SIZES = (24, 26, 28, 30, 32, 36, 40, 44, 48, 54, 60, 72)
SIGNS = "Ab cd Ef 12 g3 (hi) J-k l. 4m"


def small(text, size=20, face="Arial", **more):
    return run(text, size, face, cap="small", **more)


def main():
    deck = Deck()
    lines = "Ab cd\nab cd\nAB\nab"
    deck.grid("sizes", [("l", paragraph(small(lines, size))) for size in SMALL_SIZES], wide=85, high=115)
    boxes, x, y = [], 5, 5
    for size in LARGE_SIZES[:7]:
        width = round(size * 3.3)
        if x + width > 715:
            x, y = 5, y + 200
        boxes.append(deck.box("large sizes", (x, y, width, 190), "l", [paragraph(small("Ab d\nab\nA", size))]))
        x += width + 5
    deck.add("large sizes", boxes)
    largest = [paragraph(small("Ab d\nab", size)) for size in LARGE_SIZES[7:]] + [paragraph(small(SIGNS, 30))]
    deck.grid("large sizes", [("l", p) for p in largest], wide=230, high=190)
    others = [
        paragraph(small(SIGNS)),
        paragraph(small(SIGNS, face="Calibri")),
        paragraph(small(SIGNS, face="Times New Roman")),
        paragraph(small("Ab ", kern=1200), small("cd"), small(" Ef")),
        paragraph(small("AVav Tota", 30, "Times New Roman", kern=1200)),
        paragraph(small("AVav Tota", 30, "Times New Roman")),
        paragraph(small("Ab cd Ef", spc=200)),
        paragraph(small("Ab cd Ef", baseline=30000), run(" x", 20)),
        paragraph(small("Ab cd Ef", baseline=-25000), run(" x", 20)),
        paragraph(small("Ab cd Ef", u="sng", strike="sngStrike")),
        paragraph(small("Ab cd Ef", highlight="FFFF00")),
        paragraph(korean("가나 ab 다라 Cd", size=20, cap="small")),
        paragraph(small("éàñ ßﬁ œŒ ıi αβΓ бвГ")),
        paragraph(run("Ab cd é", 20, cap="all")),
        paragraph(run("nn ", 20), small("ab"), run(" nn", 20)),
        paragraph(small("ab cd ef gh ij kl mn op qr st uv wx yz")),
        paragraph(small("ab cd ef gh ij kl mn op qr st uv wx yz"), bullet="•", marL=228600, indent=-228600),
    ]
    deck.grid("faces, signs and properties", [("l", p) for p in others], wide=230, high=62)
    deck.add("cells", deck.cells([[[("l", p)] for p in others[i : i + 3]] for i in range(0, 12, 3)], wide=226, high=80))
    write_decks(sys.argv[1], {"small-capitals": deck})


if __name__ == "__main__":
    main()
