"""Writes wrap.pptx: text boxes as wide as the fit deck's `one` node text rectangle (164.96 pt) with
its insets (0.3 of the size), each holding 「Build 構築」 in Arial with an East Asian face, at 38
to 46 pt, one slide a face, so the reading shows which words each size puts on the first line.

Usage: python3 -I wrapbox.py <base.pptx> <out.pptx>
Prints the boxes as `slide face size top` lines; read_wrap.py reads them back.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck  # noqa: E402

BASE, OUT = sys.argv[1], sys.argv[2]
EMU = 12700
WIDTH = 164.9641
FACES = [("Meiryo", "構築"), ("Yu Gothic", "構築"), ("Malgun Gothic", "구축")]
SIZES = list(range(38, 47))

slides = []
for k, (face, word) in enumerate(FACES):
    shapes = []
    for i, size in enumerate(SIZES):
        top = 10 + i * 58
        inset = round(0.3 * size * EMU)
        shapes.append(
            f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 2}" name="b{size}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr><a:xfrm><a:off x="{40 * EMU}" y="{top * EMU}"/><a:ext cx="{round(WIDTH * EMU)}" cy="{56 * EMU}"/></a:xfrm>'
            '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
            f'<p:txBody><a:bodyPr wrap="square" lIns="{inset}" tIns="0" rIns="{inset}" bIns="0" anchor="t"><a:noAutofit/></a:bodyPr>'
            f'<a:lstStyle/><a:p><a:pPr><a:lnSpc><a:spcPct val="20000"/></a:lnSpc></a:pPr>'
            f'<a:r><a:rPr lang="en-US" sz="{size * 100}" kern="1200"><a:latin typeface="Arial"/><a:ea typeface="{face}"/></a:rPr>'
            f'<a:t>Build {word}</a:t></a:r></a:p></p:txBody></p:sp>'
        )
        print(k + 1, face, size, top)
    slides.append(Slide(slide_xml("".join(shapes)), relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))))
write_deck(BASE, OUT, slides)
