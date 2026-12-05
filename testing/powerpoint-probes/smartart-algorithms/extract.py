"""Read the drawings PowerPoint saved for the algorithm probe and write one reading per case.

    python3 -I extract.py <cases.json> <saved.pptx> <readings-dir>

Each reading is the case (key, frame, data, layout and color definitions) and every `dsp:sp`
of its drawing as `../smartart-drawing/extract.py` reads it, plus the shape's flips, its
adjust values, its fill and line as PowerPoint wrote them (`spPr` colour or `style`
references) and its custom geometry's path when it has one.
"""
import json
import os
import sys
import xml.etree.ElementTree as ET
import zipfile

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(here, "..", "smartart-drawing"))

import extract as base  # noqa: E402

NS = base.NS


def colour(el):
    """A fill or line element's colour: its child colour element and transforms."""
    if el is None:
        return None
    for kind in ("solidFill", "noFill", "gradFill"):
        f = el.find(f"a:{kind}", NS)
        if f is not None:
            if kind != "solidFill":
                return kind
            c = list(f)[0]
            tag = c.tag.split("}")[1]
            mods = [(m.tag.split("}")[1], m.get("val")) for m in c]
            return {tag: c.get("val"), "mods": mods}
    return None


def extra(sp):
    pr = sp.find("dsp:spPr", NS)
    x = pr.find("a:xfrm", NS)
    geom = pr.find("a:prstGeom", NS)
    adj = []
    if geom is not None:
        av = geom.find("a:avLst", NS)
        if av is not None:
            adj = [(g.get("name"), g.get("fmla")) for g in av]
    path = None
    cust = pr.find("a:custGeom", NS)
    if cust is not None:
        path = ET.tostring(cust.find("a:pathLst", NS), encoding="unicode")
    ln = pr.find("a:ln", NS)
    style = sp.find("dsp:style", NS)
    refs = {}
    if style is not None:
        for r in style:
            refs[r.tag.split("}")[1]] = {"idx": r.get("idx"), "colour": colour(r) if list(r) else None}
            if list(r):
                c = list(r)[0]
                refs[r.tag.split("}")[1]]["colour"] = {
                    c.tag.split("}")[1]: c.get("val"),
                    "mods": [(m.tag.split("}")[1], m.get("val")) for m in c],
                }
    return {
        "flipH": x.get("flipH") == "1",
        "flipV": x.get("flipV") == "1",
        "adj": adj,
        "fill": colour(pr),
        "line": {"w": ln.get("w") if ln is not None else None, "fill": colour(ln)},
        "style": refs,
        "path": path,
    }


if __name__ == "__main__":
    cases_path, saved, out = sys.argv[1:4]
    cases = json.load(open(cases_path))
    os.makedirs(out, exist_ok=True)
    z = zipfile.ZipFile(saved)
    order = base.slides(z)
    for case in cases:
        slide = order[case["slide"] - 1]
        by_id = base.rels(z, slide)
        drawing = next((t for k, t in by_id.values() if k == base.DRAWING), None)
        if drawing is None:
            print(case["key"], "no drawing")
            continue
        data = next(t for k, t in by_id.values() if k == base.DATA)
        pres = base.points(ET.fromstring(z.read(data)))
        tree = ET.fromstring(z.read(drawing)).find("dsp:spTree", NS)
        shapes = []
        for sp in tree.findall("dsp:sp", NS):
            s = base.shape(sp, pres) if sp.find("dsp:spPr/a:xfrm", NS) is not None else {"presName": None}
            s.update(extra(sp))
            shapes.append(s)
        with open(os.path.join(out, f"{case['key']}.json"), "w") as fh:
            json.dump({**case, "shapes": shapes}, fh, ensure_ascii=False, indent=1)
            fh.write("\n")
        print(case["key"], len(shapes), "shapes")
