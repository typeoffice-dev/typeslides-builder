"""Reads what PowerPoint embedded in the decks of the embedded-fonts probe it saved.

Usage: python3 -I read.py <dir> [<deck>...]
Prints, per deck, the presentation's attributes, each listed face with its p:font attributes and
slots, and per part: the EOT version and flags, whether the payload is MicroType Express
compressed or a plain sfnt, and, decoded with `typeslides`'s reader through fontTools where plain, the
number of glyphs with outlines and of mapped characters. Writes <dir>/readings.json.
"""

import io
import json
import os
import re
import struct
import sys
import zipfile

from fontTools.ttLib import TTFont

DIR = sys.argv[1]
NAMES = sys.argv[2:] or sorted(n[:-5] for n in os.listdir(DIR) if n.endswith(".pptx"))


def eot(data):
    eot_size, data_size, version, flags = struct.unpack("<IIII", data[:16])
    fs_type = struct.unpack("<H", data[32:34])[0]
    charset, italic = data[26], data[27]
    weight = struct.unpack("<I", data[28:32])[0]
    payload = data[eot_size - data_size:eot_size]
    if flags & 0x10000000:
        payload = bytes(b ^ 0x50 for b in payload)
    return {
        "version": hex(version),
        "flags": hex(flags),
        "charset": charset,
        "italic": italic,
        "weight": weight,
        "fsType": hex(fs_type),
        "payload": payload[:4].hex(),
        "size": len(data),
    }, payload


def sfnt_facts(payload):
    if payload[:4] not in (b"\0\1\0\0", b"OTTO", b"true"):
        return {"sfnt": False}
    font = TTFont(io.BytesIO(payload))
    out = {"sfnt": True, "glyphs": font["maxp"].numGlyphs, "mapped": len(font.getBestCmap() or {})}
    if "glyf" in font:
        glyf = font["glyf"]
        out["outlines"] = sum(1 for g in font.getGlyphOrder() if glyf[g].numberOfContours != 0)
    return out


readings = {}
for name in NAMES:
    path = os.path.join(DIR, name + ".pptx")
    z = zipfile.ZipFile(path)
    pres = z.read("ppt/presentation.xml").decode()
    rels = z.read("ppt/_rels/presentation.xml.rels").decode()
    types = z.read("[Content_Types].xml").decode()
    head = re.search(r"<p:presentation [^>]*>", pres).group(0)
    attrs = {k: v for k, v in re.findall(r'\b(embedTrueTypeFonts|saveSubsetFonts)="([^"]*)"', head)}
    faces = []
    for entry in re.findall(r"<p:embeddedFont>(.*?)</p:embeddedFont>", pres):
        font = dict(re.findall(r'(\w+)="([^"]*)"', re.search(r"<p:font [^>]*/>", entry).group(0)))
        slots = {}
        for slot, rid in re.findall(r'<p:(regular|bold|italic|boldItalic) r:id="([^"]+)"', entry):
            target = re.search(rf'Id="{rid}"[^>]*Target="([^"]+)"', rels) or re.search(
                rf'Target="([^"]+)"[^>]*Id="{rid}"', rels)
            part = "ppt/" + target.group(1)
            header, payload = eot(z.read(part))
            header.update(sfnt_facts(payload))
            header["part"] = part
            slots[slot] = header
        faces.append({"font": font, "slots": slots})
    fntdata = re.search(r'<Default Extension="fntdata"[^>]*>', types)
    readings[name] = {"attrs": attrs, "faces": faces, "type": fntdata.group(0) if fntdata else None}
    print(name, json.dumps(readings[name], ensure_ascii=False))

with open(os.path.join(DIR, "readings.json"), "w") as f:
    json.dump(readings, f, indent=1, ensure_ascii=False)
