"""Writes the file-links probe deck: one slide over latin-bullets.pptx's masters holding a button
per file kind of `KINDS`, each a file link (`ppaction://hlinkfile`) to `typeslides-probe.<kind>` beside
the deck, and writes those files: a picture of each picture kind, a one-page PDF, a one-slide
deck, a short text otherwise.

Usage: python3 -I make_deck.py <out-dir>; also writes <out-dir>/buttons.json, each button's box in
points on a 960 x 540 slide.
"""

import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import LAYOUT_REL, Slide, png, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
HLINK_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
# The kinds a file link is said to open without asking, then kinds macOS marks as safe.
# A presentation (`pptx`, a deck of its own) is the kind PowerPoint is known to ask about.
KINDS = ["txt", "bmp", "wri", "htm", "html", "gif", "jpg", "jpeg", "png", "pdf", "rtf", "pptx"]


def bmp():
    row = b"\x00\x00\xc0" * 4
    pixels = row * 4
    header = struct.pack("<2sIHHI", b"BM", 54 + len(pixels), 0, 0, 54)
    info = struct.pack("<IiiHHIIiiII", 40, 4, 4, 1, 24, 0, len(pixels), 2835, 2835, 0, 0)
    return header + info + pixels


def gif():
    return (b"GIF89a\x01\x00\x01\x00\x80\x00\x00\xc0\x00\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00"
            b"\x00\x02\x02D\x01\x00;")


def contents(kind):
    if kind == "bmp":
        return bmp()
    if kind == "gif":
        return gif()
    if kind == "png":
        return png(4, 4, lambda x, y: (192, 0, 0))
    if kind in ("jpg", "jpeg"):
        # A one-pixel baseline JPEG.
        return bytes.fromhex(
            "ffd8ffe000104a46494600010100000100010000ffdb004300080606070605080707070909080a0c140d0c0b0b0c1912130f"
            "141d1a1f1e1d1a1c1c20242e2720222c231c1c2837292c30313434341f27393d38323c2e333432ffc0000b080001000101"
            "011100ffc4001f0000010501010101010100000000000000000102030405060708090a0bffc400b5100002010303020403"
            "050504040000017d01020300041105122131410613516107227114328191a1082342b1c11552d1f02433627282090a1617"
            "18191a25262728292a3435363738393a434445464748494a535455565758595a636465666768696a737475767778797a83"
            "8485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7"
            "d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9faffda0008010100003f00fbd3ffd9")
    if kind in ("htm", "html"):
        return b"<!doctype html><title>typeslides-probe</title><p>file-links probe</p>\n"
    if kind == "rtf":
        return b"{\\rtf1\\ansi file-links probe}\n"
    if kind == "pdf":
        return (b"%PDF-1.1\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>"
                b"endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 72 72]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n")
    return b"file-links probe\n"


def xml_of(tree):
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="C0C0C0"/></a:solidFill><a:effectLst/>'
            '</p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
            f'<p:grpSpPr/>{tree}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>')


def box(i):
    """Button i's box in points: four columns of four rows."""
    return (40 + (i % 4) * 225, 40 + (i // 4) * 120, 200, 90)


def button(i, kind, rid):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{10 + i}" name="{kind}"><a:hlinkClick r:id="{rid}" '
        'action="ppaction://hlinkfile"/></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box(i))}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr>'
        '<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="2400">'
        f'<a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:rPr><a:t>{kind}</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")]
    tree = ""
    boxes = {}
    for i, kind in enumerate(KINDS):
        rid = f"rIdF{i}"
        rels.append((rid, HLINK_REL, f"typeslides-probe.{kind}"))
        tree += button(i, kind, rid)
        boxes[kind] = list(box(i))
        if kind == "pptx":
            write_deck(BASE, os.path.join(out, "typeslides-probe.pptx"), [Slide(
                xml_of(""), relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))])
            continue
        with open(os.path.join(out, f"typeslides-probe.{kind}"), "wb") as f:
            f.write(contents(kind))
    body = "".join(
        f'<Relationship Id="{i}" Type="{t}" Target="{target}"' + (' TargetMode="External"' if t == HLINK_REL else "")
        + "/>" for i, t, target in rels)
    rels_xml = ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
                f'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>')
    write_deck(BASE, os.path.join(out, "files.pptx"), [Slide(xml_of(tree), rels_xml)])
    with open(os.path.join(out, "buttons.json"), "w") as f:
        json.dump(boxes, f)


main()
