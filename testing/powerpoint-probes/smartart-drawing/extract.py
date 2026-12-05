"""Read the dsp:drawing parts PowerPoint saved and write one JSON reading per case.

    python3 -I extract.py <cases.json> <saved-dir> <readings-dir>

`<saved-dir>/<layout>.pptx` is PowerPoint's copy of the deck `make_decks.py` wrote for that
layout. For each slide the diagram's drawing part is found through the slide's
`diagramDrawing` relationship, and each `dsp:sp` is written with the presentation point
PowerPoint made it for (its `presName` and the item it shows), its preset, offset,
extent, rotation, text rectangle, insets, anchor and paragraphs (level, alignment, margin, indent, size in hundredths of a
point, text). Lengths are EMU, rotation is 60000ths of a degree.
"""
import json
import os
import posixpath
import sys
import zipfile
import xml.etree.ElementTree as ET

NS = {
    "a": "http://schemas.openxmlformats.org/drawingml/2006/main",
    "dgm": "http://schemas.openxmlformats.org/drawingml/2006/diagram",
    "dsp": "http://schemas.microsoft.com/office/drawing/2008/diagram",
    "p": "http://schemas.openxmlformats.org/presentationml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "rel": "http://schemas.openxmlformats.org/package/2006/relationships",
}
DRAWING = "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing"
DATA = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData"


def rels(z, part):
    head, tail = posixpath.split(part)
    root = ET.fromstring(z.read(f"{head}/_rels/{tail}.rels"))
    out = {}
    for r in root.findall("rel:Relationship", NS):
        out[r.get("Id")] = (r.get("Type"), posixpath.normpath(posixpath.join(head, r.get("Target"))))
    return out


def slides(z):
    pres = ET.fromstring(z.read("ppt/presentation.xml"))
    by_id = rels(z, "ppt/presentation.xml")
    return [by_id[s.get(f"{{{NS['r']}}}id")][1] for s in pres.find("p:sldIdLst", NS)]


def xfrm(el):
    if el is None:
        return None
    off, ext = el.find("a:off", NS), el.find("a:ext", NS)
    return {
        "x": int(off.get("x")),
        "y": int(off.get("y")),
        "cx": int(ext.get("cx")),
        "cy": int(ext.get("cy")),
    }


def points(data):
    """Presentation points by model id: their presName and the item they show."""
    texts = {}
    for pt in data.find("dgm:ptLst", NS):
        t = pt.find("dgm:t", NS)
        if t is not None:
            texts[pt.get("modelId")] = "".join(x.text or "" for x in t.iter(f"{{{NS['a']}}}t"))
    out = {}
    for pt in data.find("dgm:ptLst", NS):
        if pt.get("type") == "pres":
            pr = pt.find("dgm:prSet", NS)
            assoc = pr.get("presAssocID")
            out[pt.get("modelId")] = {
                "presName": pr.get("presName"),
                "item": texts.get(assoc, ""),
            }
    return out


def shape(sp, pres):
    pr = sp.find("dsp:spPr", NS)
    x = pr.find("a:xfrm", NS)
    geom = pr.find("a:prstGeom", NS)
    body = sp.find("dsp:txBody", NS)
    paragraphs, insets, anchor = [], None, None
    if body is not None:
        b = body.find("a:bodyPr", NS)
        insets = [int(b.get(k)) for k in ("lIns", "tIns", "rIns", "bIns")]
        anchor = b.get("anchor")
        for p in body.findall("a:p", NS):
            ppr = p.find("a:pPr", NS)
            runs = p.findall("a:r", NS)
            size = None
            for r in runs:
                rpr = r.find("a:rPr", NS)
                if rpr is not None and rpr.get("sz"):
                    size = int(rpr.get("sz"))
            end = p.find("a:endParaRPr", NS)
            if size is None and end is not None and end.get("sz"):
                size = int(end.get("sz"))
            attr = lambda k, d: ppr.get(k, d) if ppr is not None else d
            paragraphs.append({
                "level": int(attr("lvl", "0")),
                "align": attr("algn", None),
                "marL": int(attr("marL", "0")),
                "indent": int(attr("indent", "0")),
                "size": size,
                "text": "".join(r.findtext("a:t", "", NS) for r in runs),
            })
    model = sp.get("modelId")
    return {
        "modelId": model,
        **pres.get(model, {"presName": None, "item": ""}),
        "preset": geom.get("prst") if geom is not None else None,
        **xfrm(x),
        "rot": int(x.get("rot", "0")),
        "text": xfrm(sp.find("dsp:txXfrm", NS)),
        "insets": insets,
        "anchor": anchor,
        "paragraphs": paragraphs,
    }


def reading(z, slide, case):
    by_id = rels(z, slide)
    drawing = next(t for k, t in by_id.values() if k == DRAWING)
    data = next(t for k, t in by_id.values() if k == DATA)
    pres = points(ET.fromstring(z.read(data)))
    root = ET.fromstring(z.read(drawing))
    tree = root.find("dsp:spTree", NS)
    return {**case, "shapes": [shape(sp, pres) for sp in tree.findall("dsp:sp", NS)]}


if __name__ == "__main__":
    cases_path, saved, out = sys.argv[1:4]
    with open(cases_path) as fh:
        cases = json.load(fh)
    os.makedirs(out, exist_ok=True)
    for layout in sorted({c["layout"] for c in cases}):
        z = zipfile.ZipFile(os.path.join(saved, f"{layout}.pptx"))
        order = slides(z)
        for case in (c for c in cases if c["layout"] == layout):
            r = reading(z, order[case["slide"] - 1], case)
            with open(os.path.join(out, f"{case['key']}.json"), "w") as fh:
                json.dump(r, fh, ensure_ascii=False, indent=1)
                fh.write("\n")
            print(case["key"], len(r["shapes"]), "shapes")
