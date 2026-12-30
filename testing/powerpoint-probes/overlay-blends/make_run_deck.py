"""Writes overlay-runs.pptx, letter-runs.pptx and tile-runs.pptx into <out-dir>: how far a gradient runs over a shape, and over it as an overlay.

A slide for each way of painting, each kind of gradient and each box. The ways are the shape's own fill, its own fill
under an inner shadow, and a `mult` overlay over white. The gradient states two stops of different colours at 25, 50, 75
and 90 % of its run, so a row or a column of pixels through its start tells the run's length. Each slide holds the box
once for each `a:fillToRect` of `STARTS`, or each direction of `DIRECTIONS`. The last slides (`OUTLINED`) hold a
rectangular path and a path along the shape in outlines that are no rectangle. letter-runs.pptx fills letters with the same paths, a slide for each kind and a line for
each start of `LETTER_STARTS`. tile-runs.pptx states an `a:tileRect` beside the start and a flip, as `TILES` lists them,
in shapes, in overlays and in letters.

Usage: python3 -I make_run_deck.py <out-dir>
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))

from pptx_deck import Deck  # noqa: E402

E = 9525
# The insets l, t, r, b in percent; `None` for a path that states no `a:fillToRect`.
STARTS = ((50, 50, 50, 50), (0, 0, 100, 100), (25, 25, 75, 75), (20, 20, 60, 60), (50, 110, 50, -10), (110, 50, -10, 50),
          (50, 180, 50, -80), (0, 0, 0, 0), None)
# The angle in degrees and whether it is scaled with the box.
DIRECTIONS = ((0, 0), (90, 0), (30, 0), (30, 1), (60, 0), (60, 1), (135, 0), (200, 1), (270, 0))
# The boxes' sides in pixels, how many stand in a row, and the steps from one to the next.
BOXES = {"square": (180, 180, 5, 205, 300), "tall": (80, 560, 9, 115, 0), "wide": (420, 80, 2, 460, 150)}
BANDS = (("FF0000", 0, 25), ("00FF00", 25, 50), ("0000FF", 50, 75), ("FFFF00", 75, 90), ("00FFFF", 90, 100))
WHITE = '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>'
INNER = ('<a:innerShdw blurRad="12700" dist="12700" dir="5400000"><a:srgbClr val="000000"><a:alpha val="40000"/>'
         "</a:srgbClr></a:innerShdw>")


def run_of(kind, stated):
    """The element that says where a gradient of `kind` runs."""
    if kind == "linear":
        return f'<a:lin ang="{stated[0] * 60000}" scaled="{stated[1]}"/>'
    if stated is None:
        return f'<a:path path="{kind}"/>'
    left, top, right, bottom = (v * 1000 for v in stated)
    return (f'<a:path path="{kind}"><a:fillToRect l="{left}" t="{top}" r="{right}" b="{bottom}"/></a:path>')


def gradient(kind, stated, tile="", flip=""):
    stops = "".join(f'<a:gs pos="{at * 1000}"><a:srgbClr val="{colour}"/></a:gs>'
                    for colour, low, high in BANDS for at in (low, high))
    return f'<a:gradFill{flip} rotWithShape="1"><a:gsLst>{stops}</a:gsLst>{run_of(kind, stated)}{tile}</a:gradFill>'


def tiled(kind, stated, tile, flip):
    left, top, right, bottom = (v * 1000 for v in tile)
    return gradient(kind, stated, f'<a:tileRect l="{left}" t="{top}" r="{right}" b="{bottom}"/>', f' flip="{flip}"')


PAINTS = {
    "fill": lambda run: (run, ""),
    "fill under an inner shadow": lambda run: (run, INNER),
    "overlay": lambda run: (WHITE, f'<a:fillOverlay blend="mult">{run}</a:fillOverlay>'),
}
KINDS = {"circle": STARTS, "rect": STARTS, "shape": STARTS, "linear": DIRECTIONS}
SLIDES = [(paint, kind, box) for paint in PAINTS for kind in KINDS for box in BOXES
          if kind == "circle" or paint != "fill under an inner shadow"]
OUTLINED = [(paint, kind, "square", outline) for paint in ("fill", "overlay") for kind in ("rect", "shape")
            for outline in ("ellipse", "triangle")]
MIDDLE = (50, 50, 50, 50)
# The start, the insets of the tile and the flip.
TILES = ((MIDDLE, (0, 0, 0, 0), "none"), ((50, 110, 50, -10), (0, 0, 0, 0), "none"),
         ((0, 0, 100, 100), (-100, -100, 0, 0), "none"), ((100, 100, 0, 0), (0, 0, -100, -100), "none"),
         (MIDDLE, (0, 0, 50, 50), "none"), (MIDDLE, (25, 25, 25, 25), "none"), (MIDDLE, (0, 0, 50, 50), "x"),
         (MIDDLE, (0, 0, 50, 50), "xy"), ((0, 0, 100, 100), (0, 0, 50, 50), "none"))
TILED = [(paint, kind, box) for paint in ("fill", "overlay") for kind in ("circle", "rect") for box in BOXES]
LETTER_STARTS = ((50, 50, 50, 50), (0, 0, 100, 100), (20, 20, 60, 60), (0, 0, 0, 0), None)


def letters(ident, place, fill):
    """A line of letters 96 pt high."""
    x, y, width, height = (v * E for v in place)
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{ident}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>'
            f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/>'
            '</a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0"/><a:p><a:r>'
            f'<a:rPr lang="en-US" sz="9600" b="1">{fill}<a:latin typeface="Arial"/></a:rPr><a:t>HMEHMEHME</a:t></a:r></a:p>'
            "</p:txBody></p:sp>")


def shape(ident, place, fill, effects, outline="rect"):
    x, y, width, height = (v * E for v in place)
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{ident}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>'
            f'<a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="{outline}"><a:avLst/>'
            f"</a:prstGeom>{fill}<a:ln><a:noFill/></a:ln><a:effectLst>{effects}</a:effectLst></p:spPr></p:sp>")


def places(box):
    """Where the boxes named `box` stand, one for each start or direction."""
    width, height, across, right, down = BOXES[box]
    return [(20 + right * (n % across), 40 + down * (n // across), width, height) for n in range(len(STARTS))]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    deck = Deck()
    for paint, kind, box, *outline in SLIDES + OUTLINED:
        deck.slide(7, "".join(shape(10 + n, place, *PAINTS[paint](gradient(kind, stated)), *outline)
                              for n, (place, stated) in enumerate(zip(places(box), KINDS[kind]))))
    deck.save(out, "overlay-runs")
    deck = Deck()
    for kind in ("circle", "rect", "shape"):
        deck.slide(7, "".join(letters(10 + n, (20, 20 + 155 * n, 1000, 150), gradient(kind, stated))
                              for n, stated in enumerate(LETTER_STARTS)))
    deck.save(out, "letter-runs")
    deck = Deck()
    for paint, kind, box in TILED:
        deck.slide(7, "".join(shape(10 + n, place, *PAINTS[paint](tiled(kind, *case)))
                              for n, (place, case) in enumerate(zip(places(box), TILES))))
    for kind in ("circle", "rect"):
        for cases in (TILES[:5], TILES[5:]):
            deck.slide(7, "".join(letters(10 + n, (20, 20 + 155 * n, 1000, 150), tiled(kind, *case))
                                  for n, case in enumerate(cases)))
    deck.save(out, "tile-runs")


if __name__ == "__main__":
    main()
