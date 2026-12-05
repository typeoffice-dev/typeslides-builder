"""Writes the variants of diagram-cache/saved.pptx PowerPoint lays out again: the frame's height
and the node texts changed, the data model and definitions kept.

Usage: python3 -I make_decks.py <saved.pptx> <out dir>
Writes <out dir>/<variant>.pptx for every variant of VARIANTS.
"""

import os
import subprocess
import sys
import tempfile
import zipfile

SRC, OUT = sys.argv[1], sys.argv[2]
# Frame height in EMU (the width stays 8128000) and node texts replaced.
VARIANTS = {
    "base": (2743200, {}),
    "short": (1800000, {}),
    "tall": (4000000, {}),
    "full": (5418667, {}),
    "wrap": (2743200, {"Review": "Review and approve"}),
    "long": (4000000, {"Draft": "Draft it", "Review": "Review and approve it"}),
}

os.makedirs(OUT, exist_ok=True)
# Python's zipfile refuses the CRC PowerPoint wrote for [Content_Types].xml; unzip reads it.
tmp = tempfile.mkdtemp()
subprocess.run(["unzip", "-q", SRC, "-d", tmp], check=True)
names = subprocess.run(["zipinfo", "-1", SRC], capture_output=True, text=True, check=True).stdout.split()
for name, (cy, texts) in VARIANTS.items():
    with zipfile.ZipFile(os.path.join(OUT, name + ".pptx"), "w", zipfile.ZIP_DEFLATED) as out:
        for part in names:
            data = open(os.path.join(tmp, part), "rb").read()
            if part == "ppt/slides/slide1.xml":
                data = data.replace(b'<a:ext cx="8128000" cy="2743200"/></p:xfrm>',
                                    f'<a:ext cx="8128000" cy="{cy}"/></p:xfrm>'.encode())
                assert f'cy="{cy}"'.encode() in data
            if part == "ppt/diagrams/data1.xml":
                for old, new in texts.items():
                    data = data.replace(f"<a:t>{old}</a:t>".encode(), f"<a:t>{new}</a:t>".encode())
            out.writestr(part, data)
print(" ".join(VARIANTS))
