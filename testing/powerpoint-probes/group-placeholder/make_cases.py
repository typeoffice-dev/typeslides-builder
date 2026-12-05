import sys, os, copy
from lxml import etree
from pptx import Presentation
from pptx.util import Cm, Emu
from pptx.chart.data import CategoryChartData
from pptx.enum.chart import XL_CHART_TYPE
from pptx.enum.shapes import MSO_SHAPE
from pptx.oxml.ns import qn
out=sys.argv[1]
def base():
    prs=Presentation()
    s=prs.slides.add_slide(prs.slide_layouts[1])  # Title and Content
    s.shapes.title.text='Title placeholder'
    s.placeholders[1].text='Body placeholder'
    return prs,s
def rect(s):
    r=s.shapes.add_shape(MSO_SHAPE.RECTANGLE,Cm(20),Cm(14),Cm(3),Cm(2)); r.name='Probe rect'; return r
def wrap(s, shapes, name='Probe group'):
    # Build p:grpSp by hand with an identity child coordinate system over the whole slide.
    tree=s.shapes._spTree
    W,H=9144000,6858000
    xml=(f'<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
         f'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">'
         f'<p:nvGrpSpPr><p:cNvPr id="900" name="{name}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
         f'<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{W}" cy="{H}"/>'
         f'<a:chOff x="0" y="0"/><a:chExt cx="{W}" cy="{H}"/></a:xfrm></p:grpSpPr></p:grpSp>')
    g=etree.fromstring(xml)
    first=shapes[0]._element
    first.addprevious(g)
    for sh in shapes: g.append(sh._element)
def give_xfrm(ph, x, y, cx, cy):
    spPr=ph._element.spPr
    xfrm=etree.SubElement(spPr, qn('a:xfrm'))
    spPr.insert(0, xfrm)
    etree.SubElement(xfrm, qn('a:off'), x=str(x), y=str(y)); etree.SubElement(xfrm, qn('a:ext'), cx=str(cx), cy=str(cy))
prs,s=base(); prs.save(os.path.join(out,'A_control.pptx'))
prs,s=base(); wrap(s,[s.shapes.title, rect(s)]); prs.save(os.path.join(out,'B1_title_ph_inherit_in_group.pptx'))
prs,s=base(); give_xfrm(s.shapes.title, Cm(2), Cm(1), Cm(20), Cm(3)); wrap(s,[s.shapes.title, rect(s)]); prs.save(os.path.join(out,'B2_title_ph_xfrm_in_group.pptx'))
prs,s=base(); wrap(s,[s.placeholders[1], rect(s)]); prs.save(os.path.join(out,'C_body_ph_inherit_in_group.pptx'))
prs,s=base(); t=s.shapes.add_table(2,2,Cm(2),Cm(12),Cm(8),Cm(3)); t.name='Probe table'; s.shapes.add_group_shape([t, rect(s)]); prs.save(os.path.join(out,'D_table_in_group.pptx'))
prs,s=base(); cd=CategoryChartData(); cd.categories=['a','b']; cd.add_series('s',(1,2))
ch=s.shapes.add_chart(XL_CHART_TYPE.COLUMN_CLUSTERED,Cm(2),Cm(10),Cm(8),Cm(6),cd); ch.name='Probe chart'
s.shapes.add_group_shape([ch, rect(s)]); prs.save(os.path.join(out,'E_chart_in_group.pptx'))
