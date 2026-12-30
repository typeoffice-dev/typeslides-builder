"""Slides' placeholders of every type and index over layouts that have one, several or none of their index."""

from placeholder_parts import label, placeholder, run, solid, themed_deck
from pptx_deck import background, rectangle


def coloured(ident, kind, idx, x, y, fill=None, said="", width=2400000, height=700000):
    """A placeholder; with `fill` it has a box filled with it."""
    properties = rectangle(x, y, width, height) + solid(fill) if fill else ""
    return placeholder(ident, kind, idx, properties,
                       "<a:bodyPr/><a:lstStyle/>" + run(said or "x", letters=' sz="1200"'))


# Slides of `pairs`: layout, type, index.
PAIR_SLIDES = [(2, kind, idx) for kind, idx in (
    ("title", None), ("ctrTitle", None), ("ctrTitle", 7), ("subTitle", None), ("subTitle", 7), ("body", None),
    ("body", 7), (None, None), (None, 7), ("obj", 7), ("chart", 7), ("tbl", 7), ("pic", 7), ("dgm", 7),
    ("media", 7), ("clipArt", 7), ("body", 2), ("title", 1), ("pic", 1), ("dt", 11), ("ftr", 11), ("dt", 1))]
PAIR_SLIDES += [(3, kind, idx) for kind, idx in (
    ("title", None), ("title", 7), ("body", 1), ("body", None), ("body", 7), (None, 7), ("subTitle", 7))]
PAIR_SLIDES += [(4, kind, idx) for kind, idx in (
    ("title", None), ("body", 7), ("subTitle", 7), (None, 7), ("obj", None), ("pic", 7))]


def pairs(out):
    deck = themed_deck("Georgia")
    deck.master("", background(1001, "bg1"))
    # Each layout placeholder stands in a place and a colour of its own.
    deck.layout(2, coloured(50, "title", None, 200000, 200000, "FFAAAA")
                + coloured(51, "body", 1, 200000, 1200000, "AAFFAA")
                + coloured(52, None, 2, 200000, 2200000, "AAAAFF")
                + coloured(53, "pic", 3, 200000, 3200000, "FFFFAA")
                + coloured(54, "chart", 4, 200000, 4200000, "FFAAFF")
                + coloured(55, "dt", 10, 200000, 5200000, "AAFFFF", height=400000))
    deck.layout(3, coloured(50, "ctrTitle", None, 200000, 200000, "FFAAAA")
                + coloured(51, "subTitle", 1, 200000, 1200000, "AAFFAA"))
    deck.layout(4, coloured(50, "body", 1, 200000, 1200000, "AAFFAA")
                + coloured(51, "body", 5, 200000, 2200000, "AAAAFF"))
    for layout, kind, idx in PAIR_SLIDES:
        deck.slide(layout, coloured(10, kind, idx, 0, 0, said=label(layout, kind, idx)))
    deck.save(out, "pairs")


def worded(ident, kind, idx, x, y, fill=None, dark=None, said="", width=2400000, height=700000):
    """A placeholder; `fill` gives it a filled box, `dark` a list style whose words are of that colour."""
    properties = rectangle(x, y, width, height) + solid(fill) if fill else ""
    style = (f'<a:lstStyle><a:lvl1pPr marL="0" indent="0" algn="l"><a:buNone/><a:defRPr sz="1400" b="0">{solid(dark)}'
             "</a:defRPr></a:lvl1pPr></a:lstStyle>") if dark else "<a:lstStyle/>"
    return placeholder(ident, kind, idx, properties, f"<a:bodyPr/>{style}" + run(said or "x"))


ON_MASTER = (worded(60, "title", None, 6200000, 200000, "FFC0C0", "990000")
             + worded(61, "body", 1, 6200000, 1200000, "C0FFC0", "006600")
             + worded(62, "dt", 2, 6200000, 2200000, "C0C0FF", "000099")
             + worded(63, "ftr", 3, 6200000, 3200000, "FFFF99", "666600")
             + worded(64, "sldNum", 4, 6200000, 4200000, "FFC0FF", "990099"))
# The fill and the colour of the words of a layout's placeholders, by their place in the layout.
SHADES = [("FFB060", "803000"), ("60E0E0", "005050"), ("B090FF", "300080"), ("C0C0C0", "303030"),
          ("A0D060", "305000"), ("FF90B0", "800030")]
LAYOUTS = {
    2: [("title", None), ("body", 1), (None, 2), ("pic", 3), ("chart", 4), ("dt", 10)],
    3: [("title", None), ("subTitle", None), ("body", None), (None, None), ("dt", None)],
    4: [("dt", None), (None, None), ("body", None), ("subTitle", None), ("title", None)],
    5: [("body", 5), ("title", 5), ("pic", 5)],
}

# Slides of `placed`; `placed-no-master` has those of layout 2.
PLACED_SLIDES = [(2, kind, 7) for kind in ("title", "ctrTitle", "subTitle", "body", None, "pic", "dt", "ftr", "sldNum")]
PLACED_SLIDES += [(2, "body", 4294967295), (2, "title", 0), (2, "ftr", None)]
PLACED_SLIDES += [(layout, kind, idx) for layout in (3, 4) for kind, idx in (
    ("title", None), ("ctrTitle", None), ("subTitle", None), ("body", None), (None, None), ("obj", None),
    ("pic", None), ("dt", None), ("ftr", None), ("body", 0), ("body", 7))]
PLACED_SLIDES += [(5, kind, 5) for kind in ("title", "ctrTitle", "body", "subTitle", None, "pic", "chart", "dt")]


def placed(out):
    for name, on_master in (("placed", ON_MASTER), ("placed-no-master", "")):
        deck = themed_deck("Georgia")
        deck.master(on_master, background(1001, "bg1"))
        for number, kinds in LAYOUTS.items():
            deck.layout(number, "".join(worded(50 + n, kind, idx, 200000, 200000 + 900000 * n, *SHADES[n])
                                        for n, (kind, idx) in enumerate(kinds)))
        for layout, kind, idx in PLACED_SLIDES:
            if on_master or layout == 2:
                deck.slide(layout, worded(10, kind, idx, 0, 0, said=label(layout, kind, idx)))
        deck.save(out, name)
