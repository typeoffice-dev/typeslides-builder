"""A two-slide morph probe: one group of the same name on both slides whose two children (a red
and a blue box, named "Red" and "Blue") swap places inside it, the group's own box unchanged.

Usage: python3 -I groups.py <out.pptx>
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


def box(i, name, rect, rgb):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(*rect)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
            f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>')


def group(children):
    g = xfrm(80, 170, 800, 200).replace("<a:xfrm>", "<a:xfrm>", 1)
    off = '<a:chOff x="1016000" y="2159000"/><a:chExt cx="10160000" cy="2540000"/>'
    g = g.replace("</a:xfrm>", off + "</a:xfrm>")
    return (f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="Group 1"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
            f'<p:grpSpPr>{g}</p:grpSpPr>{children}</p:grpSp>')


def slide(tree, transition):
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="808080"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>'
            f'<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}</p:sld>')


L, R = (80, 170, 200, 200), (680, 170, 200, 200)
rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
a = slide(group(box(3, "Red", L, "FF0000") + box(4, "Blue", R, "0000FF")), '<p:transition advClick="0" advTm="2000"/>')
morph = ('<p:transition spd="slow" advClick="0" advTm="2000" p14:dur="2000">'
         '<p159:morph xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" option="byObject"/></p:transition>')
b = slide(group(box(3, "Red", R, "FF0000") + box(4, "Blue", L, "0000FF")), morph)
write_deck(BASE, sys.argv[1], [Slide(a, rels), Slide(b, rels)])
