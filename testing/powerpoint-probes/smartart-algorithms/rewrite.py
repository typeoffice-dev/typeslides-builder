"""Swap each exported diagram's parts for its case's own and drop its drawing.

    python3 -I rewrite.py <cases.json> <exported.pptx> <out.pptx>

For slide i the data model becomes the case's tree, the layout definition the case's, the
color definition the case's when it names one, and the slide's drawing relationship, the
drawing part and its content type are removed, so PowerPoint has only the definitions.
"""
import json
import os
import posixpath
import re
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from cases import colors_def, esc, layout_def  # noqa: E402

REL = re.compile(r'<Relationship [^>]*?Id="([^"]+)"[^>]*?Type="([^"]+)"[^>]*?Target="([^"]+)"[^>]*/>')
KINDS = {
    "diagramData": "data",
    "diagramLayout": "layout",
    "diagramColors": "colors",
    "diagramQuickStyle": "style",
    "diagramDrawing": "drawing",
}


def data_model(case, layout_id, colors_id):
    """The data model XML of `case["data"]`: a doc point, one point per node (assistants
    typed `asst`), and for each parent link a connection with its two transition points."""
    pts, cxns = [], []
    counter = [0]

    def nid(prefix):
        counter[0] += 1
        return "{%s-0000-4000-8000-%012d}" % (prefix, counter[0])

    def text(t):
        return (f'<dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{esc(t)}</a:t>'
                "</a:r></a:p></dgm:t>")

    empty = '<dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US"/></a:p></dgm:t>'
    doc = nid("00000000")
    pts.append(
        f'<dgm:pt modelId="{doc}" type="doc"><dgm:prSet loTypeId="{layout_id}" loCatId="list" '
        f'qsTypeId="urn:typeslides.dev/smartart/quickstyle/simple" qsCatId="simple" '
        f'csTypeId="{colors_id}" csCatId="accent1"/><dgm:spPr/>{empty}</dgm:pt>'
    )

    def add(parent, item, order):
        me = nid("11111111")
        kind = ' type="asst"' if item.get("asst") else ""
        pts.append(f'<dgm:pt modelId="{me}"{kind}><dgm:prSet/><dgm:spPr/>{text(item["text"])}</dgm:pt>')
        cx, par, sib = nid("22222222"), nid("33333333"), nid("44444444")
        pts.append(f'<dgm:pt modelId="{par}" type="parTrans" cxnId="{cx}"><dgm:prSet/><dgm:spPr/>{empty}</dgm:pt>')
        pts.append(f'<dgm:pt modelId="{sib}" type="sibTrans" cxnId="{cx}"><dgm:prSet/><dgm:spPr/>{empty}</dgm:pt>')
        cxns.append(f'<dgm:cxn modelId="{cx}" srcId="{parent}" destId="{me}" srcOrd="{order}" destOrd="0" '
                    f'parTransId="{par}" sibTransId="{sib}"/>')
        for k, child in enumerate(item.get("items", [])):
            add(me, child, k)

    for k, item in enumerate(case["data"]):
        add(doc, item, k)
    return (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
        '<dgm:dataModel xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram">'
        f'<dgm:ptLst>{"".join(pts)}</dgm:ptLst><dgm:cxnLst>{"".join(cxns)}</dgm:cxnLst>'
        "<dgm:bg/><dgm:whole/></dgm:dataModel>"
    )


def main(cases_path, src, dst):
    cases = json.load(open(cases_path))
    zin = zipfile.ZipFile(src)
    files = {n: zin.read(n) for n in zin.namelist()}
    drop = set()
    for case in cases:
        slide = f"ppt/slides/slide{case['slide']}.xml"
        rels_name = f"ppt/slides/_rels/slide{case['slide']}.xml.rels"
        rels = files[rels_name].decode()
        parts = {}
        for rid, typ, target in REL.findall(rels):
            kind = KINDS.get(typ.rsplit("/", 1)[-1])
            if kind:
                parts[kind] = (rid, posixpath.normpath(posixpath.join("ppt/slides", target)))
        layout_id = f"urn:typeslides.dev/smartart-probe/{case['key']}"
        colors_id = "urn:typeslides.dev/smartart/colors/accent1"
        if case.get("colors"):
            meth, colours, hue = case["colors"]
            colors_id = f"urn:typeslides.dev/smartart-probe/colors/{case['key']}"
            files[parts["colors"][1]] = colors_def(case["key"], meth, colours, hue).encode()
        if case.get("uid"):
            # A whole definition kept as it is, under its own id.
            layout_id = case["uid"]
            layout = case["layout"]
        else:
            layout = layout_def(case["key"], case["layout"])
        files[parts["layout"][1]] = layout.encode()
        files[parts["data"][1]] = data_model(case, layout_id, colors_id).encode()
        if "drawing" in parts:
            rid, target = parts["drawing"]
            rels = re.sub(rf'<Relationship [^>]*?Id="{rid}"[^>]*/>', "", rels)
            drop.add(target)
        files[rels_name] = rels.encode()
        assert slide in files
    ct = files["[Content_Types].xml"].decode()
    for target in drop:
        ct = re.sub(rf'<Override PartName="/{re.escape(target)}"[^>]*/>', "", ct)
    files["[Content_Types].xml"] = ct.encode()
    with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as z:
        for name in zin.namelist():
            if name not in drop:
                z.writestr(name, files[name])


if __name__ == "__main__":
    main(*sys.argv[1:4])
