"""Writes the deck that tells what lights the front face of a solid in the materials that show through.

One slide per rig: squares in powder on three colours, in translucentPowder and in warmMatte, each flat, with a bevel,
with a depth, with both, and with both under a turned rig. The last slide holds the same square under `contrasting`
with one thing changed at a time.

Usage: python3 -I make_lit_decks.py <out-dir>
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))

from pptx_deck import MASTER_C, SOLID, Deck, background, colours, fonts, formats, rectangle, style_refs  # noqa: E402

RIGS = ("threePt", "balanced", "soft", "harsh", "flood", "contrasting", "morning", "sunrise", "sunset", "chilly",
        "freezing", "flat", "twoPt", "glow", "brightRoom")
ROWS = (("powder", "808080"), ("powder", "4472C4"), ("powder", "964305"), ("translucentPowder", "4472C4"),
        ("warmMatte", "808080"))
TURN = '<a:rot lat="0" lon="0" rev="1500000"/>'
BEVEL = '<a:bevelT w="50800" h="63500"/>'
DEPTH = 'extrusionH="127000" '
# Name, depth, bevel, the rig's own turn.
FORMS = (("flat", "", "", ""), ("bevel", "", BEVEL, ""), ("depth", DEPTH, "", ""), ("both", DEPTH, BEVEL, ""),
         ("both, turned rig", DEPTH, BEVEL, TURN))
PITCH = (1800000, 1400000)
SIZE = (1400000, 1000000)
# The effect style of a theme the last slide's shapes name.
THEMED = "<a:effectStyle><a:effectLst/>{}</a:effectStyle>"


def box(column, row):
    return rectangle(500000 + column * PITCH[0], 400000 + row * PITCH[1], *SIZE)


def scene(rig, turn="", camera='<a:camera prst="orthographicFront"/>', direction="t"):
    return f'<a:scene3d>{camera}<a:lightRig rig="{rig}" dir="{direction}">{turn}</a:lightRig></a:scene3d>'


def solid(material, depth="", bevel=""):
    return f'<a:sp3d {depth}prstMaterial="{material}">{bevel}</a:sp3d>'


def square(ident, place, said, fill, three_d, line="<a:ln><a:noFill/></a:ln>", refs=""):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{said}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
            f"{box(*place)}{fill}{line}{three_d}</p:spPr>{refs}</p:sp>")


def filled(colour):
    return f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>'


def of_rig(rig):
    shapes = []
    for row, (material, colour) in enumerate(ROWS):
        for column, (said, depth, bevel, turn) in enumerate(FORMS):
            shapes.append(square(10 + 5 * row + column, (column, row), f"{material} {colour} {said}", filled(colour),
                                 scene(rig, turn) + solid(material, depth, bevel)))
    return "".join(shapes)


def one_at_a_time():
    """The square of a theme whose effect style states the format, and what may tell it from one that states it itself."""
    own = scene("contrasting", TURN) + solid("powder", DEPTH, BEVEL)
    level = '<a:camera prst="orthographicFront" fov="0"><a:rot lat="0" lon="0" rev="0"/></a:camera>'
    turned = '<a:camera prst="orthographicFront"><a:rot lat="0" lon="0" rev="0"/></a:camera>'
    narrow = '<a:camera prst="orthographicFront" fov="0"/>'
    brown = filled("964305")
    none, no_line = "", "<a:ln><a:noFill/></a:ln>"

    def refs(fill, effect):
        return style_refs(0, fill, effect, colour=("accent5",) * 3 + ("tx1",))

    cases = (
        ("own", brown, own, refs(0, 0)), ("own, no style", brown, own, none),
        ("camera with a field of view", brown, scene("contrasting", TURN, narrow) + solid("powder", DEPTH, BEVEL), none),
        ("camera with a turn of nothing", brown, scene("contrasting", TURN, turned) + solid("powder", DEPTH, BEVEL), none),
        ("camera with both", brown, scene("contrasting", TURN, level) + solid("powder", DEPTH, BEVEL), none),
        ("effect style", brown, none, refs(0, 3)), ("effect style and fill style", none, none, refs(1, 3)),
        ("gradient of the fill style", none, none, refs(3, 3)), ("gradient, own", none, own, refs(3, 0)),
        ("own under an effect style", brown, own, refs(0, 3)),
        ("rounded, effect style", brown, none, refs(0, 3)),
        ("deeper", brown, scene("contrasting", TURN) + solid("powder", 'extrusionH="381000" ', BEVEL), none),
        ("wider bevel", brown,
         scene("contrasting", TURN) + solid("powder", DEPTH, '<a:bevelT w="127000" h="63500"/>'), none),
        ("from the left", brown, scene("contrasting", TURN, direction="l") + solid("powder", DEPTH, BEVEL), none),
        ("a contour", brown, scene("contrasting", TURN) + solid("powder", DEPTH + 'contourW="12700" ', BEVEL), none),
    )
    shapes = []
    for number, (said, fill, three_d, style) in enumerate(cases):
        drawn = square(10 + number, (number % 5, number // 5), said, fill, three_d, no_line, style)
        shapes.append(drawn.replace('prst="rect"', 'prst="roundRect"') if said.startswith("rounded") else drawn)
    return "".join(shapes), scene("contrasting", TURN, level) + solid("powder", DEPTH, BEVEL)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    changed, effect = one_at_a_time()
    gradient = ('<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"><a:tint val="90000"/>'
                '</a:schemeClr></a:gs><a:gs pos="100000"><a:schemeClr val="phClr"/></a:gs></a:gsLst>'
                '<a:lin ang="5400000" scaled="0"/></a:gradFill>')
    deck = Deck()
    theme = formats("M", second=SOLID, third=gradient)
    plain = "<a:effectStyle><a:effectLst/></a:effectStyle>"
    assert theme.count(plain * 3) == 1
    theme = theme.replace(plain * 3, plain * 2 + THEMED.format(effect))
    accents = MASTER_C[:4] + ("964305",) + MASTER_C[5:]
    deck.theme(colours("M", accents), fonts("M", "Arial"), theme)
    deck.master("", background(1001, "bg1"))
    for rig in RIGS:
        deck.slide(7, of_rig(rig))
    deck.slide(7, changed)
    deck.save(out, "lit-faces")


if __name__ == "__main__":
    main()
