"""Writes effects-and-words.pptx and cases.json into <out-dir>: which effects of a shape its words take.

One shape a slide on a 720 x 405 pt slide, three letters of 60 pt in its middle, with neither a fill
nor a line, with a line alone, and filled; each beside one effect of the shape's, then two, then
words that state effects of their own; then groups of such shapes, and what a shadow is cast from
beside another effect. cases.json holds the name of each slide.

Usage: python3 -I make_deck.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
E = 12700


def colour(name, value, attributes=""):
    return f'<a:{name}{attributes}><a:srgbClr val="{value}"/></a:{name}>'


def glow(points, value="00C000"):
    return colour("glow", value, f' rad="{points * E}"')


def outer(dist, blur=0, more="", value="808080"):
    return colour("outerShdw", value, f' blurRad="{blur * E}" dist="{dist * E}" dir="2700000" algn="tl"{more} rotWithShape="0"')


GLOW = glow(10)
SOFT = f'<a:softEdge rad="{10 * E}"/>'
INNER = colour("innerShdw", "FF0000", f' blurRad="0" dist="{3 * E}" dir="2700000"')
OUTER = outer(20)
PRESET = colour("prstShdw", "808080", f' prst="shdw1" dist="{20 * E}" dir="2700000"')
BLUR = f'<a:blur rad="{10 * E}" grow="1"/>'
REFLECTION = (
    '<a:reflection stA="80000" endA="0" endPos="100000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>'
)

BODIES = {
    "neither a fill nor a line": ("<a:noFill/>", "<a:ln><a:noFill/></a:ln>"),
    "a line": ("<a:noFill/>", f'<a:ln w="{3 * E}">{colour("solidFill", "0000FF")}</a:ln>'),
    "a fill": (colour("solidFill", "FFE699"), "<a:ln><a:noFill/></a:ln>"),
    "a fill half transparent": (
        '<a:solidFill><a:srgbClr val="FFE699"><a:alpha val="50000"/></a:srgbClr></a:solidFill>',
        "<a:ln><a:noFill/></a:ln>",
    ),
}


def shape(given, effects, own="", box=(160, 80, 400, 120), ident=2):
    """A shape of the body `given`; `effects` is a list, or a whole container of effects."""
    fill, line = BODIES[given]
    listed = effects if effects.startswith("<a:effectDag") else f"<a:effectLst>{effects}</a:effectLst>" if effects else ""
    run = f"<a:effectLst>{own}</a:effectLst>" if own else ""
    x, y, w, h = (v * E for v in box)
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="shape {ident}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}{line}{listed}</p:spPr>'
        '<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="ctr"><a:noAutofit/></a:bodyPr>'
        f'<a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="6000" b="1">{colour("solidFill", "000000")}{run}'
        '<a:latin typeface="Arial"/></a:rPr><a:t>HOH</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def group(effects, *children):
    x, y, w, h = (v * E for v in (160, 80, 400, 200))
    return (
        '<p:grpSp><p:nvGrpSpPr><p:cNvPr id="20" name="group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>'
        f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="{x}" y="{y}"/><a:chExt cx="{w}" cy="{h}"/></a:xfrm>'
        f"<a:effectLst>{effects}</a:effectLst></p:grpSpPr>{''.join(children)}</p:grpSp>"
    )


def cases():
    out = []
    single = {
        "a glow": GLOW,
        "soft edges": SOFT,
        "an inner shadow": INNER,
        "an outer shadow": OUTER,
        "a preset shadow": PRESET,
        "a blur": BLUR,
    }
    for given in BODIES:
        for name, effects in single.items():
            out.append((f"{given}, {name}", shape(given, effects)))
    plain = "neither a fill nor a line"
    for given in (plain, "a line"):
        out.append((f"{given}, a glow and an outer shadow", shape(given, GLOW + outer(40))))
        out.append((f"{given}, an outer shadow and soft edges", shape(given, outer(40) + SOFT)))
        out.append((f"{given}, a glow and a reflection", shape(given, GLOW + REFLECTION)))
        out.append((f"{given}, soft edges and a reflection", shape(given, REFLECTION + SOFT)))
    red = glow(10, "FF0000")
    out.append((f"{plain}, a glow, words with a glow", shape(plain, GLOW, red)))
    out.append((f"{plain}, an outer shadow, words with a glow", shape(plain, outer(40), red)))
    out.append((f"{plain}, an outer shadow, words with one", shape(plain, outer(40), outer(20, value="FF0000"))))
    out.append((f"{plain}, words with an inner shadow", shape(plain, "", INNER)))
    out.append(("a fill, an outer shadow, words with a glow", shape("a fill", outer(40), red)))
    # Groups: a shape of words alone, and two filled ones, the second over the words of the first.
    alone = shape(plain, "", ident=3)
    pair = (shape("a fill", "", ident=3), shape("a line", "", box=(330, 140, 230, 120), ident=5).replace("<a:noFill/>", colour("solidFill", "BDD7EE"), 1))
    for name, effects in {
        "a glow": GLOW,
        "soft edges": SOFT,
        "a blur": BLUR,
        "a glow and an outer shadow": GLOW + outer(40),
        "soft edges and an outer shadow": outer(40) + SOFT,
        "soft edges and a reflection": REFLECTION + SOFT,
    }.items():
        out.append((f"a group of words, {name}", group(effects, alone)))
        out.append((f"a group of two shapes, {name}", group(effects, *pair)))
    # What a shadow is cast from beside another effect.
    low = outer(40, more=' sy="50000"')
    overlay = f'<a:fillOverlay blend="over"><a:solidFill><a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr></a:solidFill></a:fillOverlay>'
    for name, effects in {
        "soft edges and an outer shadow": outer(40) + SOFT,
        "a blur and an outer shadow": BLUR + outer(40),
        "an inner and an outer shadow": INNER + outer(40),
        "a glow, an inner and an outer shadow": GLOW + INNER + outer(40),
        "a glow and a preset shadow": GLOW + PRESET,
        "soft edges and a preset shadow": PRESET + SOFT,
        "a glow and a low shadow": GLOW + low,
        "soft edges and a low shadow": low + SOFT,
        "an inner shadow and a reflection": INNER + REFLECTION,
        "an overlay": overlay,
    }.items():
        out.append((f"a fill, {name}", shape("a fill", effects)))
    out.append(("a fill half transparent, a glow and an outer shadow", shape("a fill half transparent", GLOW + outer(40))))
    for given in (plain, "a line"):
        out.append((f"{given}, an overlay", shape(given, overlay)))
        out.append((f"{given}, a container with a glow", shape(given, f'<a:effectDag type="sib"><a:cont type="sib"/>{GLOW}</a:effectDag>')))
        out.append((f"{given}, a container with a blur", shape(given, f'<a:effectDag type="tree">{BLUR}</a:effectDag>')))
    out.append(("a fill, a container with a blur", shape("a fill", f'<a:effectDag type="tree">{BLUR}</a:effectDag>')))
    # Overlays of one colour, by its opacity and by the way it is blended.
    for blend, colour_of, alpha in (("over", "FF0000", 100), ("over", "FF0000", 25), ("over", "0000FF", 50), ("over", "808080", 50), ("mult", "808080", 50), ("screen", "808080", 50), ("darken", "808080", 50), ("lighten", "808080", 50)):
        stated = f'<a:fillOverlay blend="{blend}"><a:solidFill><a:srgbClr val="{colour_of}"><a:alpha val="{alpha * 1000}"/></a:srgbClr></a:solidFill></a:fillOverlay>'
        out.append((f"a fill, {blend} {colour_of} at {alpha}", shape("a fill", stated)))
    return out


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    made = cases()
    slides = [Slide(slide_xml(tree), rels) for _, tree in made]
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "effects-and-words.pptx"), slides)
    print(len(made), "slides")
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump([{"slide": i + 1, "name": name} for i, (name, _) in enumerate(made)], f, indent=1)


if __name__ == "__main__":
    main()
