"""Writes one copy of the exported deck a face, its theme's minor Latin font set to the face, which
every SmartArt node's text takes through its `fontRef idx="minor"`. The slides FORMATS names have
every paragraph of their data model given that spacing and run size, which PowerPoint keeps over
the layout's own.

Usage: python3 -I faces.py <exported.pptx> <out dir>
Writes <out dir>/<face key>.pptx for every face of FACES and prints the keys.
"""

import os
import re
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rezip import rezipped  # noqa: E402

SRC, OUT = sys.argv[1], sys.argv[2]
# Face key and family. The families' single-line extents, as shares of the size, separate the
# readings a line height could be taken from: Calibri 1.2207 by every metric; Arial 1.1172 by hhea
# and Windows, 1.1499 with the hhea line gap; Aptos 1.2207 by hhea and typographic, 1.2847 by
# Windows; Yu Gothic 1.1021 by hhea, 1.6021 with the gap, 1.2871 by Windows; Candara 1.0 by hhea,
# 1.2207 with the gap and by Windows; Malgun Gothic 1.3301; Meiryo 1.5; Times New Roman 1.1074;
# Verdana 1.2153; Tahoma 1.2070; MS Gothic 1.0; Batang and Gulim 1.0 by hhea and Windows, 1.1484
# with the gap; Microsoft YaHei 1.3198.
FACES = {
    "calibri": "Calibri",
    "arial": "Arial",
    "aptos": "Aptos",
    "yugothic": "Yu Gothic",
    "candara": "Candara",
    "malgun": "Malgun Gothic",
    "meiryo": "Meiryo",
    "times": "Times New Roman",
    "verdana": "Verdana",
    "tahoma": "Tahoma",
    "msgothic": "MS Gothic",
    "batang": "Batang",
    "yahei": "Microsoft YaHei",
    "gulim": "Gulim",
}
# Variant (the graphic frame's name): line spacing %, space after %, top-level and sub-item size in pt.
FORMATS = {
    "f100": (100, 0, 24, 24),
    "f80": (80, 0, 24, 24),
    "f150": (150, 0, 24, 24),
    "faft": (100, 50, 24, 24),
    "fsizes": (100, 0, 32, 20),
    "f40": (100, 0, 40, 40),
}
TOP = {"Plan", "Build", "Ship"}


def formatted(data, spec):
    """The data part with every text paragraph given `spec`'s spacing and size."""
    ln, aft, top, sub = spec

    def para(m):
        size = top if m.group(1) in TOP else sub
        return (f'<a:p><a:pPr><a:lnSpc><a:spcPct val="{ln * 1000}"/></a:lnSpc><a:spcBef><a:spcPct val="0"/></a:spcBef>'
                f'<a:spcAft><a:spcPct val="{aft * 1000}"/></a:spcAft></a:pPr><a:r><a:rPr lang="en-US" sz="{size * 100}"/>'
                f'<a:t>{m.group(1)}</a:t>')

    text, n = re.subn(r"<a:p><a:r><a:t>([^<]*)</a:t>", para, data)
    assert n == 6, n
    return text


def slide_formats(z):
    """Data part name to the format its slide's graphic frame names."""
    out = {}
    for name in z.namelist():
        m = re.fullmatch(r"ppt/slides/(slide\d+\.xml)", name)
        if not m:
            continue
        frame = re.search(r'<p:graphicFrame>.*?<p:cNvPr id="\d+" name="([^"]*)"', z.read(name).decode(), re.S).group(1)
        if frame in FORMATS:
            rels = z.read(f"ppt/slides/_rels/{m.group(1)}.rels").decode()
            target = re.search(r'Target="\.\./diagrams/(data\d+\.xml)"', rels).group(1)
            out["ppt/diagrams/" + target] = FORMATS[frame]
    return out

os.makedirs(OUT, exist_ok=True)
zin = zipfile.ZipFile(rezipped(SRC))
formats = slide_formats(zin)
assert len(formats) == len(FORMATS), formats
for key, family in FACES.items():
    with zipfile.ZipFile(os.path.join(OUT, key + ".pptx"), "w", zipfile.ZIP_DEFLATED) as out:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if re.fullmatch(r"ppt/theme/theme\d+\.xml", item.filename):
                text, n = re.subn(r'(<a:minorFont><a:latin typeface=")[^"]*(")', rf"\g<1>{family}\g<2>", data.decode())
                assert n == 1, (item.filename, n)
                data = text.encode()
            if item.filename in formats:
                data = formatted(data.decode(), formats[item.filename]).encode()
            out.writestr(item.filename, data)
print(" ".join(FACES))
