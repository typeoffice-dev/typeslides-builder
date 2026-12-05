"""Writes the variants of a deck that settle when PowerPoint applies a master's text
styles to a slide's title: the master's title placeholder, the layout's, both or neither
given an empty text body.

Usage: python3 -I variants.py <deck.pptx> <out-dir>

The deck's first layout and its master each hold a title placeholder with no text body,
as TypeSlides wrote them before it filled placeholder bodies.
"""
import os
import re
import sys
import zipfile

BODY = b"<p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>"
TITLE = rb'(<p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr(?:/>|>.*?</p:spPr>))'

src, out = sys.argv[1], sys.argv[2]
for name, layout, master in [("neither", False, False), ("layout", True, False), ("master", False, True), ("both", True, True)]:
    deck = zipfile.ZipFile(src)
    with zipfile.ZipFile(os.path.join(out, f"{name}.pptx"), "w", zipfile.ZIP_DEFLATED) as o:
        for n in deck.namelist():
            d = deck.read(n)
            if (layout and n == "ppt/slideLayouts/slideLayout1.xml") or (master and n == "ppt/slideMasters/slideMaster1.xml"):
                d = re.sub(TITLE, rb"\1" + BODY, d, count=1, flags=re.S)
            o.writestr(n, d)
    print(name)
