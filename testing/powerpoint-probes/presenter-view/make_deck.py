"""Writes the deck the ink keep probe draws on (README.md): two slides over latin-bullets.pptx's
masters, each with one line of text near its top and nothing where the strokes go.

Usage: python3 -I make_deck.py <out.pptx>
"""

import os
import sys

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ink-keep")
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")


def text_box(number):
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="TextBox 1"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(63, 39, 709, 63)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        '<p:txBody><a:bodyPr wrap="none"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="3200"/>'
        f"<a:t>Ink probe slide {number}</a:t></a:r></a:p></p:txBody></p:sp>"
    )


def main():
    slides = [
        Slide(slide_xml(text_box(n)), relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))
        for n in (1, 2, 3)
    ]
    write_deck(BASE, sys.argv[1], slides)


if __name__ == "__main__":
    main()
