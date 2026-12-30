"""Slides' placeholders whose pair on the layout, or whose placeholder on the master, has no text body."""

import re

from orphan_cases import give_styles, held
from placeholder_parts import empty_master, themed_deck
from pptx_deck import background

FORMS = [("title", None), ("body", 1), ("dt", 10)]


def in_a_column(first, x, fill=None, layout=None, own_box=False):
    """A title, a body and a date; on a slide of `layout` each says where it stands."""
    def said(kind):
        return f"L{layout} {'own' if own_box else 'no'} box {kind}" if layout else ""

    return "".join(held(first + n, kind, idx, x, 200000 + 1300000 * n, fill, said=said(kind), own_box=own_box)
                   for n, (kind, idx) in enumerate(FORMS))


def without_bodies(shapes):
    return re.sub(r"<p:txBody>.*?</p:txBody>", "", shapes, flags=re.S)


def bodiless(out):
    """Two slides, without and with boxes of their own, on a layout with text bodies (2) and on one without (3). Only
    the layout's placeholders lack one for the first slide of `bodiless-layout`, only the master's for the first of
    `bodiless-master`."""
    for name, master_has_bodies, layouts in (("bodiless-layout", True, (3, 2)), ("bodiless-master", False, (2, 3))):
        deck = themed_deck("Arial")
        empty_master(deck)
        give_styles(deck)
        on_master = in_a_column(60, 6200000, "FFC0C0")
        deck.master(on_master if master_has_bodies else without_bodies(on_master), background(1001, "bg1"))
        on_layout = in_a_column(50, 3300000, "DDDDDD")
        deck.layout(2, on_layout)
        deck.layout(3, without_bodies(on_layout))
        for layout in layouts:
            for own_box in (False, True):
                deck.slide(layout, in_a_column(10, 100000, layout=layout, own_box=own_box))
        deck.save(out, name)
