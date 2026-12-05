"""Writes the probe decks for plan 06 G2b (text): each deck asks what PowerPoint draws for one row.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<deck>.pptx and <out dir>/cases.json (what each slide states).

- `warp-glyphs`: a warped body holding colour emoji (no outline), alone, among letters, in a coloured
  run, under textArchUp, textPlain and textWave1, and characters no face carries.
- `wordart-fill`: warped bodies with and without `a:bodyPr@fromWordArt`, in a box much larger than
  their text, for the arch, circle, button and plain warps and two text lengths.
- `wordart-flags`: `fromWordArt` and `forceAA` on plain and on warped text.
- `txsp`: a locked canvas shape whose text shape lies in the shape's rectangle (`a:useSpRect`) or on
  its own rectangle (`a:xfrm`).
- `math-limits`: equations at the typesetter's limits: hand breaks into 200 and 300 lines, an
  `m:alnAt` past the first line's operators and outside 1 to 255, rows of 200 and 600 members in a
  narrow box, and an n-ary with an empty operator.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
CANVAS_URI = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas"
CASES = {}


def layout_rels():
    return relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))


def deck(name, slides, cases):
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, name + ".pptx"), slides)
    CASES[name] = cases


def text_paras(text, size=2400, extra="", fill=""):
    return f'<a:p><a:r><a:rPr lang="en-US" sz="{size}"{extra}>{fill}</a:rPr><a:t>{text}</a:t></a:r></a:p>'


def body_shape(box, body_attrs, inner_body, paras, line=False):
    ln = '<a:ln w="6350"><a:solidFill><a:srgbClr val="A0A0A0"/></a:solidFill></a:ln>' if line else ""
    return Slide(slide_xml(
        '<p:sp><p:nvSpPr><p:cNvPr id="2" name="Body"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{ln}</p:spPr>'
        f'<p:txBody><a:bodyPr {body_attrs}>{inner_body}</a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>'
    ), layout_rels())


def warp(prst):
    return f'<a:prstTxWarp prst="{prst}"><a:avLst/></a:prstTxWarp>'


# ── warped glyphs without outlines ────────────────────────────────────────────────────────────
RED = '<a:solidFill><a:srgbClr val="E02020"/></a:solidFill>'
GLYPH_CASES = [
    ("plain letters, textArchUp", "ABCDEF", "textArchUp", ""),
    ("a colour emoji among letters, textArchUp", "ABC\U0001F600DEF", "textArchUp", ""),
    ("emoji only, textArchUp", "\U0001F600\U0001F680\U0001F308", "textArchUp", ""),
    ("a private-use character no face carries, textArchUp", "ABC\U000F0001DEF", "textArchUp", ""),
    ("plain letters, textPlain", "ABCDEF", "textPlain", ""),
    ("a colour emoji among letters, textPlain", "ABC\U0001F600DEF", "textPlain", ""),
    ("emoji only, textPlain", "\U0001F600\U0001F680\U0001F308", "textPlain", ""),
    ("a colour emoji among letters in a red run, textPlain", "ABC\U0001F600DEF", "textPlain", RED),
    ("one emoji, textPlain", "\U0001F600", "textPlain", ""),
    ("a colour emoji among letters, textWave1", "ABC\U0001F600DEF", "textWave1", ""),
    ("no warp: a colour emoji among letters", "ABC\U0001F600DEF", None, ""),
]
deck("warp-glyphs",
     [body_shape((80, 60, 560, 280), 'wrap="square"', warp(p) if p else "", text_paras(t, 4000, fill=f))
      for _, t, p, f in GLYPH_CASES],
     [d for d, *_ in GLYPH_CASES])

# ── fromWordArt filling the warp ──────────────────────────────────────────────────────────────
FILL_CASES = [(f, p, t) for p in ("textPlain", "textArchUp", "textArchDown", "textCircle", "textButton", "textWave1")
              for t in ("WordArt", "WordArt WordArt") for f in (False, True)]
deck("wordart-fill",
     [body_shape((60, 40, 600, 320), 'wrap="none" fromWordArt="1"' if f else 'wrap="none"',
                 warp(p) + "<a:noAutofit/>", text_paras(t, 1800), line=True)
      for f, p, t in FILL_CASES],
     [{"fromWordArt": f, "prst": p, "text": t} for f, p, t in FILL_CASES])

# ── WordArt flags ─────────────────────────────────────────────────────────────────────────────
FLAG_CASES = [(f, w) for w in (False, True) for f in ("", 'fromWordArt="1"', 'forceAA="1"', 'fromWordArt="1" forceAA="1"')]
deck("wordart-flags",
     [body_shape((80, 80, 560, 200), f'wrap="square" {f}'.strip(), warp("textWave1") if w else "",
                 text_paras("Flags and WordArt", 3200)) for f, w in FLAG_CASES],
     [{"flags": f, "warp": w} for f, w in FLAG_CASES])


# ── text shape in a locked canvas ─────────────────────────────────────────────────────────────
def canvas_shape(rect_choice, at=(40, 40), words="Canvas text"):
    text = text_paras(words, 2000)
    return (
        '<a:sp><a:nvSpPr><a:cNvPr id="3" name="Rectangle"/><a:cNvSpPr/></a:nvSpPr><a:spPr>'
        f'{xfrm(*at, 240, 120)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:solidFill><a:srgbClr val="C0E0FF"/></a:solidFill></a:spPr>'
        f'<a:txSp><a:txBody><a:bodyPr anchor="t"/><a:lstStyle/>{text}</a:txBody>{rect_choice}</a:txSp></a:sp>'
    )


def canvas_frame(children):
    x, y, w, h = 60, 60, 600, 280
    e = 12700
    return (
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Canvas"/><p:cNvGraphicFramePr/><p:nvPr/>'
        f'</p:nvGraphicFramePr>{xfrm(x, y, w, h, "p:xfrm")}<a:graphic><a:graphicData uri="{CANVAS_URI}">'
        f'<lc:lockedCanvas xmlns:lc="{CANVAS_URI}"><a:nvGrpSpPr><a:cNvPr id="0" name=""/><a:cNvGrpSpPr/>'
        f'</a:nvGrpSpPr><a:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w * e}" cy="{h * e}"/><a:chOff x="0" y="0"/>'
        f'<a:chExt cx="{w * e}" cy="{h * e}"/></a:xfrm></a:grpSpPr>{children}</lc:lockedCanvas></a:graphicData></a:graphic>'
        '</p:graphicFrame>'
    )


TXSP_CASES = [
    ("text shape in the shape's rectangle (useSpRect)", "<a:useSpRect/>"),
    ("text shape on its own rectangle (xfrm) right of the shape", xfrm(320, 40, 240, 120)),
    ("text shape on the shape's own rectangle by xfrm", xfrm(40, 40, 240, 120)),
    ("text shape on xfrm at the canvas origin", xfrm(0, 0, 240, 120)),
    ("text shape on xfrm below the shape", xfrm(40, 200, 240, 60)),
    ("text shape on a narrow xfrm inside the shape", xfrm(100, 80, 80, 60)),
]
# A text shape stating neither `a:useSpRect` nor `a:xfrm` (the schema requires one) stops PowerPoint
# 16.114 at its repair prompt: its own deck, so the others are drawn.
deck("txsp-none", [Slide(slide_xml(canvas_frame(canvas_shape(""))), layout_rels())],
     ["no text shape rectangle stated"])
LONG = "Canvas text that runs on long enough to wrap in any box narrower than the slide"
TXSP_PLACES = [
    ("useSpRect, the shape at the canvas origin", "<a:useSpRect/>", (0, 0), "Canvas text"),
    ("xfrm, the shape at the canvas origin", xfrm(320, 40, 240, 120), (0, 0), "Canvas text"),
    ("xfrm, the shape at (100, 60)", xfrm(320, 40, 240, 120), (100, 60), "Canvas text"),
    ("useSpRect, long text", "<a:useSpRect/>", (40, 40), LONG),
    ("xfrm, long text", xfrm(320, 40, 240, 120), (40, 40), LONG),
]
deck("txsp", [Slide(slide_xml(canvas_frame(canvas_shape(c))), layout_rels()) for _, c in TXSP_CASES]
     + [Slide(slide_xml(canvas_frame(canvas_shape(c, at, w))), layout_rels()) for _, c, at, w in TXSP_PLACES],
     [d for d, _ in TXSP_CASES] + [d for d, *_ in TXSP_PLACES])

# ── equations at the typesetter's limits ──────────────────────────────────────────────────────
MATH_NS = "http://schemas.openxmlformats.org/officeDocument/2006/math"


def mrun(text, size, brk=None):
    pr = ""
    if brk is not None:
        pr = "<m:rPr><m:brk/></m:rPr>" if brk == "" else f'<m:rPr><m:brk m:alnAt="{brk}"/></m:rPr>'
    italic = ' i="1"' if text.isalpha() else ""
    return (f'<m:r>{pr}<a:rPr lang="en-US" sz="{size}"{italic}><a:latin typeface="Cambria Math"/></a:rPr>'
            f"<m:t>{text}</m:t></m:r>")


def equation_slide(box, inner, size, para=True):
    omath = f"<m:oMath>{inner}</m:oMath>"
    if para:
        omath = f"<m:oMathPara><m:oMathParaPr><m:jc m:val=\"left\"/></m:oMathParaPr>{omath}</m:oMathPara>"
    paras = (
        '<a:p><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">'
        '<mc:Choice xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14">'
        f'<a14:m xmlns:m="{MATH_NS}">{omath}</a14:m></mc:Choice>'
        f'<mc:Fallback><a:r><a:rPr lang="en-US" sz="{size}"/><a:t>[equation]</a:t></a:r></mc:Fallback>'
        "</mc:AlternateContent></a:p>"
    )
    return body_shape(box, 'wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"', "<a:noAutofit/>", paras)


def hand_broken(lines, size):
    return mrun("a", size) + "".join(mrun("+", size, "") + mrun("a", size) for _ in range(lines - 1))


def terms(n, size):
    return mrun("a", size) + "".join(mrun("+", size) + mrun("a", size) for _ in range(n - 1))


ALIGNED = lambda at, size: (mrun("x", size) + mrun("=", size) + mrun("b", size) + mrun("+", size)
                            + mrun("c", size) + mrun("+", size, at) + mrun("d", size))
NARY_EMPTY = ('<m:nary><m:naryPr><m:chr m:val=""/></m:naryPr><m:sub>' + mrun("i", 2400) + "</m:sub><m:sup>"
              + mrun("n", 2400) + "</m:sup><m:e>" + mrun("x", 2400) + "</m:e></m:nary>")
MATH_CASES = [
    ("hand broken into 200 lines at 1 pt", (40, 10, 300, 520), hand_broken(200, 100), 100),
    ("hand broken into 300 lines at 1 pt", (40, 10, 300, 520), hand_broken(300, 100), 100),
    ("hand broken into 256 lines at 1 pt", (40, 10, 300, 520), hand_broken(256, 100), 100),
    ("hand broken into 258 lines at 1 pt", (40, 10, 300, 520), hand_broken(258, 100), 100),
    ("alnAt 2 of two operators", (40, 40, 600, 300), ALIGNED("2", 2400), 2400),
    ("alnAt 5 past two operators", (40, 40, 600, 300), ALIGNED("5", 2400), 2400),
    ("alnAt 0", (40, 40, 600, 300), ALIGNED("0", 2400), 2400),
    ("alnAt 300", (40, 40, 600, 300), ALIGNED("300", 2400), 2400),
    ("100 terms (199 members) in a 120 pt box at 10 pt", (40, 10, 120, 520), terms(100, 1000), 1000),
    ("300 terms (599 members) in a 120 pt box at 4 pt", (40, 10, 120, 520), terms(300, 400), 400),
    ("129 terms (257 members) in a 120 pt box at 4 pt", (40, 10, 120, 520), terms(129, 400), 400),
    ("128 terms (255 members) in a 120 pt box at 4 pt", (40, 10, 120, 520), terms(128, 400), 400),
    ("n-ary with an empty operator", (40, 40, 600, 300), NARY_EMPTY, 2400),
]
deck("math-limits", [equation_slide(b, inner, s) for _, b, inner, s in MATH_CASES], [d for d, *_ in MATH_CASES])
BREAK_CASES = [
    ("hand broken into 10 lines at 1 pt", (40, 10, 300, 520), hand_broken(10, 100), 100),
    ("hand broken into 10 lines at 2 pt", (40, 10, 300, 520), hand_broken(10, 200), 200),
    ("hand broken into 10 lines at 10 pt", (40, 10, 300, 520), hand_broken(10, 1000), 1000),
    ("hand broken into 40 lines at 10 pt", (40, 10, 300, 520), hand_broken(40, 1000), 1000),
    ("hand broken into 100 lines at 4 pt", (40, 10, 300, 520), hand_broken(100, 400), 400),
    ("hand broken into 200 lines at 2 pt", (40, 10, 300, 520), hand_broken(200, 200), 200),
    ("hand broken into 300 lines at 1.5 pt", (40, 10, 300, 520), hand_broken(300, 150), 150),
    ("hand broken into 300 lines at 2 pt", (40, 10, 300, 520), hand_broken(300, 200), 200),
]
def hand_broken_wide(lines, size, per_line):
    """`lines` lines each holding `per_line` terms."""
    line = lambda: "".join(mrun("+", size) + mrun("a", size) for _ in range(per_line - 1))
    return mrun("a", size) + line() + "".join(mrun("+", size, "") + mrun("a", size) + line() for _ in range(lines - 1))


BREAK_CASES += [
    (f"hand broken into {n} lines at 2 pt", (40, 10, 300, 520), hand_broken(n, 200), 200)
    for n in (110, 120, 127, 128, 129, 130, 150, 170)
] + [
    ("hand broken into 60 lines of 4 terms at 4 pt", (40, 10, 300, 520), hand_broken_wide(60, 400, 4), 400),
    ("hand broken into 100 lines of 3 terms at 3 pt", (40, 10, 300, 520), hand_broken_wide(100, 300, 3), 300),
]
def hand_broken_joined(lines, size):
    """`lines` lines, each continued line one run `+a` opening with the break."""
    return mrun("a", size) + "".join(mrun("+a", size, "") for _ in range(lines - 1))


def two_lines(terms_each, size):
    first = mrun("a", size) + "".join(mrun("+", size) + mrun("a", size) for _ in range(terms_each - 1))
    second = mrun("+", size, "") + mrun("a", size) + "".join(mrun("+", size) + mrun("a", size) for _ in range(terms_each - 1))
    return first + second


MEMBER_CASES = [
    ("2 lines of 150 terms at 2 pt", (40, 10, 640, 520), two_lines(150, 200), 200),
    ("10 lines of 10 terms at 2 pt", (40, 10, 300, 520), hand_broken_wide(10, 200, 10), 200),
    ("10 lines of 11 terms at 2 pt", (40, 10, 300, 520), hand_broken_wide(10, 200, 11), 200),
] + [
    (f"hand broken into {n} lines at 2 pt", (40, 10, 300, 520), hand_broken(n, 200), 200) for n in (101, 102, 103, 105)
] + [
    ("200 lines, each continued line one run", (40, 10, 300, 520), hand_broken_joined(200, 200), 200),
    ("100 lines at 2 pt", (40, 10, 300, 520), hand_broken(100, 200), 200),
]
MEMBER_CASES += [
    (f"2 lines of {n} terms at 2 pt", (40, 10, 640, 520), two_lines(n, 200), 200) for n in (64, 100, 120, 127, 128, 129, 140)
]
MEMBER_CASES += [
    (f"2 lines of {n} terms at 2 pt", (40, 10, 640, 520), two_lines(n, 200), 200) for n in (105, 110, 115)
] + [
    (f"{lines} lines of {n} terms at 2 pt", (40, 10, 640, 520), hand_broken_wide(lines, 200, n), 200)
    for lines, n in ((4, 60), (3, 80), (20, 12), (8, 30))
]
def extra(k, size):
    """`k` more letters at the end of the last line."""
    return "".join(mrun("a", size) for _ in range(k))


LIMIT_CASES = [
    (f"2 lines of 100 terms and {k} more letters at 2 pt", (40, 10, 640, 520), two_lines(100, 200) + extra(k, 200), 200)
    for k in (1, 2, 3, 4)
] + [
    (f"101 lines and {k} more letters at 2 pt", (40, 10, 300, 520), hand_broken(101, 200) + extra(k, 200), 200)
    for k in (1, 2, 3, 4)
] + [
    (f"{n} lines at 2 pt", (40, 10, 300, 520), hand_broken(n, 200), 200) for n in (50, 75)
]
def more_terms(k, size):
    """`k` more `+a` at the end of the last line."""
    return "".join(mrun("+", size) + mrun("a", size) for _ in range(k))


LIMIT_CASES += [
    (f"2 lines of 100 terms and {k} more terms at 2 pt", (40, 10, 640, 520), two_lines(100, 200) + more_terms(k, 200), 200)
    for k in (1, 2)
] + [
    (f"{lines} lines of 2 terms at 2 pt", (40, 10, 300, 520), hand_broken_wide(lines, 200, 2), 200)
    for lines in (67, 68)
]
LIMIT_CASES += [
    (f"{lines} lines of {n} terms at 2 pt", (40, 10, 300, 520), hand_broken_wide(lines, 200, n), 200)
    for lines, n in ((30, 2), (40, 2), (50, 2), (60, 2), (30, 3), (50, 3), (20, 5), (34, 2))
]
deck("math-limit", [equation_slide(b, inner, s) for _, b, inner, s in LIMIT_CASES], [d for d, *_ in LIMIT_CASES])
deck("math-members", [equation_slide(b, inner, s) for _, b, inner, s in MEMBER_CASES], [d for d, *_ in MEMBER_CASES])
deck("math-breaks", [equation_slide(b, inner, s) for _, b, inner, s in BREAK_CASES], [d for d, *_ in BREAK_CASES])

with open(os.path.join(OUT, "cases.json"), "w") as f:
    json.dump(CASES, f, indent=1)
