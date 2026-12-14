"""Two pictures that swap places across a morph: a red and a blue image, unnamed (Picture 2,
Picture 3 on one slide, Picture 4, Picture 5 on the other), so only their content can pair them.

Usage: python3 -I pictures.py <out.pptx>
"""
import os
import sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, png, relationships, write_deck, xfrm
BASE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = ('xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
      'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
      'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
      'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"')
def pic(i, rel, box):
    return (f'<p:pic><p:nvPicPr><p:cNvPr id="{i}" name="Picture {i}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
            f'<p:blipFill><a:blip r:embed="{rel}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>')
def slide(tree, transition):
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="808080"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>'
            f'<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}</p:sld>')
red = png(64, 64, lambda x, y: (255, 0, 0))
blue = png(64, 64, lambda x, y: (0, 0, 255))
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                     ("rIdR", IMAGE_REL, "../media/red.png"), ("rIdB", IMAGE_REL, "../media/blue.png"))
L, R = (80, 170, 200, 200), (680, 170, 200, 200)
a = slide(pic(2, "rIdR", L) + pic(3, "rIdB", R), '<p:transition advClick="0" advTm="2000"/>')
morph = ('<p:transition spd="slow" advClick="0" advTm="2000" p14:dur="2000">'
         '<p159:morph xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" option="byObject"/></p:transition>')
b = slide(pic(4, "rIdB", L) + pic(5, "rIdR", R), morph)
media = {"red.png": red, "blue.png": blue}
write_deck(BASE, sys.argv[1], [Slide(a, rels, media), Slide(b, rels, media)])
