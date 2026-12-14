"""Writes a deck whose first slide records a click on a trigger shape in its event list
(`p14:showEvtLst`, `p14:triggerEvt type="onClick"`, [MS-PPTX] 2.3.3.31), for a movie export to show
whether PowerPoint replays it: the white button (spid 2) starts an interactive sequence that makes
the black box (spid 3) appear, and the record clicks the button 1 s into the slide. The slide stays
4 s (`advTm`); a second slide ends the movie.

Usage: python3 -I make_deck.py <out.pptx>
"""
import os
import sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from probe_deck import LAYOUT_REL, Slide, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = ('xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
      'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
      'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
      'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"')


def box(i, name, rect, rgb):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(*rect)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
            f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>')


TIMING = (
    '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
    '<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" '
    'nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt spid="2"/></p:tgtEl>'
    '</p:cond></p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst><p:par>'
    '<p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par>'
    '<p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par>'
    '<p:cTn id="5" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect">'
    '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold">'
    '<p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="3"/></p:tgtEl><p:attrNameLst>'
    '<p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to>'
    '</p:set></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>'
    '</p:childTnLst></p:cTn><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>'
    '</p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst><p:bldP spid="3" grpId="0" animBg="1"/>'
    '</p:bldLst></p:timing>'
)

EVENTS = (
    '<p:extLst><p:ext uri="{E180D4A7-C9FB-4DFB-919C-405C955672EB}"><p14:showEvtLst>'
    '<p14:triggerEvt type="onClick" time="1000" objId="2"/><p14:nullEvt time="3000" objId="2"/></p14:showEvtLst></p:ext></p:extLst>'
)


def slide(tree, transition="", timing="", ext=""):
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="808080"/></a:solidFill><a:effectLst/>'
            '</p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
            f'<p:grpSpPr/>{tree}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>'
            f'{transition}{timing}{ext}</p:sld>')


rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
first = slide(box(2, "Button", (80, 200, 200, 100), "FFFFFF") + box(3, "Box", (600, 200, 200, 100), "000000"),
              '<p:transition advClick="0" advTm="4000"/>', TIMING, EVENTS)
second = slide("", '<p:transition advClick="0" advTm="1000"/>')
write_deck(BASE, sys.argv[1], [Slide(first, rels), Slide(second, rels)])
