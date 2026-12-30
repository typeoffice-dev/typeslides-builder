"""Writes joined-runs.pptx and cases.json into <out-dir>: which adjacent runs PowerPoint kerns across, and draws one ligature of.

Three lines of kerned pairs and ligatures, in Times New Roman, Arial and Calibri at 24 pt, each cut at its pairs into runs
that alternate between two statements of their properties: the same, or apart in one attribute or element. Each face begins
with the line in one run, kerned and not. Then, in cells, columns that hold a line only where it is kerned across its runs.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, paragraph, run, write_decks  # noqa: E402

SIZE = 24
LINES = {
    "Times New Roman": ("A", "V", "A", " ", "T", "or", ", W", "ar", ".", " A"),
    "Arial": ("A", "V", "A", " ", "T", "or", ", W", "ar", ".", " 1", "1"),
    "Calibri": ("T", "or", ", A", "V of", "f", "ice af", "fair na", "tion P", ", y", "."),
}
# What the second, the fourth ... run of a line states beside what the others do.
APART = {
    "nothing": {},
    "err": {"err": 1},
    "dirty": {"dirty": 0},
    "noProof": {"noProof": 1},
    "lang de-DE": {"lang": "de-DE"},
    "lang ko-KR": {"lang": "ko-KR"},
    "lang he-IL": {"lang": "he-IL"},
    "no lang": {"lang": None},
    "altLang": {"altLang": "ko-KR"},
    "colour": {"fill": '<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>'},
    "gradient": {
        "fill": '<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs></a:gsLst><a:lin ang="0"/></a:gradFill>'
    },
    "underline": {"u": "sng"},
    "strike": {"strike": "sngStrike"},
    "highlight": {"highlight": "FFFF00"},
    "outline": {"line": '<a:ln w="6350"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>'},
    "shadow": {"effects": '<a:effectLst><a:outerShdw dist="12700"><a:srgbClr val="808080"/></a:outerShdw></a:effectLst>'},
    "a click": {"action": "ppaction://hlinkshowjump?jump=nextslide"},
    "field": {"field": "slidenum"},
    "East Asian face": {"ea": "Malgun Gothic"},
    "complex face": {"cs": "Tahoma"},
    "bold": {"b": 1},
    "italic": {"i": 1},
    "size 20": {"size": 20},
    "size 23.5": {"size": 23.5},
    "spc 0": {"spc": 0},
    "spc 100": {"spc": 100},
    "kern 0": {"kern": 0},
    "kern 3000": {"kern": 3000},
    "baseline 30000": {"baseline": 30000},
    "cap all": {"cap": "all"},
}
IN_CELLS = ("nothing", "err", "lang de-DE", "lang ko-KR", "colour", "underline", "bold", "spc 100", "kern 0", "East Asian face")


def cut(face, pieces, second):
    """`pieces` as runs of `face`, every other one stating `second` too."""
    plain = {"size": SIZE, "face": face, "kern": 1200}
    return paragraph(*(run(text, **{**plain, **(second if i % 2 else {})}) for i, text in enumerate(pieces)))


def main():
    deck = Deck()
    for face, pieces in LINES.items():
        whole = "".join(pieces)
        lines = [("whole", paragraph(run(whole, SIZE, face, kern=1200))), ("whole, unkerned", paragraph(run(whole, SIZE, face, kern=0)))]
        lines += [(name, cut(face, pieces, second)) for name, second in APART.items()]
        # The line in Calibri is 303 pt long.
        across, wide = (2, 350) if face == "Calibri" else (3, 233)
        for first in range(0, len(lines), 11 * across):
            boxes = [
                deck.box(f"{face}, {name}", (5 + i % across * (wide + 5), 5 + i // across * 35, wide, 32), "l", [p], body='wrap="none"')
                for i, (name, p) in enumerate(lines[first : first + 11 * across])
            ]
            deck.add(face, boxes)
    # `nn AVAVAVAV` in Times New Roman takes 146.0 pt with its seven kerned pairs and 169.0 pt without.
    letters = tuple("AVAVAVAV")
    wraps = [("whole", paragraph(run("nn " + "".join(letters), SIZE, "Times New Roman", kern=1200)))]
    wraps += [(name, cut("Times New Roman", ("nn A", *letters[1:]), APART[name])) for name in IN_CELLS]
    rows = [[[("l", p)] for _, p in wraps[i : i + 3]] for i in range(0, 9, 3)]
    for width in (148, 160):
        deck.add(f"columns of {width} pt", deck.cells(rows, wide=width + 14.4, high=70))
    filled = [[[("just", cut("Times New Roman", ("nn A", "V", "o", "n To", ". no"), APART[name]))] for name in names] for names in (IN_CELLS[:3], IN_CELLS[3:6])]
    deck.add("filled lines", deck.cells(filled, wide=100, high=100))
    write_decks(sys.argv[1], {"joined-runs": deck})


if __name__ == "__main__":
    main()
