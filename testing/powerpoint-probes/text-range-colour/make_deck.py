"""Writes a deck whose slides change a colour of one paragraph of a shape's text (`p:animClr`
on a `p:txEl`/`p:pRg` target) after the slide starts, to read in PowerPoint's movie what the
change paints: the shape's fill, its line, the paragraph's letters or nothing.

Slides, each with the base probe shape (a blue box with a red outline and two paragraphs of
white text): 1 `fillcolor` of paragraph 0, 2 `stroke.color` of paragraph 0, 3 `fillcolor` of
the whole shape, 4 `style.color` of paragraph 0, 5 `stroke.color` of the whole shape. Each
change starts 500 ms after the slide and lasts 1000 ms to yellow (FFFF00), held; each slide
advances 2500 ms after it starts.

Usage: python3 -I make_deck.py <out.pptx>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
sys.path.insert(0, os.path.join(HERE, "..", "animation-xml"))

from probe_deck import Slide, relationships, slide_xml, write_deck, LAYOUT_REL  # noqa: E402
from make_base import BASE, shape  # noqa: E402

CASES = [
    ("fillcolor", True),
    ("stroke.color", True),
    ("fillcolor", False),
    ("style.color", True),
    ("stroke.color", False),
]


def timing(attr, paragraph):
    target = '<p:spTgt spid="2">' + ('<p:txEl><p:pRg st="0" end="0"/></p:txEl>' if paragraph else "") + "</p:spTgt>"
    effect = (
        '<p:par><p:cTn id="5" presetID="19" presetClass="emph" presetSubtype="0" fill="hold" nodeType="afterEffect">'
        '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        '<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr><p:cTn id="6" dur="1000" fill="hold"/>'
        f'<p:tgtEl>{target}</p:tgtEl><p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr>'
        '<p:to><a:srgbClr val="FFFF00"/></p:to></p:animClr>'
        '</p:childTnLst></p:cTn></p:par>'
    )
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
        '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
        '<p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond></p:stCondLst><p:childTnLst>'
        '<p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="500"/></p:stCondLst><p:childTnLst>'
        + effect
        + '</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>'
        '</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
        '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
        '</p:childTnLst></p:cTn></p:par></p:tnLst>'
        '<p:bldLst>' + ('<p:bldP spid="2" grpId="0" build="p"/>' if paragraph else '<p:bldP spid="2" grpId="0" animBg="1"/>') + '</p:bldLst></p:timing>'
    )


def main(path):
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    slides = []
    for attr, paragraph in CASES:
        xml = slide_xml(shape()).replace("</p:clrMapOvr></p:sld>", "</p:clrMapOvr>"
            '<p:transition advClick="0" advTm="2500"/>' + timing(attr, paragraph) + "</p:sld>")
        slides.append(Slide(xml, rels))
    write_deck(BASE, path, slides)


if __name__ == "__main__":
    main(sys.argv[1])
