"""Reads the copies PowerPoint saved of the shape-editing decks into readings.json.

For written-custgeom: each slide's saved `a:custGeom`, parsed into its lists and paths, beside the
one written, and whether the two are the same once parsed; the saved shape's `a:xfrm`.
For crop: the crop PowerPoint reported (crop.applescript's lines) and each saved slide's
`a:srcRect` and `a:xfrm`.

Usage: python3 -I read.py <manifest.json> <saved dir> <readings.json> <PowerPoint version>
"""

import json
import os
import re
import sys
import xml.etree.ElementTree as ET
import zipfile

A = "{http://schemas.openxmlformats.org/drawingml/2006/main}"


def parse_geometry(xml):
    """A custom geometry as plain data: its lists' contents, its rect and its paths' commands."""
    root = ET.fromstring(
        xml if "xmlns:a=" in xml else xml.replace("<a:custGeom", '<a:custGeom xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"', 1)
    )
    out = {}
    for name in ("avLst", "gdLst", "ahLst", "cxnLst"):
        el = root.find(A + name)
        out[name] = None if el is None else [dict(c.attrib) for c in el]
    rect = root.find(A + "rect")
    out["rect"] = None if rect is None else dict(rect.attrib)
    paths = []
    for p in root.iter(A + "path"):
        cmds = []
        for c in p:
            tag = c.tag.replace(A, "")
            pts = [(int(q.get("x")), int(q.get("y"))) for q in c.iter(A + "pt")]
            cmds.append([tag] + pts)
        paths.append({"attrs": dict(p.attrib), "commands": cmds})
    out["paths"] = paths
    return out


def slide_xml(deck, i):
    with zipfile.ZipFile(deck) as z:
        return z.read(f"ppt/slides/slide{i}.xml").decode()


def first(pattern, text):
    m = re.search(pattern, text, re.S)
    return m.group(0) if m else None


def main():
    manifest, saved, out, version = sys.argv[1:5]
    cases = json.load(open(manifest))
    readings = {"powerpoint": version, "written": [], "crop": {}}
    deck = os.path.join(saved, "written-custgeom.pptx")
    for c in cases:
        if c["deck"] != "written-custgeom":
            continue
        entry = {"case": c["case"]}
        if os.path.exists(deck) and os.path.getsize(deck) > 0:
            xml = slide_xml(deck, c["slide"])
            geom = first(r"<a:custGeom>.*?</a:custGeom>", xml)
            entry["saved_xfrm"] = first(r"<a:xfrm[^>]*>.*?</a:xfrm>", xml)
            entry["written"] = parse_geometry(c["geometry"])
            entry["saved"] = parse_geometry(geom) if geom else None
            entry["same"] = entry["saved"] == entry["written"]
        readings["written"].append(entry)
    crop = os.path.join(saved, "crop.pptx")
    log = os.path.join(saved, "crop.out")
    if os.path.exists(log):
        readings["crop"]["reported"] = open(log).read().strip().splitlines()
    if os.path.exists(crop) and os.path.getsize(crop) > 0:
        readings["crop"]["saved"] = []
        for c in cases:
            if c["deck"] != "crop":
                continue
            xml = slide_xml(crop, c["slide"])
            readings["crop"]["saved"].append(
                {
                    "case": c["case"],
                    "written": c["src_rect"],
                    "src_rect": first(r"<a:srcRect[^>]*/>", xml),
                    "xfrm": first(r"<a:xfrm[^>]*>.*?</a:xfrm>", xml),
                }
            )
    with open(out, "w") as f:
        json.dump(readings, f, indent=1)
    for e in readings["written"]:
        print(e["case"], "same" if e.get("same") else "DIFFERS")
    print(json.dumps(readings["crop"], indent=1))


if __name__ == "__main__":
    main()
