"""Writes the advances probe decks over kinsoku-strict.pptx's masters, with every `kern` its styles
state removed.

- `origins.pptx`: one unwrapped line a box of a text in Verdana, Meiryo, Arial and Tahoma at
  12, 18, 28 and 33 pt, so each glyph's origin in the PDF gives the advance PowerPoint laid it out at.
- `sweep.pptx`: a word alone in boxes whose widths step 0.05 pt around the word's width from the
  face's `hmtx`, so the width at which the word stops fitting on one line is the width PowerPoint
  measures it at.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/origins.pptx, <out dir>/sweep.pptx and <out dir>/boxes.json.
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]
from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402
from sfnt import Font  # noqa: E402

BASE_COMMIT = "fc01edbe7e77534cd50f443825e8e4338483ca3f"
BASE = "testing/fixtures/kinsoku-strict.pptx"
OUT = sys.argv[1]
EMU_PER_PT = 12700
SLIDE_W, SLIDE_H = 720.0, 540.0
MARGIN = 10.0
BOXES = {"origins": [], "sweep": []}

FACES = {
    "Verdana": "verdana.ttf",
    "Meiryo": "meiryo.ttc",
    "Arial": "arial.ttf",
    "Tahoma": "tahoma.ttf",
}
DFONTS = "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts"
SIZES = [12, 18, 28, 33]
TEXT = "Review Draft Build mix Wavy 0123"
# (face, word, size): the words and sizes the SmartArt lines probe wraps one line early.
SWEEPS = [
    ("Verdana", "Review", 33),
    ("Verdana", "Draft", 33),
    ("Verdana", "Review", 28),
    ("Verdana", "approve", 28),
    ("Meiryo", "approve", 23),
    ("Meiryo", "Review", 23),
    ("Meiryo", "Review", 25),
    ("Arial", "Review", 33),
]
STEPS = range(-12, 13)


def e(v):
    return int(round(v * EMU_PER_PT))


def para(text, size, face, ppr='><a:buNone/>', kern=None):
    k = f' kern="{kern}"' if kern else ''
    return (
        f'<a:p><a:pPr{ppr}</a:pPr><a:r>'
        f'<a:rPr lang="en-US" altLang="en-US" sz="{int(round(size * 100))}"{k}><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        f'<a:latin typeface="{face}"/><a:ea typeface="{face}"/></a:rPr><a:t>{text}</a:t></a:r></a:p>'
    )


def shape(i, x, y, w, h, paras, wrap):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="probe {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="{wrap}" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"><a:noAutofit/></a:bodyPr>'
        f"<a:lstStyle/>{''.join(paras)}</p:txBody></p:sp>"
    )


def slide(shapes):
    xml = (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">'
        '<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        f"<p:grpSpPr/>{''.join(shapes)}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
    return Slide(xml, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout7.xml")))


def unkerned_base():
    path = os.path.join(OUT, "base-unkerned.pptx")
    zin = zipfile.ZipFile(deck_at(BASE_COMMIT, BASE))
    zout = zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename.endswith(".xml") and not item.filename.startswith("ppt/slides/"):
            data = re.sub(rb' kern="\d+"', b"", data)
        zout.writestr(item, data)
    zout.close()
    return path


class Flow:
    """Boxes flowed into columns, top to bottom and left to right, slide after slide."""

    def __init__(self, name):
        self.name = name
        self.slides = [[]]
        self.x, self.y, self.col_w = MARGIN, MARGIN, 0.0

    def place(self, w, h):
        if self.y + h > SLIDE_H - MARGIN and self.y > MARGIN:
            self.x += self.col_w + MARGIN
            self.y, self.col_w = MARGIN, 0.0
        if self.x + w > SLIDE_W - MARGIN and self.x > MARGIN:
            self.slides.append([])
            self.x, self.y, self.col_w = MARGIN, MARGIN, 0.0
        at = (self.x, self.y)
        self.y += h + MARGIN
        self.col_w = max(self.col_w, w)
        return at

    def add(self, w, h, face, text, size, wrap, meta, ppr="><a:buNone/>", kern=None):
        x, y = self.place(w, h)
        shapes = self.slides[-1]
        shapes.append(shape(len(shapes), x, y, w, h, [para(text, size, face, ppr, kern)], wrap))
        BOXES[self.name].append({"slide": len(self.slides), "x": x, "y": y, "w": w, "h": h,
                                 "face": face, "text": text, "size": size, **meta})

    def write(self, base):
        write_deck(base, os.path.join(OUT, self.name + ".pptx"), [slide(s) for s in self.slides if s])


os.makedirs(OUT, exist_ok=True)
base = unkerned_base()
origins = Flow("origins")
for face in FACES:
    for size in SIZES:
        origins.add(690.0, size * 1.4, face, TEXT, size, "none", {})
origins.write(base)
sweep = Flow("sweep")
for face, word, size in SWEEPS:
    font = Font(os.path.join(DFONTS, FACES[face]))
    exact = font.width(word) * size
    for step in STEPS:
        width = round(exact + step * 0.05, 3)
        sweep.add(width, size * 3.2, face, word, size, "square", {"exact": exact, "step": step})
# The word as a bulleted paragraph hanging 22.5 pt (marL 285750, indent -285750), in boxes
# whose width is that hang plus the word's width on the 1/8 pt grid, stepped 0.05 pt.
HANG = 22.5
BULLETS = {
    "none": ' marL="285750" indent="-285750"><a:buNone/>',
    "char": ' marL="285750" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/>',
    "face": ' marL="285750" indent="-285750"><a:buChar char="&#8226;"/>',
}
for face, word, size in [("Verdana", "Review", 33), ("Verdana", "Review", 28), ("Meiryo", "approve", 23), ("Arial", "Review", 33)]:
    font = Font(os.path.join(DFONTS, FACES[face]))
    snapped = sum(round(font.advance(c) * size / font.upem * 8) / 8 for c in word)
    # The same word with the kerning SmartArt runs state (`kern="1200"`), over the unkerned width.
    for kind, ppr, kern in [(k, p, None) for k, p in BULLETS.items()] + [("char-kern", BULLETS["char"], 1200)]:
        for step in range(-60 if kern else -12, 13):
            width = round(HANG + snapped + step * 0.05, 3)
            sweep.add(width, size * 3.2, face, word, size, "square", {"exact": snapped + HANG, "step": step, "bullet": kind}, ppr, kern)
sweep.write(base)
os.remove(base)
json.dump(BOXES, open(os.path.join(OUT, "boxes.json"), "w"), indent=1)
for name in ("origins", "sweep"):
    print(name, max(b["slide"] for b in BOXES[name]), "slides,", len(BOXES[name]), "boxes")
