"""Writes overlay-blends.pptx and cases.json into <out-dir>: what an `a:fillOverlay` makes of a fill.

A slide for each blend, overlay colour and overlay opacity, with a box for each fill: greys across the
whole range, three colours whose channels differ, and three fills half transparent over white. The
colour in the middle of a box is the rule's result for each channel of its fill. The slides after them
hold the same boxes under a gradient from `000000` at the left side to `FFFFFF` at the right, opaque
and half transparent, for each blend. The last slides hold, under red of 50 % and the blends `over` and
`mult`, the same fills in ellipses, whose edges are drawn in part of a pixel, and in boxes whose
opacity rises from nothing at the left side to 100 % at the right. cases.json holds for each slide the overlay and the boxes with
their fills.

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
GREYS = tuple(f"{v:02X}" * 3 for v in range(0, 256, 17))
FILLS = tuple((color, 100) for color in (*GREYS, "FFE699", "4472C4", "2E5C1A")) + (("FFE699", 50), ("4472C4", 50), ("404040", 50))
OVERLAYS = (("FF0000", 50), ("204080", 50), ("808080", 100), ("C0A020", 25))
GRADIENTS = (100, 50)
BLENDS = ("over", "mult", "screen", "darken", "lighten")


def color(value, opacity):
    alpha = f'<a:alpha val="{opacity * 1000}"/>' if opacity != 100 else ""
    return f'<a:solidFill><a:srgbClr val="{value}">{alpha}</a:srgbClr></a:solidFill>'


def gradient(opacity):
    alpha = f'<a:alpha val="{opacity * 1000}"/>' if opacity != 100 else ""
    stops = "".join(f'<a:gs pos="{at}"><a:srgbClr val="{value}">{alpha}</a:srgbClr></a:gs>' for at, value in ((0, "000000"), (100000, "FFFFFF")))
    return f'<a:gradFill><a:gsLst>{stops}</a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>'


def rising(value, _opacity):
    stops = f'<a:gs pos="0"><a:srgbClr val="{value}"><a:alpha val="0"/></a:srgbClr></a:gs><a:gs pos="100000"><a:srgbClr val="{value}"/></a:gs>'
    return f'<a:gradFill><a:gsLst>{stops}</a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>'


def box(ident, place, fill, overlay, preset="rect", paint=color):
    x, y, w, h = (round(v * E) for v in place)
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{ident}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="{preset}"><a:avLst/></a:prstGeom>'
        f"{paint(*fill)}<a:ln><a:noFill/></a:ln><a:effectLst>{overlay}</a:effectLst></p:spPr></p:sp>"
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    slides, cases = [], []
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    overlays = [(blend, stated, color(*stated), "rect", color) for blend in BLENDS for stated in OVERLAYS]
    overlays += [(blend, ("gradient", opacity), gradient(opacity), "rect", color) for blend in BLENDS for opacity in GRADIENTS]
    for preset, paint in (("ellipse", color), ("rect", rising)):
        overlays += [(blend, OVERLAYS[0], color(*OVERLAYS[0]), preset, paint) for blend in ("over", "mult")]
    for blend, stated, fill, preset, paint in overlays:
        overlay = f'<a:fillOverlay blend="{blend}">{fill}</a:fillOverlay>'
        boxes = [{"box": (20 + 100 * (n % 7), 20 + 90 * (n // 7), 80, 70), "fill": given} for n, given in enumerate(FILLS)]
        tree = "".join(box(2 + n, b["box"], b["fill"], overlay, preset, paint) for n, b in enumerate(boxes))
        slides.append(Slide(slide_xml(tree), rels))
        cases.append({"slide": len(slides), "blend": blend, "overlay": stated, "shape": preset, "fill": paint.__name__, "boxes": boxes})
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "overlay-blends.pptx"), slides)
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(cases, f, indent=1)


if __name__ == "__main__":
    main()
