"""Writes the probe deck for how PowerPoint refits a free text shape: shrink text on overflow
(`a:normAutofit`, its `fontScale` and `lnSpcReduction`) and resize shape to fit text (`a:spAutoFit`,
the shape's `a:xfrm`).

Usage: python3 -I make_decks.py <out dir> [first|steps|spacing|nowrap|verts|lattice|styled]
Writes <out dir>/fit.pptx and <out dir>/cases.json. Each slide holds one free text box (its own
`a:xfrm`, no placeholder) described by the case of the same index. run.sh has PowerPoint save the
deck as it opened it (`opened.pptx`) and again after each box's text was set to itself
(`edited.pptx`); read.py reports what each save stores.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, slide_xml, write_deck  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
E = 12700

TEXTS = {
    "Latn": ("en-US", "Autofit text line"),
    "Hang": ("ko-KR", "자동 맞춤 한국어 문장"),
    "Hans": ("zh-CN", "自动调整简体中文句子"),
    "Hant": ("zh-TW", "自動調整繁體中文句子"),
    "Jpan": ("ja-JP", "自動調整の日本語の文章"),
}


def box(x, y, w, h, body, paras, rot=0, sid=2):
    rot_attr = f' rot="{rot * 60000}"' if rot else ""
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Fit {sid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm{rot_attr}><a:off x="{round(x * E)}" y="{round(y * E)}"/>'
        f'<a:ext cx="{round(w * E)}" cy="{round(h * E)}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody>{body}<a:lstStyle/>{paras}</p:txBody></p:sp>'
    )


def body_pr(fit, anchor="t", wrap="square", vert=None):
    attrs = f'wrap="{wrap}" anchor="{anchor}" rtlCol="0"'
    if vert:
        attrs += f' vert="{vert}"'
    return f"<a:bodyPr {attrs}>{fit}</a:bodyPr>"


def paras(script, count, size=1800, numbered=True):
    lang, text = TEXTS[script]
    out = ""
    for i in range(count):
        t = f"{text} {i + 1}" if numbered else text
        out += (f'<a:p><a:r><a:rPr lang="{lang}" altLang="en-US" sz="{size}" dirty="0"/>'
                f"<a:t>{t}</a:t></a:r></a:p>")
    return out


NORM = "<a:normAutofit/>"
SP = "<a:spAutoFit/>"
CASES = []

# Shrink on overflow: a 288 x 108 pt box, 18 pt lines, more lines each slide.
for n in range(2, 17):
    CASES.append((f"norm Latn {n} lines", box(72, 72, 288, 108, body_pr(NORM), paras("Latn", n))))
for script in ("Hang", "Hans", "Hant", "Jpan"):
    for n in (5, 9):
        CASES.append((f"norm {script} {n} lines", box(72, 72, 288, 108, body_pr(NORM), paras(script, n))))
# Shrink on overflow with vertical text: lines stand in columns across the box.
for vert in ("eaVert", "vert"):
    CASES.append((f"norm Hang {vert} 8 lines", box(72, 72, 288, 108, body_pr(NORM, vert=vert), paras("Hang", 8))))
# Shrink on overflow in a rotated box, anchored at the bottom.
CASES.append(("norm Latn 9 lines rot 30", box(72, 72, 288, 108, body_pr(NORM), paras("Latn", 9), rot=30)))
CASES.append(("norm Latn 9 lines anchor b", box(72, 72, 288, 108, body_pr(NORM, anchor="b"), paras("Latn", 9))))
# A stored scale on text that fits at full size: grown back.
CASES.append(("norm Latn 2 lines stored 55%",
              box(72, 72, 288, 108, body_pr('<a:normAutofit fontScale="55000" lnSpcReduction="20000"/>'),
                  paras("Latn", 2))))

# Resize shape to fit text: a 216 pt wide box 30 pt tall holding two 18 pt lines.
for anchor in ("t", "ctr", "b"):
    for rot in (0, 30):
        CASES.append((f"sp Latn anchor {anchor} rot {rot}",
                      box(144, 144, 216, 30, body_pr(SP, anchor=anchor), paras("Latn", 2), rot=rot)))
for script in ("Hang", "Hans", "Hant", "Jpan"):
    CASES.append((f"sp {script} anchor t", box(144, 144, 216, 30, body_pr(SP), paras(script, 2))))
# Too tall: 3% and 20% over the text.
CASES.append(("sp Latn tall 200", box(144, 144, 216, 200, body_pr(SP), paras("Latn", 2))))
CASES.append(("sp Latn tall 66", box(144, 144, 216, 66, body_pr(SP), paras("Latn", 2))))
CASES.append(("sp Latn tall 70", box(144, 144, 216, 70, body_pr(SP), paras("Latn", 2))))
# No wrap: the width follows the longest line, per alignment.
for algn in ("l", "ctr", "r"):
    p = paras("Latn", 2).replace("<a:p>", f'<a:p><a:pPr algn="{algn}"/>')
    CASES.append((f"sp Latn wrap none algn {algn}", box(144, 144, 60, 30, body_pr(SP, wrap="none"), p)))
# Vertical text: the columns grow across the box.
for vert in ("eaVert", "vert", "vert270"):
    for anchor in ("t", "ctr", "b"):
        CASES.append((f"sp Hang {vert} anchor {anchor}",
                      box(144, 72, 30, 216, body_pr(SP, anchor=anchor, vert=vert), paras("Hang", 2))))
for script in ("Hans", "Hant", "Jpan"):
    CASES.append((f"sp {script} eaVert anchor t", box(144, 72, 30, 216, body_pr(SP, vert="eaVert"), paras(script, 2))))

FIRST = CASES
STEPS = []
# The order of the steps: six 18 pt lines in boxes from 150 pt down to 24 pt tall.
for h in range(150, 21, -3):
    STEPS.append((f"norm Latn 6 lines box {h}", box(72, 72, 288, h, body_pr(NORM), paras("Latn", 6))))
# The floor: far more lines than the box holds at any step.
for n in (24, 40, 80):
    STEPS.append((f"norm Latn {n} lines", box(72, 72, 288, 108, body_pr(NORM), paras("Latn", n))))
# The 5% band of a shape that resizes to its text: 50.9 pt is what PowerPoint makes of two lines.
for h in (51, 52, 53, 53.5, 54):
    STEPS.append((f"sp Latn tall {h}", box(144, 144, 216, h, body_pr(SP), paras("Latn", 2))))
# A box wider than its no-wrap text, within and past 5%.
for w in (145, 150):
    STEPS.append((f"sp Latn wrap none wide {w}", box(144, 144, w, 51, body_pr(SP, wrap="none"), paras("Latn", 2))))
# Rotated vertical text.
STEPS.append(("sp Hang eaVert anchor t rot 30",
              box(144, 72, 30, 216, body_pr(SP, vert="eaVert"), paras("Hang", 2), rot=30)))
# Vertical text that does not wrap: its line runs down the box, per alignment.
for vert in ("eaVert", "vert270"):
    for algn in ("l", "ctr", "r"):
        p = paras("Hang", 2).replace("<a:p>", f'<a:p><a:pPr algn="{algn}"/>')
        STEPS.append((f"sp Hang {vert} wrap none algn {algn}",
                      box(144, 72, 60, 60, body_pr(SP, wrap="none", vert=vert), p)))
SPACING = []
# What a stored lnSpcReduction does to percent and exact line spacing (read from the PDF).
for label, lnspc in (("100%", ""), ("150%", '<a:lnSpc><a:spcPct val="150000"/></a:lnSpc>'),
                     ("30pt", '<a:lnSpc><a:spcPts val="3000"/></a:lnSpc>')):
    for red in (0, 20000):
        fit = f'<a:normAutofit lnSpcReduction="{red}"/>' if red else NORM
        p = paras("Latn", 4).replace("<a:p>", f"<a:p><a:pPr>{lnspc}</a:pPr>")
        SPACING.append((f"spacing {label} reduction {red}", box(72, 36, 360, 400, body_pr(fit), p)))
NOWRAP = []
# The width a box that does not wrap takes for one line of known advances.
for text in ("11111111", "Autofit", "A", "Autofit text line 1", "MMMM", "iiii"):
    p = f'<a:p><a:r><a:rPr lang="en-US" sz="1800" dirty="0"/><a:t>{text}</a:t></a:r></a:p>'
    NOWRAP.append((f"sp nowrap {text}", box(144, 144, 20, 30, body_pr(SP, wrap="none"), p)))
VERTS = []
# The other vertical kinds: which side holds for each anchor, and for each alignment
# when the line does not wrap.
for vert in ("mongolianVert", "wordArtVert", "wordArtVertRtl"):
    for anchor in ("t", "b"):
        VERTS.append((f"sp Hang {vert} anchor {anchor}",
                      box(144, 72, 30, 216, body_pr(SP, anchor=anchor, vert=vert), paras("Hang", 2))))
    p = paras("Hang", 2).replace("<a:p>", '<a:p><a:pPr algn="r"/>')
    VERTS.append((f"sp Hang {vert} wrap none algn r",
                  box(144, 72, 60, 60, body_pr(SP, wrap="none", vert=vert), p)))
LATTICE = []
# Stored settings off PowerPoint's steps, on text that fits and text that overflows.
for stored, attrs in (("90%", 'fontScale="90000"'), ("61.234%", 'fontScale="61234"'),
                      ("90% 15%", 'fontScale="90000" lnSpcReduction="15000"'),
                      ("100% 15%", 'lnSpcReduction="15000"')):
    for n in (2, 9):
        LATTICE.append((f"norm Latn {n} lines stored {stored}",
                        box(72, 72, 288, 108, body_pr(f"<a:normAutofit {attrs}/>"), paras("Latn", n))))

STYLED = []
# Lines in PowerPoint's built-in body style (the style a slide master without p:bodyStyle
# stands on): hanging bullet at 18 pt, 90 % line spacing, 10 pt before each paragraph.
BODY_PPR = ('<a:pPr marL="228600" indent="-228600"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc>'
            '<a:spcBef><a:spcPts val="1000"/></a:spcBef><a:buFont typeface="Arial"/>'
            '<a:buChar char="&#8226;"/></a:pPr>')


def styled(script, count):
    return paras(script, count).replace("<a:p>", f"<a:p>{BODY_PPR}")


for n in range(2, 10):
    STYLED.append((f"norm Latn {n} lines body style", box(72, 72, 288, 108, body_pr(NORM), styled("Latn", n))))
for anchor in ("t", "ctr"):
    for rot in (0, 30):
        STYLED.append((f"sp Latn body style anchor {anchor} rot {rot}",
                       box(144, 144, 216, 30, body_pr(SP, anchor=anchor), styled("Latn", 2), rot=rot)))
STYLED.append(("sp Latn body style 1 line", box(144, 144, 216, 30, body_pr(SP), styled("Latn", 1))))

CASES = {"first": FIRST, "steps": STEPS, "spacing": SPACING, "nowrap": NOWRAP, "verts": VERTS,
         "lattice": LATTICE, "styled": STYLED}[sys.argv[2] if len(sys.argv) > 2 else "first"]

rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, "fit.pptx"),
           [Slide(slide_xml(c), rels) for _, c in CASES])
with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump([d for d, _ in CASES], f, indent=1, ensure_ascii=False)
