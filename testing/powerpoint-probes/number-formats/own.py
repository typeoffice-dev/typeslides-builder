"""Labels of single points: what a `c:dLbl` states of its own beside the labels of its series, and which number format it is written by."""

from chart_xml import UNSEEN, UNSEEN_NAMES, UNSEEN_VALUES, bars, chart_space, number_format, numbers, series, shown, text_look, words
from places import CELLS, LABEL, LABELS_URI, OWN, SIZE, field, said

VALUES = ("1234.567", "-5", "0.255")
GROUPS = ((LABEL, False), (LABEL, True), ("0%", False), None)
LOOKS = text_look(SIZE, colour="C00000")
MOVED = '<c:layout><c:manualLayout><c:x val="0.02"/><c:y val="0.03"/></c:manualLayout></c:layout>'
POSITION = '<c:dLblPos val="inEnd"/>'
VALUE = shown("val")
TYPED = f"<c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p>{said('[')}{field('VALUE', 1)}{said(']')}</a:p></c:rich></c:tx>"
EXTENDED = f'<c:extLst><c:ext uri="{LABELS_URI}"/></c:extLst>'

# What the label of the first point states, after its `c:idx`.
STATED = {
    "place": MOVED,
    "place and parts": MOVED + VALUE,
    "place, position and parts": MOVED + POSITION + VALUE + EXTENDED,
    "empty place and parts": "<c:layout/>" + VALUE,
    "position": POSITION,
    "position and parts": POSITION + VALUE,
    "value shown": '<c:showVal val="1"/>',
    "parts": VALUE,
    "parts and separator": VALUE + "<c:separator>|</c:separator>",
    "fill and parts": UNSEEN + VALUE,
    "text and parts": text_look(SIZE) + VALUE,
    "fill, text and parts": UNSEEN + text_look(SIZE) + VALUE,
    "linked format and parts": number_format(OWN, True) + VALUE,
    "format and parts": number_format(OWN, False) + VALUE,
    "linked format, place and parts": MOVED + number_format(OWN, True) + VALUE,
    "field and parts": TYPED + VALUE,
    "field, linked format and parts": TYPED + number_format(OWN, True) + VALUE,
}


def chart(stated, group, whole=None):
    """A bar chart whose first point's label states `stated`, beside labels of the series that state the (code, linked) `group`."""
    code, linked = group or (None, False)
    one = f'<c:dLbl><c:idx val="0"/>{STATED[stated]}</c:dLbl>'
    held = f'<c:dLbls>{one}{number_format(code, linked)}{UNSEEN}{LOOKS}<c:dLblPos val="inBase"/>{VALUE}</c:dLbls>'
    body = f'{UNSEEN}<c:invertIfNegative val="0"/>{held}<c:cat>{words(("a", "b", "d"))}</c:cat><c:val>{numbers(VALUES, CELLS)}</c:val>'
    all_of = f"<c:dLbls>{number_format(*whole)}{UNSEEN}{LOOKS}{VALUE}</c:dLbls>" if whole else ""
    return chart_space(bars(series(body), labels=all_of) + UNSEEN_NAMES + UNSEEN_VALUES, size=SIZE)


def charts():
    for group in GROUPS:
        for stated in STATED:
            yield {"place": "own label", "stated": stated, "group": group, "cells": CELLS, "values": VALUES}, chart(stated, group)
    for stated in ("place and parts", "parts", "fill, text and parts"):
        yield {"place": "own label", "stated": stated, "group": None, "whole": ('0.0"g"', False), "cells": CELLS, "values": VALUES}, chart(stated, None, ('0.0"g"', False))
