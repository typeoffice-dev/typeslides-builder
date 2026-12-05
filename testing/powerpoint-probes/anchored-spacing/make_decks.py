"""Writes the anchored-spacing probe deck over kinsoku-strict.pptx's masters: text boxes laid out
like the nodes of a process SmartArt (183 by 216 pt, 14.7 pt insets, Calibri), varying the
anchor, the line spacing, the space after, `spcFirstLastPara` and the paragraphs a box holds.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/spacing.pptx and <out dir>/boxes.json (each box's slide, place and settings), one row of three boxes a slide.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding the base deck (testing/powerpoint-probes/text-metrics/make_decks.py).
BASE_COMMIT = "fc01edbe7e77534cd50f443825e8e4338483ca3f"
BASE = "testing/fixtures/kinsoku-strict.pptx"
OUT = sys.argv[1]
EMU_PER_PT = 12700
W, H, INSET = 2321718, 2743200, 186690
GAP = 63500
PER_ROW = 3
SLIDE_H = 540 * EMU_PER_PT

# Paragraph sets: (text, size pt, level, space after percent or None for the box's).
SETS = {
    "one": [("Plan", 49, 0)],
    "nested": [("Build", 49, 0), ("Draft", 38, 1), ("Review", 38, 1)],
    "three": [("One", 20, 0), ("Two", 20, 0), ("Three", 20, 0)],
}
ANCHORS = ["t", "ctr", "b"]
SPACINGS = [None, 100, 90, 80, 120, 150]
# (space after percent, spcFirstLastPara)
AFTERS = [(0, False), (35, False), (35, True), (0, True)]


def para(text, size, level, spacing, after):
    lnspc = f'<a:lnSpc><a:spcPct val="{spacing * 1000}"/></a:lnSpc>' if spacing else ""
    aft = f'<a:spcAft><a:spcPct val="{after * 1000}"/></a:spcAft>'
    indent = ' marL="285750" indent="-285750"' if level else ' marL="0" indent="0"'
    bullet = '<a:buChar char="&#8226;"/>' if level else "<a:buNone/>"
    return (
        f'<a:p><a:pPr lvl="{level}"{indent}>{lnspc}<a:spcBef><a:spcPct val="0"/></a:spcBef>{aft}{bullet}</a:pPr>'
        f'<a:r><a:rPr lang="en-US" sz="{size * 100}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        f'<a:latin typeface="Calibri"/><a:ea typeface="Calibri"/></a:rPr><a:t>{text}</a:t></a:r></a:p>'
    )


def shape(i, x, y, anchor, first_last, paras):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="probe {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{W}" cy="{H}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square" lIns="{INSET}" tIns="{INSET}" rIns="{INSET}" bIns="{INSET}" '
        f'anchor="{anchor}" spcFirstLastPara="{int(first_last)}"><a:noAutofit/></a:bodyPr><a:lstStyle/>'
        f"{''.join(paras)}</p:txBody></p:sp>"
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


os.makedirs(OUT, exist_ok=True)
boxes, slides, shapes = [], [], []
for set_name, items in SETS.items():
    for anchor in ANCHORS:
        for spacing in SPACINGS:
            for after, first_last in AFTERS:
                k = len(shapes)
                x = GAP + (k % PER_ROW) * (W + GAP)
                # One row a slide, in the middle, so text running past a box stays readable.
                y = (SLIDE_H - H) // 2
                paras = [para(t, s, lvl, spacing, after if lvl == 0 else 15 * (after > 0)) for t, s, lvl in items]
                shapes.append(shape(k, x, y, anchor, first_last, paras))
                boxes.append({
                    "label": f"{set_name}/{anchor}/{spacing or 'none'}/{after}/{'fl' if first_last else 'nofl'}",
                    "slide": len(slides) + 1, "x": x / EMU_PER_PT, "y": y / EMU_PER_PT,
                    "w": W / EMU_PER_PT, "h": H / EMU_PER_PT,
                    "lines": [{"text": t, "size": s, "level": lvl} for t, s, lvl in items],
                })
                if len(shapes) == PER_ROW:
                    slides.append(slide(shapes))
                    shapes = []
if shapes:
    slides.append(slide(shapes))
write_deck(deck_at(BASE_COMMIT, BASE), os.path.join(OUT, "spacing.pptx"), slides)
json.dump({"spacing": boxes}, open(os.path.join(OUT, "boxes.json"), "w"), indent=1)
print("spacing", len(slides), "slides,", len(boxes), "boxes")
