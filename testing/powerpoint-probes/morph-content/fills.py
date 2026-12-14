"""A two-slide morph probe: !! pairs whose fills are gradients on one side or both.

Usage: python3 -I fills.py <out.pptx>
"""
import os
import sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from probe_deck import LAYOUT_REL, Slide, relationships, write_deck, xfrm
BASE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = ('xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
      'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
      'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
      'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"')
def grad(c1, c2, ang):
    return (f'<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:srgbClr val="{c1}"/></a:gs>'
            f'<a:gs pos="100000"><a:srgbClr val="{c2}"/></a:gs></a:gsLst><a:lin ang="{ang*60000}" scaled="0"/></a:gradFill>')
def solid(c): return f'<a:solidFill><a:srgbClr val="{c}"/></a:solidFill>'
def sp(i, name, box, fill):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}<a:ln><a:noFill/></a:ln></p:spPr></p:sp>')
def slide(tree, transition=""):
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<p:sld {NS}><p:cSld><p:bg><p:bgPr>{solid("808080")}<a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>'
            f'<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}</p:sld>')
A = [("!!g2g", (40, 40, 260, 200), grad("FF0000", "0000FF", 0)),
     ("!!s2g", (340, 40, 260, 200), solid("00FF00")),
     ("!!g2s", (640, 40, 260, 200), grad("FFFF00", "000000", 90))]
B = [("!!g2g", (40, 300, 260, 200), grad("00FF00", "FFFFFF", 90)),
     ("!!s2g", (340, 300, 260, 200), grad("FF00FF", "00FFFF", 0)),
     ("!!g2s", (640, 300, 260, 200), solid("FFFFFF"))]
tree = lambda shapes: "".join(sp(i + 2, n, b, f) for i, (n, b, f) in enumerate(shapes))
morph = ('<p:transition spd="slow" advClick="0" advTm="2000" p14:dur="2000">'
         '<p159:morph xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" option="byObject"/></p:transition>')
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
write_deck(BASE, sys.argv[1], [Slide(slide(tree(A), '<p:transition advClick="0" advTm="2000"/>'), rels), Slide(slide(tree(B), morph), rels)])
