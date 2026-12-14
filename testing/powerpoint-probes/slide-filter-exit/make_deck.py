"""Writes a deck whose shapes leave through the `slide` effect filter (`p:animEffect
transition="out" filter="slide(...)"`), and one that enters through it, to read in PowerPoint's
movie which way a leaving shape moves and what its edges show.

Slides, each with the base probe shape (a blue box with a red outline and two paragraphs of
white text): 1 entering `slide(fromBottom)`, 2 leaving `slide(fromBottom)`, 3 leaving
`slide(fromLeft)`, 4 leaving `slide(fromTop)`, 5 leaving `slide(fromRight)`. Each effect starts
500 ms after its slide and lasts 2000 ms; each slide advances 3500 ms after it starts.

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
    ("in", "fromBottom"),
    ("out", "fromBottom"),
    ("out", "fromLeft"),
    ("out", "fromTop"),
    ("out", "fromRight"),
]


def timing(transition, side):
    entering = transition == "in"
    cls = "entr" if entering else "exit"
    # An entrance starts hidden and is made visible; an exit is hidden at its end.
    visibility = (
        '<p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>'
        '<p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst>'
        '</p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>'
        if entering
        else '<p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="1999"/></p:stCondLst></p:cTn>'
        '<p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst>'
        '</p:cBhvr><p:to><p:strVal val="hidden"/></p:to></p:set>'
    )
    effect = (
        f'<p:par><p:cTn id="5" presetID="12" presetClass="{cls}" presetSubtype="4" fill="hold" nodeType="afterEffect">'
        '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        + visibility
        + f'<p:animEffect transition="{transition}" filter="slide({side})"><p:cBhvr><p:cTn id="7" dur="2000"/>'
        '<p:tgtEl><p:spTgt spid="2"/></p:tgtEl></p:cBhvr></p:animEffect>'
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
        '<p:bldLst><p:bldP spid="2" grpId="0" animBg="1"/></p:bldLst></p:timing>'
    )


def main(path):
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    slides = []
    for transition, side in CASES:
        xml = slide_xml(shape()).replace(
            "</p:clrMapOvr></p:sld>",
            '</p:clrMapOvr><p:transition advClick="0" advTm="3500"/>' + timing(transition, side) + "</p:sld>",
        )
        slides.append(Slide(xml, rels))
    write_deck(BASE, path, slides)


if __name__ == "__main__":
    main(sys.argv[1])
