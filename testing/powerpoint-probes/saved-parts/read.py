"""Reads the copies PowerPoint saved in the saved-parts probe into readings.json.

Usage: python3 read.py <work-dir> <readings.json>

For each case it records, from <work-dir>/saved/<case>.pptx: the PowerPoint build that
saved it (docProps/app.xml), every modifier list in the chart style parts with the element
it is on, every mc:AlternateContent of the slides with each branch's Requires and the
qualified names of its child and grandchildren, and the layoutId of every extended chart.
A case PowerPoint did not save is recorded as missing.
"""
import json
import os
import re
import sys
import zipfile

from lxml import etree

MC = "http://schemas.openxmlformats.org/markup-compatibility/2006"


def qname(el):
    q = etree.QName(el)
    prefix = el.prefix or ""
    return f"{prefix}:{q.localname}" if prefix else q.localname


def branches(ac):
    out = []
    for b in ac:
        if not isinstance(b.tag, str):
            continue
        out.append({
            "branch": etree.QName(b).localname,
            "requires": b.get("Requires"),
            "children": [{"element": qname(c), "children": [qname(g) for g in c if isinstance(g.tag, str)]}
                         for c in b if isinstance(c.tag, str)],
        })
    return out


def read(path):
    z = zipfile.ZipFile(path)
    names = z.namelist()
    app = z.read("docProps/app.xml").decode("utf-8") if "docProps/app.xml" in names else ""
    reading = {
        "application": (re.search(r"<Application>([^<]*)", app) or [None, None])[1],
        "app_version": (re.search(r"<AppVersion>([^<]*)", app) or [None, None])[1],
        "mods": [], "alternate_content": [], "chartex_layouts": [],
    }
    for n in sorted(names):
        if not n.endswith(".xml"):
            continue
        root = etree.fromstring(z.read(n))
        if n.startswith("ppt/charts/style"):
            for el in root.iter():
                if isinstance(el.tag, str) and el.get("mods") is not None:
                    reading["mods"].append({"part": n, "element": qname(el), "mods": el.get("mods")})
        if n.startswith("ppt/slides/slide"):
            for ac in root.iter(f"{{{MC}}}AlternateContent"):
                reading["alternate_content"].append({"part": n, "branches": branches(ac)})
        if n.startswith("ppt/charts/chartEx"):
            for el in root.iter():
                if isinstance(el.tag, str) and el.get("layoutId") is not None:
                    reading["chartex_layouts"].append({"part": n, "layoutId": el.get("layoutId")})
    return reading


def main():
    work, out = sys.argv[1:3]
    with open(os.path.join(work, "cases.json")) as f:
        cases = json.load(f)
    readings = {}
    for case in cases:
        path = os.path.join(work, "saved", f"{case}.pptx")
        readings[case] = read(path) if os.path.exists(path) else "missing"
    with open(out, "w") as f:
        json.dump(readings, f, indent=1, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
