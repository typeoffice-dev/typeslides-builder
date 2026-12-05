"""Writes the base deck add_effects.applescript adds PowerPoint's own effects to: one slide per
effect it adds (fxList in add_effects.applescript, in order), each holding one filled and outlined
shape with two paragraphs of text in Latin, Hangul, kana and Han.

Usage: python3 -I make_base.py <out.pptx> <slide count>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import Slide, relationships, slide_xml, write_deck, xfrm, LAYOUT_REL  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")

PARAGRAPHS = [("Alpha bravo, charlie-delta.", "en-US"), ("가나 다라 かなカナ 漢字 mixed", "ko-KR")]


def shape():
    runs = "".join(
        f'<a:p><a:r><a:rPr lang="{lang}" sz="3600"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>'
        f'<a:latin typeface="Calibri"/></a:rPr><a:t>{text}</a:t></a:r></a:p>'
        for text, lang in PARAGRAPHS
    )
    return (
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(160, 120, 640, 300)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill>'
        '<a:ln w="76200"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill></a:ln></p:spPr>'
        '<p:txBody><a:bodyPr wrap="square" anchor="ctr"><a:noAutofit/></a:bodyPr><a:lstStyle/>'
        f"{runs}</p:txBody></p:sp>"
    )


def main(path, count):
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    write_deck(BASE, path, [Slide(slide_xml(shape()), rels) for _ in range(count)])


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]))
