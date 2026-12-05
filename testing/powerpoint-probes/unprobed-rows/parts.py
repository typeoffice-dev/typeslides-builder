"""The parts the unprobed-rows decks are built of: relationship and content types, the
extension URI each element is written under (README.md says which of them PowerPoint 16.114 was
measured to read), and the shapes, pictures and groups the slides hold.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from probe_deck import LAYOUT_REL, png, relationships, xfrm  # noqa: E402

IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
OLE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject"
CONTROL_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/control"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
OLE_TYPE = "application/vnd.openxmlformats-officedocument.oleObject"
ACTIVEX_TYPE = "application/vnd.ms-office.activeX+xml"
EXT = {
    "signatureLine": ("{F385189D-CB6C-4498-A905-10932F83BE7A}", "a15", "http://schemas.microsoft.com/office/drawing/2012/main"),
    "objectPr": ("{837473B0-CC2E-450a-ABE3-18F120FF3D37}", "a15", "http://schemas.microsoft.com/office/drawing/2012/main"),
    "backgroundPr": ("{A998136B-4AC2-44c3-8CCF-79AB77ABDD1D}", "a15", "http://schemas.microsoft.com/office/drawing/2012/main"),
    "nonVisualGroupProps": ("{F59B8463-F414-42e2-B3A4-FFEF48DC7170}", "a15", "http://schemas.microsoft.com/office/drawing/2012/main"),
    "liveFeedProps": ("{51228E76-BA90-4043-B771-695A4F85340A}", "alf", "http://schemas.microsoft.com/office/drawing/2021/livefeed"),
    "imageFormula": ("{53484399-7A02-498B-ADA4-41CD10E50FAC}", "aif", "http://schemas.microsoft.com/office/drawing/2022/imageformula"),
    "lineSketchStyleProps": ("{C807C97D-BFC1-408E-A445-0C87EB9F89A2}", "ask", "http://schemas.microsoft.com/office/drawing/2018/sketchyshapes"),
    "phTypeExt": ("{56F484CC-4922-43CF-B6FB-B326C6A72FC8}", "p232", "http://schemas.microsoft.com/office/powerpoint/2023/02/main"),
}


def ext(name, attrs="", inner="", tag="a"):
    """An extension list holding `name` under the URI of [`EXT`]."""
    uri, prefix, ns = EXT[name]
    body = f"<{prefix}:{name} xmlns:{prefix}=\"{ns}\"{attrs}>{inner}</{prefix}:{name}>"
    return f'<{tag}:extLst><{tag}:ext uri="{uri}">{body}</{tag}:ext></{tag}:extLst>'


def layout_rels(*extra):
    return relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"), *extra)


def quadrants(x, y):
    return [(255, 0, 0), (0, 160, 0), (0, 0, 255), (255, 200, 0)][(x >= 40) + 2 * (y >= 25)]


PICTURE = png(80, 50, quadrants)


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def rect(sid, box, fill, *, line="", effects="", text="", nv_ext="", geom='<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'):
    body = (f'<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="1800"/>'
            f'<a:t>{text}</a:t></a:r></a:p></p:txBody>' if text else "")
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Shape {sid}">{nv_ext}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(*box)}{geom}{fill}{line}{effects}</p:spPr>{body}</p:sp>')


def picture(sid, box, rid="rId2", pic_ext="", nv_ext=""):
    return (f'<p:pic><p:nvPicPr><p:cNvPr id="{sid}" name="Picture {sid}">{nv_ext}</p:cNvPr><p:cNvPicPr>{pic_ext}</p:cNvPicPr>'
            f'<p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>')


def group(sid, box, children, grp_ext="", sp_pr=""):
    x, y, w, h = box
    return (f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{sid}" name="Group {sid}"/><p:cNvGrpSpPr>{grp_ext}</p:cNvGrpSpPr><p:nvPr/>'
            f'</p:nvGrpSpPr><p:grpSpPr>{xfrm(x, y, w, h).replace("</a:xfrm>", "")}'
            f'<a:chOff x="{round(x * 12700)}" y="{round(y * 12700)}"/><a:chExt cx="{round(w * 12700)}" cy="{round(h * 12700)}"/></a:xfrm>'
            f'{sp_pr}</p:grpSpPr>{children}</p:grpSp>')
