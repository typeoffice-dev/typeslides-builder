"""Reads what the autofit probe's decks store for each slide's box: the frame (`a:off`, `a:ext`) and
the autofit element with its attributes, in the deck as written (`fit.pptx`), as PowerPoint saved
it after opening it (`opened.pptx`) and after a text change in every box (`edited.pptx`).

Usage: python3 -I read.py <dir>   (writes <dir>/readings.tsv and prints it)
"""

import json
import os
import re
import sys
import zipfile

DIR = sys.argv[1]
CASES = json.load(open(os.path.join(DIR, "cases.json")))


def slide_numbers(z):
    names = [n for n in z.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)]
    return sorted(names, key=lambda n: int(re.search(r"(\d+)", n.rsplit("/", 1)[1]).group(1)))


def first_shape(xml):
    sp = re.search(r"<p:sp>.*?</p:sp>", xml, re.S)
    if not sp:
        return {}
    s = sp.group(0)
    off = re.search(r'<a:off x="(-?\d+)" y="(-?\d+)"', s)
    ext = re.search(r'<a:ext cx="(\d+)" cy="(\d+)"', s)
    fit = re.search(r"<a:(normAutofit|spAutoFit|noAutofit)([^/>]*)/?>", s)
    attrs = dict(re.findall(r'(\w+)="([^"]*)"', fit.group(2))) if fit else {}
    return {
        "x": int(off.group(1)) if off else None,
        "y": int(off.group(2)) if off else None,
        "cx": int(ext.group(1)) if ext else None,
        "cy": int(ext.group(2)) if ext else None,
        "fit": fit.group(1) if fit else "",
        "fontScale": attrs.get("fontScale", ""),
        "lnSpcReduction": attrs.get("lnSpcReduction", ""),
    }


def read(name):
    with zipfile.ZipFile(os.path.join(DIR, name)) as z:
        return [first_shape(z.read(n).decode("utf-8")) for n in slide_numbers(z)]


decks = {name: read(f"{name}.pptx") for name in ("fit", "opened", "edited")}
cols = ("x", "y", "cx", "cy", "fit", "fontScale", "lnSpcReduction")
lines = ["case\tdeck\t" + "\t".join(cols)]
for i, case in enumerate(CASES):
    for name, rows in decks.items():
        row = rows[i] if i < len(rows) else {}
        lines.append(f"{case}\t{name}\t" + "\t".join(str(row.get(c, "")) for c in cols))
text = "\n".join(lines) + "\n"
open(os.path.join(DIR, "readings.tsv"), "w").write(text)
print(text)
