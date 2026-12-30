"""Writes bullet-look.pptx, faces-without-bold.pptx and cases.json into <out-dir>: what a bullet takes from the first run
beside it, and what PowerPoint draws of a bold or slanted run whose face has no such cut.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, paragraph, run, write_decks  # noqa: E402

CHARACTER = '<a:buChar char="{}"/>'
NUMBER = '<a:buAutoNum type="arabicPeriod"/>'
BULLETS = {
    "Courier New o": '<a:buFont typeface="Courier New"/>' + CHARACTER.format("o"),
    "Arial character": '<a:buFont typeface="Arial"/>' + CHARACTER.format("•"),
    "Wingdings character": '<a:buFont typeface="Wingdings" pitchFamily="2" charset="2"/>' + CHARACTER.format("§"),
    "character of no face": CHARACTER.format("A"),
    "character of the text's face": "<a:buFontTx/>" + CHARACTER.format("A"),
    "number of a theme face": '<a:buFont typeface="+mj-lt"/>' + NUMBER,
    "number of Courier New": '<a:buFont typeface="Courier New"/>' + NUMBER,
    "number of no face": NUMBER,
    "number of the text's face": "<a:buFontTx/>" + NUMBER,
}
RED = '<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>'
FIRST = {
    "plain": {},
    "bold": {"b": 1},
    "italic": {"i": 1},
    "bold italic": {"b": 1, "i": 1},
    "underline": {"u": "sng"},
    "strike": {"strike": "sngStrike"},
    "small capitals": {"cap": "small"},
    "superscript": {"baseline": 30000},
    "spc 300": {"spc": 300},
    "highlight": {"highlight": "FFFF00"},
    "red": {"fill": RED},
    "outline": {"line": f'<a:ln w="12700">{RED}</a:ln>'},
    "shadow": {"effects": '<a:effectLst><a:outerShdw dist="38100"><a:srgbClr val="808080"/></a:outerShdw></a:effectLst>'},
}
AT = {"marL": 457200, "indent": -457200}
SHOWN = ("Courier New o", "character of the text's face", "number of a theme face")


def beside(bullet, *runs, **more):
    return paragraph(*runs, bullet=BULLETS[bullet], **AT, **more)


def bullets():
    deck = Deck()
    for first in range(0, len(BULLETS), 3):
        items = [(f"{bullet}, {name}", beside(bullet, run("Hx", 20, **look), run(" yz", 20))) for bullet in list(BULLETS)[first : first + 3] for name, look in FIRST.items()]
        deck.add(", ".join(list(BULLETS)[first : first + 3]), [
            deck.box(name, (5 + i // 13 * 238, 5 + i % 13 * 30, 233, 28), "l", [p]) for i, (name, p) in enumerate(items)
        ])
    # What stands first in the paragraph.
    firsts = {
        "bold second": (run("Hx", 20), run(" yz", 20, b=1)),
        "a bold space first": (run(" ", 20, b=1), run("Hx yz", 20)),
        "a bold break first": (run("\n", 20, b=1), run("Hx yz", 20)),
        "a bold tab first": (run("\t", 20, b=1), run("Hx yz", 20)),
        "a bold field first": (run("7", 20, b=1, field="slidenum"), run(" yz", 20)),
        "small first": (run("Hx", 12, b=1), run(" yz", 28)),
        "a stated b of 0": (run("Hx", 20, b=0), run(" yz", 20, b=1)),
    }
    deck.add("what stands first", [
        deck.box(f"{bullet}, {name}", (5 + c * 238, 5 + r * 44, 233, 42), "l", [beside(bullet, *runs)])
        for c, bullet in enumerate(SHOWN) for r, (name, runs) in enumerate(firsts.items())
    ])
    # The look stated by the list style of the body.
    styles = {
        "bold": ('b="1"', {}),
        "bold, the run not": ('b="1"', {"b": 0}),
        "italic": ('i="1"', {}),
        "underline": ('u="sng"', {}),
        "not stated": ("", {"b": 1}),
    }
    deck.add("a list style", [
        deck.box(f"{bullet}, {name}", (5 + c * 238, 5 + r * 44, 233, 42), "l", [beside(bullet, run("Hx", 20, **look), run(" yz", 20))],
                 style=f"<a:lvl1pPr><a:defRPr {stated}/></a:lvl1pPr>")
        for c, bullet in enumerate(SHOWN) for r, (name, (stated, look)) in enumerate(styles.items())
    ])
    return deck


FACES = (
    "Calibri", "Calibri Light", "Yu Gothic", "Yu Gothic Light", "Yu Gothic Medium", "Malgun Gothic", "Malgun Gothic Semilight",
    "Microsoft YaHei Light", "Arial Black", "Franklin Gothic Medium", "Franklin Gothic Book", "Aptos", "Aptos Light", "Aptos Black",
    "Gabriola", "Century", "Yu Mincho", "SimSun", "Gulim", "Lucida Console", "Wide Latin", "Wingdings",
)
CUTS = {"plain": {}, "bold": {"b": 1}, "italic": {"i": 1}, "bold italic": {"b": 1, "i": 1}}


def faces():
    deck = Deck()
    for first in range(0, len(FACES), 11):
        deck.add("cuts", [
            deck.box(f"{face}, {name}", (5 + c * 178, 5 + r * 36, 173, 34), "l", [paragraph(run("Hamburg nn", 20, face, **cut))], body='wrap="none"')
            for r, face in enumerate(FACES[first : first + 11]) for c, (name, cut) in enumerate(CUTS.items())
        ])
    sizes = (10, 14, 18, 24, 28, 32, 36, 40)
    for face in ("Calibri Light", "Calibri"):
        deck.add(f"sizes of {face}", [
            deck.box(f"{face} {size}, {name}", (5 + c * 358, 5 + r * 50, 353, 48), "l", [paragraph(run("Designing nn", size, face, **cut))], body='wrap="none"')
            for r, size in enumerate(sizes) for c, (name, cut) in enumerate(list(CUTS.items())[:2])
        ])
    return deck


if __name__ == "__main__":
    write_decks(sys.argv[1], {"bullet-look": bullets(), "faces-without-bold": faces()})
