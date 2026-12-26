"""Writes the deck of morphs that ask what becomes of the parts of one element (README.md 「Parts」):
its text where some of it stays, by object, by word and by letter; its mirroring, with a text, a
shadow and a turn; and the order in which its shadow, its outline and its text are drawn. Every
change is a pair of slides of its own, as in `kinds.py`, whose elements it uses.

Usage: python3 -I parts.py <out.pptx>
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kinds import GLOW, SHADOW, body, group, ln, pic, sp, vrt, write  # noqa: E402


def run(text, size=24, colour="202020", font="Arial", bold=True):
    return (
        f'<a:r><a:rPr lang="en-US" sz="{size * 100}" b="{int(bold)}"><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>'
        f'<a:latin typeface="{font}"/></a:rPr><a:t>{text}</a:t></a:r>'
    )


def text(*paragraphs, anchor="t", align="l", bullet="", way=""):
    """A text body of `paragraphs`, each a list of runs."""
    indent = ' marL="342900" indent="-342900"' if bullet else ""
    lines = "".join(f'<a:p><a:pPr algn="{align}"{indent}>{bullet}</a:pPr>{"".join(runs)}</a:p>' for runs in paragraphs)
    return (
        f'<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="{anchor}"{way}><a:noAutofit/></a:bodyPr>'
        f"<a:lstStyle/>{lines}</p:txBody>"
    )


def at(box, rot=0, flips=""):
    """The transform of `box` turned by `rot` degrees and mirrored by `flips`, `h`, `v` or both."""
    marks = "".join(f' flip{f.upper()}="1"' for f in flips)
    return vrt.turned(box, rot).replace("<a:xfrm", f"<a:xfrm{marks}", 1)


def mirrored(name, box, flips="", rot=0, **parts):
    return sp(name, box, geometry="rtTriangle", at=at(box, rot, flips), **parts)


BULLET = '<a:buFont typeface="Arial"/><a:buChar char="&#8226;"/>'
REFLECTION = '<a:effectLst><a:reflection stA="80000" endPos="60000" dist="50800" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/></a:effectLst>'
SOFT = '<a:effectLst><a:softEdge rad="127000"/></a:effectLst>'

# The words of the pairs that move by word and by letter: one that grows, two that change places while
# they grow, one that turns with its box, a line that breaks elsewhere, and a word in another face.
UNITS = ([
    sp("!!grown", (40, 40, 400, 100), text=text([run("AEH KMN", 16)])),
    sp("!!swapped", (40, 180, 400, 100), text=text([run("AEH KMN", 16)])),
    sp("!!turned", (40, 340, 260, 80), text=text([run("AEH KMN")])),
    sp("!!broken", (500, 40, 400, 140), text=text([run("AEH KMN TVW")])),
    sp("!!faced", (500, 240, 400, 80), text=text([run("AEH KMN")])),
    sp("!!coloured", (500, 380, 400, 80), text=text([run("AEH KMN")])),
], [
    sp("!!grown", (40, 40, 400, 100), text=text([run("AEH KMN", 48)])),
    sp("!!swapped", (40, 180, 400, 100), text=text([run("KMN AEH", 48)])),
    sp("!!turned", (40, 340, 260, 80), text=text([run("AEH KMN")]), rot=60),
    sp("!!broken", (500, 40, 150, 140), text=text([run("AEH KMN TVW")])),
    sp("!!faced", (500, 240, 400, 80), text=text([run("AEH KMN", 40, font="Times New Roman")])),
    sp("!!coloured", (500, 380, 400, 80), text=text([run("AEH ", 24), run("KMN", 40, "C02020")])),
])

# (name, option, outgoing shapes, incoming shapes)
PAIRS = [
    # By object: a paragraph that stays above one that changes, a text that grows by a word, one text
    # in other runs, another face, a bullet, and a text over a changed text's shadow.
    ("texts", "byObject", [
        sp("!!second", (40, 40, 260, 100), text=text([run("AEH")], [run("KMN")])),
        sp("!!longer", (40, 200, 260, 60), text=text([run("AEH")])),
        sp("!!runs", (40, 340, 260, 60), text=text([run("AEH KMN")])),
        sp("!!faced", (500, 40, 360, 60), text=text([run("AEH KMN")])),
        sp("!!bullet", (500, 180, 360, 80), text=text([run("AEH")], [run("KMN")], bullet=BULLET)),
        sp("!!shaded", (500, 340, 240, 80), effects=SHADOW, text=text([run("AEH KMN")])),
    ], [
        sp("!!second", (40, 40, 400, 140), text=text([run("AEH")], [run("TVW")], align="r")),
        sp("!!longer", (40, 200, 400, 100), text=text([run("AEH KMN")], align="r")),
        sp("!!runs", (40, 340, 400, 100), text=text([run("AEH "), run("KMN", 40, "C02020")], align="r")),
        sp("!!faced", (500, 40, 400, 100), text=text([run("AEH KMN", 40, font="Times New Roman")])),
        sp("!!bullet", (500, 180, 400, 120), text=text([run("AEH", 40)], [run("KMN", 40)], bullet=BULLET)),
        sp("!!shaded", (500, 340, 400, 140), effects=SHADOW, text=text([run("KMN AEH")])),
    ]),
    ("words", "byWord", *UNITS),
    ("letters", "byChar", *UNITS),
    # A text that comes, one that goes, a text that is written down its box, one turned in its box,
    # and a box whose texts are the same letters in other words.
    ("comes", "byObject", [
        sp("!!comes", (40, 40, 260, 80)),
        sp("!!goes", (40, 180, 260, 80), text=text([run("AEH KMN")])),
        sp("!!down", (500, 40, 200, 200), text=text([run("AEH KMN")])),
        sp("!!split", (40, 320, 260, 80), text=text([run("AEHKMN")])),
        sp("!!parted", (500, 320, 260, 80), text=text([run("AEH KMN")])),
    ], [
        sp("!!comes", (40, 40, 260, 80), text=text([run("AEH KMN")])),
        sp("!!goes", (40, 180, 260, 80)),
        sp("!!down", (500, 40, 200, 200), text=text([run("AEH KMN")], way=' vert="vert"')),
        sp("!!split", (40, 320, 260, 80), text=text([run("AEH KMN")])),
        sp("!!parted", (500, 320, 260, 80), text=text([run("AEH")], [run("KMN")])),
    ]),
    # Mirrored shapes: with a text, with a shadow, both ways at once, turned before and after, one
    # that moves and grows, one that is mirrored first, and a group.
    ("mirrored", "byObject", [
        mirrored("!!text", (40, 40, 200, 120), text=text([run("AEH")], anchor="b")),
        mirrored("!!shadow", (40, 220, 200, 120), effects=SHADOW),
        mirrored("!!both", (40, 400, 200, 100)),
        mirrored("!!turned", (380, 60, 200, 120), rot=30),
        mirrored("!!turns", (380, 300, 200, 120)),
        mirrored("!!moves", (700, 40, 100, 80)),
        mirrored("!!back", (270, 440, 90, 70), "h"),
        group("!!group", (700, 340, 200, 120), sp("a", (700, 340, 90, 120), "20A040"), sp("b", (810, 340, 90, 60), "2020C0")),
    ], [
        mirrored("!!text", (40, 40, 200, 120), "h", text=text([run("AEH")], anchor="b")),
        mirrored("!!shadow", (40, 220, 200, 120), "h", effects=SHADOW),
        mirrored("!!both", (40, 400, 200, 100), "hv"),
        mirrored("!!turned", (380, 60, 200, 120), "h", rot=30),
        mirrored("!!turns", (380, 300, 200, 120), "h", rot=60),
        mirrored("!!moves", (700, 120, 220, 160), "v"),
        mirrored("!!back", (270, 440, 90, 70)),
        group("!!group", (700, 340, 200, 120), sp("a", (700, 340, 90, 120), "20A040"), sp("b", (810, 340, 90, 60), "2020C0"))
        .replace("<a:xfrm>", '<a:xfrm flipH="1">', 1),
    ]),
    # What is drawn under and over an outline that changes: a glow under a line, a reflection, a soft
    # edge, a line that changes its colour with its width, and a picture filling a mirrored shape.
    ("effects", "byObject", [
        sp("!!glow", (60, 60, 160, 100), line=ln(6), effects=GLOW, text=body("HH")),
        sp("!!reflected", (300, 40, 160, 100), effects=REFLECTION),
        sp("!!soft", (560, 40, 160, 120), effects=SOFT),
        sp("!!line", (60, 280, 160, 100), line=ln(4, "C02020")),
        sp("!!dash", (320, 280, 160, 100), line=ln(6, "202020", "dash")),
        pic("!!picture", (600, 260, 240, 160), "one.png", line=ln(6)),
    ], [
        sp("!!glow", (60, 60, 200, 140), geometry="ellipse", line=ln(6), effects=GLOW, text=body("HH", 40)),
        sp("!!reflected", (300, 40, 220, 130), effects=REFLECTION),
        sp("!!soft", (560, 40, 260, 180), effects=SOFT),
        sp("!!line", (60, 280, 200, 140), geometry="ellipse", line=ln(16, "2020C0")),
        sp("!!dash", (320, 280, 220, 140), line=ln(6, "202020", "dash")),
        pic("!!picture", (600, 260, 240, 160), "one.png", flip=' flipV="1"', rot=40, line=ln(6)),
    ]),
]


if __name__ == "__main__":
    write(sys.argv[1], PAIRS, still=7)
