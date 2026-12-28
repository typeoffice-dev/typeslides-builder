"""Writes the deck of the browsed show probe (README.md): three slides shown in a window
(`p:browse`), each of a flat colour of its own with a white square in every corner, so a picture of
the window tells the slide, its box and whether anything is drawn over it. The first slide's box
appears on a click.

Usage: python3 -I make_deck.py <out.pptx>
"""

import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
PROPS_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps"
PROPS_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml"
COLOURS = ("C00000", "008000", "0000C0")
SLIDE = (960, 540)
CORNER = 40
BOX = (360, 200, 240, 140)
APPEAR = (
    '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
    '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
    '<p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst>'
    '<p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
    '<p:par><p:cTn id="5" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect">'
    '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold">'
    '<p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst>'
    "<p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val=\"visible\"/></p:to></p:set>"
    "</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn>"
    '<p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
    '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
    "</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
)


def square(spid, box, rgb="FFFFFF"):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="Box {spid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*box)}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'
        "<a:ln><a:noFill/></a:ln></p:spPr></p:sp>"
    )


def slide(number):
    w, h = SLIDE
    corners = [(x, y, CORNER, CORNER) for x in (0, w - CORNER) for y in (0, h - CORNER)]
    tree = "".join(square(10 + i, box) for i, box in enumerate(corners))
    colour = COLOURS[number - 1]
    background = f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'
    if number > 1:
        return slide_xml(tree, background)
    return slide_xml(tree + square(2, BOX), background).replace("</p:sld>", APPEAR + "</p:sld>")


def browsed(path):
    """States in the deck at `path` that it is shown browsed in a window."""
    props = (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<p:presentationPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:showPr><p:browse/><p:sldAll/></p:showPr>'
        "</p:presentationPr>"
    )
    with zipfile.ZipFile(path) as z:
        parts = {i.filename: z.read(i.filename) for i in z.infolist()}
    parts["ppt/presProps.xml"] = props.encode()
    types = parts["[Content_Types].xml"].decode()
    if "/ppt/presProps.xml" not in types:
        types = types.replace("</Types>", f'<Override PartName="/ppt/presProps.xml" ContentType="{PROPS_TYPE}"/></Types>')
    parts["[Content_Types].xml"] = types.encode()
    rels = parts["ppt/_rels/presentation.xml.rels"].decode()
    if not re.search(rf'Type="{re.escape(PROPS_REL)}"', rels):
        rels = rels.replace("</Relationships>", f'<Relationship Id="rIdProps" Type="{PROPS_REL}" Target="presProps.xml"/></Relationships>')
    parts["ppt/_rels/presentation.xml.rels"] = rels.encode()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in parts.items():
            z.writestr(name, data)


if __name__ == "__main__":
    layout = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    write_deck(BASE, sys.argv[1], [Slide(slide(n), layout) for n in (1, 2, 3)])
    browsed(sys.argv[1])
