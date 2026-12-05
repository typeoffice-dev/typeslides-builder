"""Writes probe decks that add a SmartArt to a deck: a data model, and layout, quick
style and colors definitions that carry only their built-in uniqueId and the least the
schema requires, with no drawing cache. PowerPoint drawing the diagram from its own
built-in definitions is the question.

Usage: python3 make_probe.py <base.pptx> <out-dir>
"""
import sys, zipfile, os

A = 'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"'
DGM = 'xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram"'
R = 'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
LAYOUT = "urn:microsoft.com/office/officeart/2005/8/layout/{}"
STYLE = "urn:microsoft.com/office/officeart/2005/8/quickstyle/simple1"
COLORS = "urn:microsoft.com/office/officeart/2005/8/colors/accent1_2"

def guid(n):
    return "{%08X-0000-4000-8000-%012X}" % (n, n)

def body(text):
    run = f'<a:r><a:rPr lang="ko-KR"/><a:t>{text}</a:t></a:r>' if text else '<a:endParaRPr lang="ko-KR"/>'
    return f'<dgm:t><a:bodyPr/><a:lstStyle/><a:p>{run}</a:p></dgm:t>'

def data(layout, items):
    pts = [f'<dgm:pt modelId="{guid(1)}" type="doc"><dgm:prSet loTypeId="{LAYOUT.format(layout)}" loCatId="list" qsTypeId="{STYLE}" qsCatId="simple" csTypeId="{COLORS}" csCatId="accent1"/><dgm:spPr/>{body("")}</dgm:pt>']
    cxns = []
    for i, text in enumerate(items):
        n, p, s, c = 100 + i, 200 + i, 300 + i, 400 + i
        pts.append(f'<dgm:pt modelId="{guid(n)}"><dgm:prSet phldrT="[Text]"/><dgm:spPr/>{body(text)}</dgm:pt>')
        pts.append(f'<dgm:pt modelId="{guid(p)}" type="parTrans" cxnId="{guid(c)}"><dgm:prSet/><dgm:spPr/>{body("")}</dgm:pt>')
        pts.append(f'<dgm:pt modelId="{guid(s)}" type="sibTrans" cxnId="{guid(c)}"><dgm:prSet/><dgm:spPr/>{body("")}</dgm:pt>')
        cxns.append(f'<dgm:cxn modelId="{guid(c)}" srcId="{guid(1)}" destId="{guid(n)}" srcOrd="{i}" destOrd="0" parTransId="{guid(p)}" sibTransId="{guid(s)}"/>')
    return f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<dgm:dataModel {DGM} {A}><dgm:ptLst>{"".join(pts)}</dgm:ptLst><dgm:cxnLst>{"".join(cxns)}</dgm:cxnLst><dgm:bg/><dgm:whole/></dgm:dataModel>'

def layout_def(layout):
    return f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<dgm:layoutDef {DGM} {A} uniqueId="{LAYOUT.format(layout)}"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="list" pri="400"/></dgm:catLst><dgm:layoutNode name="diagram"/></dgm:layoutDef>'

STYLE_DEF = f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<dgm:styleDef {DGM} {A} uniqueId="{STYLE}"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="simple" pri="10100"/></dgm:catLst><dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></dgm:scene3d><dgm:styleLbl name="node0"><dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></dgm:scene3d><dgm:sp3d/><dgm:txPr/><dgm:style><a:lnRef idx="2"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef><a:fillRef idx="1"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef><a:effectRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></dgm:style></dgm:styleLbl></dgm:styleDef>'
COLORS_DEF = f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<dgm:colorsDef {DGM} {A} uniqueId="{COLORS}"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="accent1" pri="11200"/></dgm:catLst><dgm:styleLbl name="node0"><dgm:fillClrLst meth="repeat"><a:schemeClr val="accent1"/></dgm:fillClrLst><dgm:linClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:linClrLst><dgm:effectClrLst/><dgm:txLinClrLst/><dgm:txFillClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:txFillClrLst><dgm:txEffectClrLst/></dgm:styleLbl></dgm:colorsDef>'

FRAME = f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="77" name="SmartArt"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="1000000" y="1600000"/><a:ext cx="8000000" cy="4000000"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram"><dgm:relIds {DGM} {R} r:dm="rIdD1" r:lo="rIdD2" r:qs="rIdD3" r:cs="rIdD4"/></a:graphicData></a:graphic></p:graphicFrame>'
RELS = '<Relationship Id="rIdD1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData" Target="../diagrams/data1.xml"/><Relationship Id="rIdD2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramLayout" Target="../diagrams/layout1.xml"/><Relationship Id="rIdD3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramQuickStyle" Target="../diagrams/quickStyle1.xml"/><Relationship Id="rIdD4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramColors" Target="../diagrams/colors1.xml"/>'
TYPES = ''.join(f'<Override PartName="/ppt/diagrams/{n}1.xml" ContentType="application/vnd.openxmlformats-officedocument.drawingml.{t}+xml"/>' for n, t in [("data", "diagramData"), ("layout", "diagramLayout"), ("quickStyle", "diagramStyle"), ("colors", "diagramColors")])

if __name__ == "__main__":
    base, out_dir = sys.argv[1], sys.argv[2]
    for layout in ["default", "process1", "cycle2"]:
        out = os.path.join(out_dir, f"smartart-{layout}.pptx")
        zi = zipfile.ZipFile(base)
        zo = zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED)
        for i in zi.infolist():
            d = zi.read(i)
            if i.filename == "ppt/slides/slide1.xml":
                d = d.replace(b"</p:spTree>", FRAME.encode() + b"</p:spTree>", 1)
            if i.filename == "ppt/slides/_rels/slide1.xml.rels":
                d = d.replace(b"</Relationships>", RELS.encode() + b"</Relationships>", 1)
            if i.filename == "[Content_Types].xml":
                d = d.replace(b"</Types>", TYPES.encode() + b"</Types>", 1)
            zo.writestr(i.filename, d)
        zo.writestr("ppt/diagrams/data1.xml", data(layout, ["계획", "실행", "검토"]))
        zo.writestr("ppt/diagrams/layout1.xml", layout_def(layout))
        zo.writestr("ppt/diagrams/quickStyle1.xml", STYLE_DEF)
        zo.writestr("ppt/diagrams/colors1.xml", COLORS_DEF)
        zo.close()
        print(out)
