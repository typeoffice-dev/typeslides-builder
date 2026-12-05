"""Writes the path-validity decks into <out-dir>/decks from the base package <base.pptx>.

One slide per case of `cases.json` (deck name, then case name, then the commands of the case's
custom geometry: `["M", x, y]`, `["L", x, y]`, `["C", x1, y1, x2, y2, x3, y3]`,
`["Q", x1, y1, x2, y2]`, `["A", wR, hR, stAng, swAng]`, `["Z"]`, `["P"]` to start another
`a:path`, `["X"]` for an `a:path` with no command; an empty list is a geometry with no `a:path`;
or an object `{"kind": "sp" | "pic" | "cxn", "host": "layout" | "layout-unused" (a layout no slide follows) | "master" (a connector in that part instead of the slide), "paths": [{"attrs": {...}, "cmds": [...]}]}` to give each `a:path`
its attributes and to put the geometry on a picture or a connector instead of a shape).
A blue slide holds two shapes of the geometry, 4 000 000 EMU square on a path box of 1000: the
left filled red without a line, the right with a 6 pt green line and no fill. A case whose name
holds `text` gives both shapes the word `Txt` in white. `manifest.json` lists the cases.

Usage: python3 -I make_decks.py <base.pptx> <out-dir>
"""

import json
import os
import re
import sys
import zipfile

BASE, OUT = sys.argv[1:3]
HERE = os.path.dirname(os.path.abspath(__file__))
CASES = json.load(open(os.path.join(HERE, "cases.json")))
W, H = 12192120, 6858000


def pt(x, y):
    return f'<a:pt x="{x}" y="{y}"/>'


def command(c):
    k = c[0]
    if k == "M":
        return f"<a:moveTo>{pt(c[1], c[2])}</a:moveTo>"
    if k == "L":
        return f"<a:lnTo>{pt(c[1], c[2])}</a:lnTo>"
    if k == "Z":
        return "<a:close/>"
    if k == "C":
        return "<a:cubicBezTo>" + "".join(pt(c[i], c[i + 1]) for i in (1, 3, 5)) + "</a:cubicBezTo>"
    if k == "Q":
        return "<a:quadBezTo>" + "".join(pt(c[i], c[i + 1]) for i in (1, 3)) + "</a:quadBezTo>"
    if k == "A":
        return f'<a:arcTo wR="{c[1]}" hR="{c[2]}" stAng="{c[3]}" swAng="{c[4]}"/>'
    raise ValueError(c)


def path_list(cmds):
    if isinstance(cmds, dict):
        return object_path_list(cmds["paths"])
    paths, cur = [], []
    for c in cmds:
        if c[0] == "X":
            continue
        if c[0] == "P":
            paths.append(cur)
            cur = []
        else:
            cur.append(c)
    paths.append(cur)
    if not cmds:
        return "<a:pathLst/>"
    body = "".join(
        '<a:path w="1000" h="1000">' + "".join(command(c) for c in p) + "</a:path>" for p in paths
    )
    return f"<a:pathLst>{body}</a:pathLst>"


def object_path_list(paths):
    """`paths` as objects: {"attrs": {"w": 1000, ...}, "cmds": [...]}; attrs default to w and h 1000."""
    out = []
    for p in paths:
        attrs = {"w": 1000, "h": 1000}
        attrs.update(p.get("attrs", {}))
        a = " ".join(f'{k}="{v}"' for k, v in attrs.items())
        out.append(f"<a:path {a}>" + "".join(command(c) for c in p["cmds"]) + "</a:path>")
    return "<a:pathLst>" + "".join(out) + "</a:pathLst>"


def geometry_xml(cmds):
    if isinstance(cmds, dict) and cmds.get("geometry") == "none":
        return ""
    if isinstance(cmds, dict) and cmds.get("prst"):
        return f'<a:prstGeom prst="{cmds["prst"]}"><a:avLst/></a:prstGeom>'
    return (
        '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>'
        f"{path_list(cmds)}</a:custGeom>"
    )


def kind_of(cmds):
    return cmds.get("kind", "sp") if isinstance(cmds, dict) else "sp"


def picture(sid, name, x, cmds, line=None):
    ln = f'<a:ln w="76200"><a:solidFill><a:srgbClr val="{line}"/></a:solidFill></a:ln>' if line else ""
    frame = f'<a:xfrm><a:off x="{x}" y="1400000"/><a:ext cx="4000000" cy="4000000"/></a:xfrm>'
    if isinstance(cmds, dict) and cmds.get("geometry") == "empty-sppr":
        # An `p:spPr` with no child at all: no frame and no geometry.
        sppr = "<p:spPr/>"
    else:
        sppr = f"<p:spPr>{frame}{geometry_xml(cmds)}{ln}</p:spPr>"
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="rIdPic"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>{sppr}</p:pic>'
    )


def connector(sid, name, x, cmds, colour):
    return (
        f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{x}" y="1400000"/><a:ext cx="4000000" cy="4000000"/></a:xfrm>'
        f"{geometry_xml(cmds)}"
        f'<a:ln w="76200"><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill></a:ln></p:spPr></p:cxnSp>'
    )


def shape(sid, name, x, cmds, fill, line, words):
    fill_xml = f'<a:solidFill><a:srgbClr val="{fill}"/></a:solidFill>' if fill else "<a:noFill/>"
    line_xml = (
        f'<a:ln w="76200"><a:solidFill><a:srgbClr val="{line}"/></a:solidFill></a:ln>'
        if line
        else "<a:ln><a:noFill/></a:ln>"
    )
    text = (
        '<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="3200">'
        '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr><a:t>Txt</a:t></a:r></a:p></p:txBody>'
        if words
        else ""
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{x}" y="1400000"/><a:ext cx="4000000" cy="4000000"/></a:xfrm>'
        f"{geometry_xml(cmds)}{fill_xml}{line_xml}</p:spPr>{text}</p:sp>"
    )


def red_png():
    import io

    from PIL import Image

    buf = io.BytesIO()
    Image.new("RGB", (16, 16), (255, 0, 0)).save(buf, "PNG")
    return buf.getvalue()


BACK = (
    '<p:sp><p:nvSpPr><p:cNvPr id="2" name="back"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
    f'<a:xfrm><a:off x="0" y="0"/><a:ext cx="{W}" cy="{H}"/></a:xfrm>'
    '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
    '<a:solidFill><a:srgbClr val="0000FF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
)


def write_deck(path, cases):
    z = zipfile.ZipFile(BASE)
    slide = z.read("ppt/slides/slide1.xml").decode("utf8")
    rels = z.read("ppt/slides/_rels/slide1.xml.rels").decode("utf8")
    types = z.read("[Content_Types].xml").decode("utf8")
    pres = z.read("ppt/presentation.xml").decode("utf8")
    pres_rels = z.read("ppt/_rels/presentation.xml.rels").decode("utf8")
    skip = {
        "ppt/slides/slide1.xml",
        "ppt/slides/_rels/slide1.xml.rels",
        "[Content_Types].xml",
        "ppt/presentation.xml",
        "ppt/_rels/presentation.xml.rels",
    }
    out = zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED)
    first = next(iter(cases.values()), None)
    host = first.get("host") if isinstance(first, dict) else None
    host_part = {
        "layout": "ppt/slideLayouts/slideLayout1.xml",
        "layout-unused": "ppt/slideLayouts/slideLayout2.xml",
        "master": "ppt/slideMasters/slideMaster1.xml",
    }.get(host)
    for info in z.infolist():
        if info.filename not in skip:
            data = z.read(info.filename)
            if info.filename == host_part:
                added = connector(900, "fill", 800000, first, "FF0000") + connector(
                    901, "line", 6800000, first, "00FF00"
                )
                data = data.decode("utf8").replace("</p:spTree>", added + "</p:spTree>", 1).encode("utf8")
            out.writestr(info, data)
    out.writestr("ppt/media/probe-red.png", red_png())
    overrides, new_rels, ids = [], [], []
    for n, (name, cmds) in enumerate(cases.items(), 1):
        words = "text" in name
        kind = kind_of(cmds)
        if kind == "pic":
            body = BACK + picture(3, "fill", 800000, cmds) + picture(4, "line", 6800000, cmds, "00FF00")
        elif kind == "cxn" and host_part:
            body = BACK
        elif kind == "cxn":
            body = BACK + connector(3, "fill", 800000, cmds, "FF0000") + connector(4, "line", 6800000, cmds, "00FF00")
        else:
            body = (
                BACK
                + shape(3, "fill", 800000, cmds, "FF0000", None, words)
                + shape(4, "line", 6800000, cmds, None, "00FF00", words)
            )
        s = re.sub(
            r"(<p:grpSpPr>.*?</p:grpSpPr>).*?(</p:spTree>)",
            lambda m: m.group(1) + body + m.group(2),
            slide,
            count=1,
            flags=re.S,
        )
        s = re.sub(r"<p:timing.*?</p:timing>", "", s, flags=re.S)
        if "xmlns:r=" not in s:
            s = s.replace(
                "<p:sld ",
                '<p:sld xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" ',
                1,
            )
        out.writestr(f"ppt/slides/slide{n}.xml", s)
        out.writestr(
            f"ppt/slides/_rels/slide{n}.xml.rels",
            rels.replace(
                "</Relationships>",
                '<Relationship Id="rIdPic" Type="http://schemas.openxmlformats.org/officeDocument/2006/'
                'relationships/image" Target="../media/probe-red.png"/></Relationships>',
            ),
        )
        overrides.append(
            f'<Override PartName="/ppt/slides/slide{n}.xml" '
            'ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>'
        )
        new_rels.append(
            f'<Relationship Id="rIdP{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/'
            f'relationships/slide" Target="slides/slide{n}.xml"/>'
        )
        ids.append(f'<p:sldId id="{300 + n}" r:id="rIdP{n}"/>')
    types = re.sub(r'<Override PartName="/ppt/slides/slide1.xml"[^>]*/>', "", types)
    if 'Extension="png"' not in types:
        types = types.replace("<Override", '<Default Extension="png" ContentType="image/png"/><Override', 1)
    types = types.replace("</Types>", "".join(overrides) + "</Types>")
    pres_rels = re.sub(r'<Relationship [^>]*Target="slides/slide1.xml"[^>]*/>', "", pres_rels)
    pres_rels = pres_rels.replace("</Relationships>", "".join(new_rels) + "</Relationships>")
    pres = re.sub(r"<p:sldIdLst>.*?</p:sldIdLst>", "<p:sldIdLst>" + "".join(ids) + "</p:sldIdLst>", pres, flags=re.S)
    out.writestr("[Content_Types].xml", types)
    out.writestr("ppt/presentation.xml", pres)
    out.writestr("ppt/_rels/presentation.xml.rels", pres_rels)
    out.close()


os.makedirs(os.path.join(OUT, "decks"), exist_ok=True)
for deck, cases in CASES.items():
    write_deck(os.path.join(OUT, "decks", f"{deck}.pptx"), cases)
json.dump({d: list(c) for d, c in CASES.items()}, open(os.path.join(OUT, "decks", "manifest.json"), "w"), indent=1)
print("wrote", ", ".join(f"{d} ({len(c)} slides)" for d, c in CASES.items()))
