"""Writes <name>.pptx for each of the texts below and states.json into <out-dir>: which texts change how PowerPoint lays
out the other boxes of their deck.

A deck holds two slides of twenty-four equal readers, and between them a slide of as many boxes, or cells, of the text
its name says. A reader holds `one two`, distributed, whose letters PowerPoint spreads or does not, and Japanese words of
which the full stop does not fit on the first line, which hangs or takes the letter before it down. The boxes of the
text are distributed as well, so that each tells how it was laid out itself. states.json holds the place of every box in
points.

Usage: python3 -I make_state_decks.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402
from text_boxes import BASE, E, FIXTURES_COMMIT, body_xml, box_xml, japanese, korean, paragraph, paragraph_xml, run, with_default_text_style  # noqa: E402

WIDE, HIGH = 110, 90
PLACES = [(10 + 118 * column, 10 + 98 * row, WIDE, HIGH) for row in range(4) for column in range(6)]
READER = [("dist", paragraph("one two")), ("l", paragraph(japanese("吾輩猫名前未無。何処生見")))]
WITH_LIGATURES = ("Calibri", "Calibri Light", "Cambria", "Candara", "Corbel", "Constantia")


def spread(face, text):
    return [("dist", paragraph(run(text, face=face)))]


# The paragraphs of the boxes of each text, given in turn to its twenty-four places.
TEXTS = {
    "calibri": [spread("Calibri", "one two")],
    "calibri-ligatures": [spread("Calibri", "office two")],
    "marks": [spread("Arial", "cafe\u0301 two")],
    "arial-letters": [spread("Arial", "office two")],
    "faces": [spread(face, "one two") for face in WITH_LIGATURES[1:]] + [spread("Times New Roman", "one two")],
    "faces-ligatures": [spread(face, "office two") for face in WITH_LIGATURES[1:]] + [spread("Times New Roman", "office two")],
    "korean-and-calibri": [[("just", paragraph(run("한글과 2024 단어가 함께 놓인 줄", face="Calibri", ea="Malgun Gothic", lang="ko-KR")))],
                           [("just", paragraph(korean("모든 국민은 법 앞에 평등하다")))]],
}


def boxes(texts, name):
    out = []
    for i, place in enumerate(PLACES):
        text = "".join(paragraph_xml(p, algn, None) for algn, p in texts[i % len(texts)])
        frame = body_xml([], "l", None, 'wrap="square"', (0, 0, 0, 0), "<a:noAutofit/>").replace("</p:txBody>", text + "</p:txBody>")
        out.append(box_xml(i + 2, name, place, frame, 0))
    return "".join(out)


def cells():
    """The reader in the cells of a table."""
    cell = f'<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{"".join(paragraph_xml(p, algn, None) for algn, p in READER)}</a:txBody><a:tcPr/></a:tc>'
    rows = f'<a:tr h="{HIGH * E}">{cell * 6}</a:tr>' * 4
    grid = f'<a:gridCol w="{WIDE * E}"/>' * 6
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="table"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(10, 10, WIDE * 6, HIGH * 4, "p:xfrm")}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">'
        f"<a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{rows}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    base = deck_at(FIXTURES_COMMIT, BASE)
    readers = boxes([READER], "reader")
    between = {"nothing": [], "cells": [cells()], **{name: [boxes(texts, name)] for name, texts in TEXTS.items()}}
    for name, slides in between.items():
        write_deck(base, os.path.join(out, f"{name}.pptx"), [Slide(slide_xml(tree), rels) for tree in (readers, *slides, readers)], with_default_text_style(base))
    with open(os.path.join(out, "states.json"), "w") as f:
        json.dump({"places": PLACES, "decks": list(between)}, f)


if __name__ == "__main__":
    main()
