"""Writes outline-kinds.pptx and outline-kinds.json into <out-dir>: what PowerPoint draws of a line round letters
besides its width, and what of it, and of the effects of a run, on the letters of a bent body.

Six boxes a slide on a 720 x 405 pt slide, `Hx` in Arial at 80 pt without a fill where nothing else is said, its line
3 pt wide: what paints the line, its dashes, its corners, its parallel lines and its ends; letters of other sizes,
raised, shrunk and underlined; then the bodies of `prstTxWarp`, their boxes 200 x 100 pt, with lines from 500 EMU to
3 pt and with shadows, glows and reflections of letters of 40 and 20 pt. outline-kinds.json holds the slide, the shape
and the name of every case.

Usage: python3 -I make_kinds_deck.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
WIDE = 38100
RED = '<a:srgbClr val="C00000"/>'
BLUE = '<a:srgbClr val="0000C0"/>'
SOLID = f"<a:solidFill>{RED}</a:solidFill>"
HALF = '<a:solidFill><a:srgbClr val="C00000"><a:alpha val="50000"/></a:srgbClr></a:solidFill>'
YELLOW = '<a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill>'
PATTERN = f'<a:pattFill prst="dkHorz"><a:fgClr>{RED}</a:fgClr><a:bgClr>{BLUE}</a:bgClr></a:pattFill>'


def gradient(shade):
    return f'<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0">{RED}</a:gs><a:gs pos="100000">{BLUE}</a:gs></a:gsLst>{shade}</a:gradFill>'


ACROSS = gradient('<a:lin ang="0" scaled="0"/>')
DOWN = gradient('<a:lin ang="5400000" scaled="0"/>')
CIRCLE = gradient('<a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>')


def line(paint=SOLID, more="", width=WIDE, attributes=""):
    stated = "" if width is None else f' w="{width}"'
    return f"<a:ln{stated}{attributes}>{paint}{more}</a:ln>"


def dashes(name):
    return f'<a:prstDash val="{name}"/>'


def shadow(attributes, distance=20):
    return f'<a:effectLst><a:outerShdw dist="{distance * 12700}" dir="0" {attributes}><a:srgbClr val="0000C0"/></a:outerShdw></a:effectLst>'


INNER = '<a:effectLst><a:innerShdw blurRad="0" dist="63500" dir="0"><a:srgbClr val="0000C0"/></a:innerShdw></a:effectLst>'
GLOW = '<a:effectLst><a:glow rad="63500"><a:srgbClr val="0000C0"/></a:glow></a:effectLst>'
REFLECTION = '<a:effectLst><a:reflection stA="50000" endPos="100000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/></a:effectLst>'


class Case:
    """Letters: `paint` is what their properties hold before their face, `attributes` those of `a:rPr`, `warp` the bend."""

    def __init__(self, name, paint, attributes="", size=80, text="Hx", warp="", body=""):
        self.name, self.paint, self.attributes, self.size, self.text, self.warp, self.body = name, paint, attributes, size, text, warp, body


def bent(name, paint, warp="textPlain", size=40, attributes=""):
    return Case(name, paint, attributes, size, warp=warp)


NONE = "<a:noFill/>"
CASES = (
    Case("solid", line() + NONE),
    Case("gradient across", line(ACROSS) + NONE),
    Case("gradient down", line(DOWN) + NONE),
    Case("pattern", line(PATTERN) + NONE),
    Case("half transparent over a fill", line(HALF) + YELLOW),
    Case("no fill of its own", line("") + YELLOW),
    Case("a:noFill", line("<a:noFill/>") + YELLOW),
    Case("gradient about a point", line(CIRCLE) + NONE),
    Case("gradient over two runs", line(ACROSS) + NONE, text="H|x"),
    Case("gradient over two lines", line(ACROSS) + NONE, text="H/xH", size=60),
    Case("gradient of line and fill", line(ACROSS) + DOWN),
    Case("gradient turned with the box", line(DOWN) + NONE, body="turned"),
    Case("dash", line(more=dashes("dash")) + NONE),
    Case("sysDot", line(more=dashes("sysDot")) + NONE),
    Case("lgDashDotDot", line(more=dashes("lgDashDotDot")) + NONE),
    Case("custom dash", line(more='<a:custDash><a:ds d="500000" sp="200000"/></a:custDash>') + NONE),
    Case("dash with round caps", line(more=dashes("dash"), attributes=' cap="rnd"') + NONE),
    Case("dash with square caps", line(more=dashes("dash"), attributes=' cap="sq"') + NONE),
    Case("no corner stated", line(width=76200) + NONE),
    Case("round", line(more="<a:round/>", width=76200) + NONE),
    Case("bevel", line(more="<a:bevel/>", width=76200) + NONE),
    Case("miter", line(more='<a:miter lim="800000"/>', width=76200) + NONE),
    Case("miter of 1", line(more='<a:miter lim="100000"/>', width=76200) + NONE),
    Case("round caps", line(attributes=' cap="rnd"', width=76200) + NONE),
    Case("double", line(attributes=' cmpd="dbl"', width=76200) + NONE),
    Case("thick and thin", line(attributes=' cmpd="thickThin"', width=76200) + NONE),
    Case("triple", line(attributes=' cmpd="tri"', width=76200) + NONE),
    Case("inset", line(attributes=' algn="in"', width=76200) + NONE),
    Case("arrowheads", line(more='<a:headEnd type="triangle"/><a:tailEnd type="triangle"/>') + NONE),
    Case("over a fill", line() + YELLOW),
    Case("20 pt", line() + NONE, size=20),
    Case("40 pt", line() + NONE, size=40),
    Case("raised", line() + NONE, attributes=' baseline="30000"'),
    Case("shrunk", line() + NONE, body="shrunk"),
    Case("underlined", line() + YELLOW, attributes=' u="sng"'),
    Case("struck", line() + YELLOW, attributes=' strike="sngStrike"'),
    bent("bent, 500 EMU", line(width=500) + YELLOW),
    bent("bent, no width", line(width=None) + YELLOW),
    bent("bent, 0.75 pt", line(width=9525) + YELLOW),
    bent("bent, 1 pt", line(width=12700) + YELLOW),
    bent("bent, 1.5 pt", line(width=19050) + YELLOW),
    bent("bent, 3 pt", line() + YELLOW),
    bent("bent, gradient", line(ACROSS) + NONE),
    bent("bent, dash", line(more=dashes("dash")) + NONE),
    bent("bent, double", line(attributes=' cmpd="dbl"', width=76200) + NONE),
    bent("bent, no line, no fill", NONE),
    bent("on an arch", line() + YELLOW, "textArchUp"),
    bent("on a wave", line() + YELLOW, "textWave1"),
    bent("bent, shadow of 40 pt", YELLOW + shadow('blurRad="0"')),
    bent("bent, shadow of 20 pt", YELLOW + shadow('blurRad="0"'), size=20),
    bent("bent, shadow of a line", line() + NONE + shadow('blurRad="0"')),
    bent("bent, inner shadow", YELLOW + INNER),
    bent("bent, glow", YELLOW + GLOW),
    bent("bent, reflection", YELLOW + REFLECTION),
    bent("arch, shadow of 40 pt", YELLOW + shadow('blurRad="0"'), "textArchUp"),
    bent("arch, shadow of 20 pt", YELLOW + shadow('blurRad="0"'), "textArchUp", 20),
    bent("bent, leaning shadow", YELLOW + shadow('blurRad="0" sy="50000" kx="-1200000" algn="bl"')),
    bent("bent, soft shadow", YELLOW + shadow('blurRad="101600"')),
    bent("bent, underlined and struck", YELLOW, attributes=' u="sng" strike="sngStrike"'),
    bent("bent, highlighted", YELLOW + "<a:highlight><a:srgbClr val=\"00FF00\"/></a:highlight>"),
)


def runs(case):
    properties = (
        f'<a:rPr lang="en-US" sz="{case.size * 100}"{case.attributes}>{case.paint}<a:latin typeface="Arial"/></a:rPr>'
    )
    paragraphs = [[f"<a:r>{properties}<a:t>{part}</a:t></a:r>" for part in text.split("|")] for text in case.text.split("/")]
    return "".join(f'<a:p>{"".join(p)}</a:p>' for p in paragraphs)


def box(ident, x, y, case):
    warp = f'<a:prstTxWarp prst="{case.warp}"><a:avLst/></a:prstTxWarp>' if case.warp else ""
    fit = '<a:normAutofit fontScale="50000"/>' if case.body == "shrunk" else "<a:noAutofit/>"
    at = xfrm(x, y, 200, 100)
    if case.body == "turned":
        at = at.replace("<a:xfrm>", '<a:xfrm rot="5400000">')
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{case.name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{at}'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody>'
        f'<a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0">{warp}{fit}</a:bodyPr><a:lstStyle/>{runs(case)}</p:txBody></p:sp>'
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    slides, held = [], []
    for i, case in enumerate(CASES):
        at = i % 6
        if at == 0:
            slides.append("")
        slides[-1] += box(at + 2, 20 + 240 * (at % 3), 40 + 190 * (at // 3), case)
        held.append({"slide": len(slides), "shape": at + 1, "name": case.name})
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "outline-kinds.pptx"), [Slide(slide_xml(tree), rels) for tree in slides])
    with open(os.path.join(out, "outline-kinds.json"), "w") as f:
        json.dump(held, f, indent=1)
    print(len(slides), "slides,", len(held), "boxes")


if __name__ == "__main__":
    main()
