"""Writes <face>-copies.pptx for every saved face deck: for each slide's SmartArt, two slides holding
every node's text body as PowerPoint saved it in its drawing part, each in a plain rectangle at the
node's txXfrm with the node's style (so the minor font) and no fill: the first as saved, the second
with `compatLnSpc="1"` on its body properties. Writes nodes.json with every node's place and body.

Usage: python3 -I copies.py <saved dir> <out dir> <face key>...
"""

import json
import os
import posixpath
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck  # noqa: E402
from rezip import rezipped  # noqa: E402

DRAWING_REL = "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing"
saved, out, keys = sys.argv[1], sys.argv[2], sys.argv[3:]


def slide_names(z):
    """The deck's slide parts in show order."""
    pres = z.read("ppt/presentation.xml").decode()
    rels = z.read("ppt/_rels/presentation.xml.rels").decode()
    targets = dict(re.findall(r'<Relationship [^>]*?Id="([^"]+)"[^>]*?Target="([^"]+)"', rels))
    targets.update({i: t for t, i in re.findall(r'<Relationship [^>]*?Target="([^"]+)"[^>]*?Id="([^"]+)"', rels)})
    return ["ppt/" + targets[rid] for rid in re.findall(r'<p:sldId [^>]*r:id="([^"]+)"', pres)]


def rel_target(z, part, rel_type):
    rels_part = posixpath.join(posixpath.dirname(part), "_rels", posixpath.basename(part) + ".rels")
    for rel in re.findall(r"<Relationship [^>]*/>", z.read(rels_part).decode()):
        if f'Type="{rel_type}"' in rel:
            target = re.search(r'Target="([^"]+)"', rel).group(1)
            return posixpath.normpath(posixpath.join(posixpath.dirname(part), target))
    raise KeyError((part, rel_type))


meta = {}
for key in keys:
    path = rezipped(os.path.join(saved, key + ".pptx"))
    z = zipfile.ZipFile(path)
    slides, variants = [], []
    for part in slide_names(z):
        sld = z.read(part).decode()
        name = re.search(r'<p:graphicFrame>.*?<p:cNvPr id="\d+" name="([^"]*)"', sld, re.S).group(1)
        fx, fy = map(int, re.search(r'<p:xfrm><a:off x="(-?\d+)" y="(-?\d+)"/>', sld).groups())
        layout = rel_target(z, part, LAYOUT_REL)
        drawing = z.read(rel_target(z, part, DRAWING_REL)).decode()
        nodes, plain, compat = [], [], []
        for sp in re.findall(r"<dsp:sp .*?</dsp:sp>", drawing, re.S):
            body = re.search(r"<dsp:txBody>(.*?)</dsp:txBody>", sp, re.S).group(1)
            if not re.search(r"<a:t>[^<]", body):
                continue
            x, y, cx, cy = map(int, re.search(
                r'<dsp:txXfrm>(?:<a:xfrm[^>]*>)?<a:off x="(-?\d+)" y="(-?\d+)"/><a:ext cx="(\d+)" cy="(\d+)"/>', sp).groups())
            style = re.search(r"<dsp:style>(.*?)</dsp:style>", sp, re.S).group(1)
            n = len(nodes) + 10
            for tree, b in ((plain, body), (compat, body.replace("<a:bodyPr ", '<a:bodyPr compatLnSpc="1" ', 1))):
                tree.append(
                    f'<p:sp><p:nvSpPr><p:cNvPr id="{n}" name="n{n}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
                    f'<a:xfrm><a:off x="{fx + x}" y="{fy + y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>'
                    f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></p:spPr>'
                    f"<p:style>{style}</p:style><p:txBody>{b}</p:txBody></p:sp>")
            nodes.append({"x": (fx + x) / 12700, "top": (fy + y) / 12700, "w": cx / 12700, "h": cy / 12700, "body": body})
        rel = posixpath.relpath(layout, "ppt/slides")
        for tree in (plain, compat):
            slides.append(Slide(slide_xml("".join(tree)), relationships(("rId1", LAYOUT_REL, rel))))
        variants.append({"variant": name, "nodes": nodes})
    copy = os.path.join(out, key + "-copies.pptx")
    write_deck(path, copy, slides)
    # The saved deck's diagram parts go: no slide of the copies refers to them.
    tmp = copy + ".tmp"
    with zipfile.ZipFile(copy) as zin, zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            if item.filename.startswith("ppt/diagrams/"):
                continue
            data = zin.read(item.filename)
            if item.filename == "[Content_Types].xml":
                data = re.sub(r'<Override PartName="/ppt/diagrams/[^"]*"[^>]*/>', "", data.decode()).encode()
            zout.writestr(item, data)
    os.replace(tmp, copy)
    meta[key] = variants
    print(key, [(v["variant"], len(v["nodes"])) for v in variants])
json.dump(meta, open(os.path.join(out, "nodes.json"), "w"), indent=1)
