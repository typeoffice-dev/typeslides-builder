"""Slides' placeholders without a pair on their layout: what they take from the master's placeholders and styles."""

from placeholder_parts import MASTER, empty_master, placeholder, run, solid, themed_deck
from pptx_deck import background, rectangle

BOTTOM = ' anchor="b" lIns="400000"'
LAST = 4294967295


def held(ident, kind, idx, x, y, fill=None, dark=None, said="", body="", own_box=False):
    """A placeholder; `fill` or `own_box` gives it a box, `dark` a list style of that colour. With `own_box` it is
    outlined and has a second paragraph, of level 2."""
    properties = rectangle(x, y, 3000000, 1100000) if fill or own_box else ""
    properties += solid(fill) if fill else ""
    properties += f'<a:ln w="6350">{solid("808080")}</a:ln>' if own_box else ""

    def level(number):
        return f'<a:lvl{number}pPr><a:defRPr>{solid(dark)}</a:defRPr></a:lvl{number}pPr>'

    style = "<a:lstStyle/>"
    if dark:
        style = f"<a:lstStyle>{level(1)}{level(2)}</a:lstStyle>"
    second = run("second", '<a:pPr lvl="1"/>') if own_box else ""
    return placeholder(ident, kind, idx, properties, f"<a:bodyPr{body}/>{style}" + run(said or "x") + second)


def styles(tag, size, colour, letters=""):
    """A text style of two levels told by its size, slant and colour."""
    def level(number):
        return (f'<a:lvl{number}pPr marL="{(number - 1) * 200000}" indent="0" algn="l"><a:buNone/>'
                f'<a:defRPr sz="{size - 200 * (number - 1)}"{letters}>{solid(colour)}<a:latin typeface="Georgia"/>'
                f'</a:defRPr></a:lvl{number}pPr>')

    return f"<{tag}>{level(1)}{level(2)}</{tag}>"


def give_styles(deck):
    """The master's text styles and the default text style, each with a look of its own."""
    for tag, size, colour, letters in (("p:titleStyle", 2600, "CC5500", ' i="1"'), ("p:bodyStyle", 1800, "0055CC", ""),
                                       ("p:otherStyle", 1200, "888800", ' b="1"')):
        deck.restyle(MASTER, tag, styles(tag, size, colour, letters))
    deck.restyle("ppt/presentation.xml", "p:defaultTextStyle",
                 styles("p:defaultTextStyle", 1000, "FF00FF", ' u="sng"'))


def on_master(ident, kind, idx, y, fill, dark):
    return held(ident, kind, idx, 6200000, y, fill, dark, body=BOTTOM)


# The master's title and body, and its date, footer and slide number. All set their words at the bottom.
TITLE_AND_BODY = (on_master(60, "title", None, 200000, "FFC0C0", "990000")
                  + on_master(61, "body", 1, 1400000, "C0FFC0", "006600"))
SMALL = (on_master(62, "dt", 2, 2600000, "C0C0FF", "000099")
         + on_master(63, "ftr", 3, 3800000, "FFFF99", "666600")
         + on_master(64, "sldNum", 4, 5000000, "FFC0FF", "990099"))

ORPHAN_KINDS = ["title", "ctrTitle", "subTitle", "body", None, "pic", "dt", "ftr", "sldNum"]
# Slides of `orphans`: layout, type, index. Layout 2 is empty, layout 3 has a title, a body and a date placeholder.
ORPHAN_SLIDES = [(2, kind, idx) for idx in (7, LAST, None) for kind in ORPHAN_KINDS]
ORPHAN_SLIDES += [(3, kind, idx) for idx in (None, 1, 10) for kind in ORPHAN_KINDS]


def orphans(out):
    bare = "".join(held(60 + n, kind, idx, 6200000, 200000 + 1200000 * n, fill) for n, (kind, idx, fill) in enumerate(
        (("title", None, "FFC0C0"), ("body", 1, "C0FFC0"), ("dt", 2, "C0C0FF"), ("ftr", 3, "FFFF99"),
         ("sldNum", 4, "FFC0FF"))))
    for name, master_shapes in (("orphans", TITLE_AND_BODY + SMALL), ("orphans-plain", bare)):
        deck = themed_deck("Arial")
        deck.master(master_shapes, background(1001, "bg1"))
        give_styles(deck)
        deck.layout(2, "")
        deck.layout(3, "".join(held(50 + n, kind, idx, 200000, 200000 + 1200000 * n, fill, dark)
                               for n, (kind, idx, fill, dark) in enumerate(
                                   (("title", None, "FFB060", None), ("body", 1, "60E0E0", None),
                                    ("dt", 10, "B090FF", None)))))
        for layout, kind, idx in ORPHAN_SLIDES:
            number = "no idx" if idx is None else "last" if idx == LAST else idx
            said = f"L{layout} {kind or 'no type'} {number}"
            deck.slide(layout, held(10, kind, idx, 3300000, 2500000, said=said, own_box=True))
        deck.save(out, name)


LAST_KINDS = ["title", "ctrTitle", "subTitle", "body", None, "obj", "chart", "tbl", "pic", "dgm", "media", "clipArt",
              "dt", "ftr", "sldNum"]
# Slides of `last`: layout, type, index, whether the slide's placeholder has a box of its own.
LAST_SLIDES = [(2, kind, LAST, False) for kind in LAST_KINDS]
LAST_SLIDES += [(2, kind, LAST, True) for kind in LAST_KINDS]
LAST_SLIDES += [(2, kind, 7, True) for kind in LAST_KINDS]
LAST_SLIDES += [(3, kind, 20 + n, False) for n, kind in enumerate(LAST_KINDS)]
LAST_SLIDES += [(3, "body", 20 + n, False) for n in range(len(LAST_KINDS))]


def last(out):
    """The master's own placeholders alone, in place of the base deck's; `last-no-dates` has a title and a body."""
    for name, master_shapes in (("last", TITLE_AND_BODY + SMALL), ("last-no-dates", TITLE_AND_BODY)):
        deck = themed_deck("Arial")
        empty_master(deck)
        give_styles(deck)
        deck.master(master_shapes, background(1001, "bg1"))
        for number in range(1, 12):
            if f"ppt/slideLayouts/slideLayout{number}.xml" in deck.files:
                deck.layout(number, "")
        # The placeholders of the third layout state nothing at all.
        deck.layout(3, "".join(held(50 + n, kind, 20 + n, 0, 0) for n, kind in enumerate(LAST_KINDS)))
        for layout, kind, idx, own in LAST_SLIDES:
            number = "last" if idx == LAST else idx
            said = f"L{layout} {kind or 'no type'} {number}{' own' if own else ''}"
            deck.slide(layout, held(10, kind, idx, 3000000, 4200000, said=said, own_box=own))
        deck.save(out, name)


# Slides of `outlined`: the placeholders without a pair and without a box of their own of each, beside a title and a
# body that pair with the layout's.
OUTLINED_SLIDES = [[("body", 2)], [("subTitle", 5), (None, 9)], [("body", LAST)], [("title", 7)]]


def outlined(out):
    """What the outline view lists of placeholders no slide draws."""
    deck = themed_deck("Arial")
    empty_master(deck)
    give_styles(deck)
    deck.master(TITLE_AND_BODY, background(1001, "bg1"))
    deck.layout(2, "".join(held(50 + n, kind, idx, 200000, 200000 + 1200000 * n, fill)
                           for n, (kind, idx, fill) in enumerate((("title", None, "FFB060"), ("body", 1, "60E0E0")))))
    for number, alone in enumerate(OUTLINED_SLIDES, 1):
        titled = any(kind == "title" for kind, _ in alone)
        shapes = "" if titled else held(10, "title", None, 0, 0, said=f"Heading {number}")
        shapes += held(11, "body", 1, 0, 0, said=f"Paired words {number}")
        shapes += "".join(held(20 + n, kind, idx, 0, 0, said=f"Alone {kind or 'content'} {number}")
                          for n, (kind, idx) in enumerate(alone))
        deck.slide(2, shapes)
    deck.save(out, "outlined")
