"""Writes the probe decks for the rules the VRT against PowerPoint left open: text boxes on
the first slide of kinsoku-strict.pptx (its other slides hidden), and copies of chart and
placeholder fixtures with one setting changed.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<probe>.pptx and <out dir>/boxes.json, the boxes each text probe placed.
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
TESTING = os.path.join(HERE, "..", "..")
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import deck_at  # noqa: E402

# The last commit holding the fixtures the decks copy, deleted when the feature deck took their
# checks over.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
OUT = sys.argv[1]
EMU_PER_PT = 12700
BOXES = {}


def fixture(name):
    """The fixture `name` (under testing/fixtures) as FIXTURES_COMMIT holds it."""
    return deck_at(FIXTURES_COMMIT, "testing/fixtures/" + name)


def derive(src, name, edits):
    """Copies `src` to <name>.pptx with each part in `edits` passed through its function."""
    zin = zipfile.ZipFile(src)
    zout = zipfile.ZipFile(os.path.join(OUT, name + ".pptx"), "w", zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename in edits:
            data = edits[item.filename](data.decode("utf-8")).encode("utf-8")
        zout.writestr(item, data)
    zout.close()


def sub1(pattern, repl):
    def f(s):
        n, k = re.subn(pattern, repl, s, count=1, flags=re.S)
        assert k == 1, pattern
        return n
    return f


def chain(*fs):
    def f(s):
        for g in fs:
            s = g(s)
        return s
    return f


def esc(t):
    return t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def rpr(size, latin=None, ea=None, lang="en-US", extra="", underline=False):
    attrs = f'lang="{lang}" sz="{int(size * 100)}"' + (' u="sng"' if underline else "") + extra
    faces = ""
    if latin:
        faces += f'<a:latin typeface="{latin}"/>'
    if ea:
        faces += f'<a:ea typeface="{ea}"/>'
    return f'<a:rPr {attrs}><a:solidFill><a:srgbClr val="000000"/></a:solidFill>{faces}</a:rPr>'


def run(text, size, **kw):
    return f"<a:r>{rpr(size, **kw)}<a:t>{esc(text)}</a:t></a:r>"


def para(*runs, ppr="<a:pPr><a:buNone/></a:pPr>"):
    return f"<a:p>{ppr}{''.join(runs)}</a:p>"


def box(i, x, y, w, h, paras, body_extra=""):
    """A text box at x, y (pt), w by h, with no insets, anchored at the top."""
    e = lambda v: int(round(v * EMU_PER_PT))
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="probe {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"{body_extra}>'
        f"<a:noAutofit/></a:bodyPr><a:lstStyle/>{''.join(paras)}</p:txBody></p:sp>"
    )


def text_deck(name, boxes):
    """boxes: [(label, x, y, w, h, paras)]. One slide holding the boxes."""
    shapes = "".join(box(i, x, y, w, h, ps) for i, (_, x, y, w, h, ps) in enumerate(boxes))
    BOXES[name] = [{"label": label, "x": x, "y": y, "w": w, "h": h} for label, x, y, w, h, _ in boxes]
    base = fixture("kinsoku-strict.pptx")

    def slide1(s):
        return re.sub(r"(<p:grpSpPr/>).*(</p:spTree>)", lambda m: m.group(1) + shapes + m.group(2), s, count=1, flags=re.S)

    def hide(s):
        return s.replace("<p:sld ", '<p:sld show="0" ', 1)

    derive(base, name, {
        "ppt/slides/slide1.xml": slide1,
        "ppt/slides/slide2.xml": hide,
        "ppt/slides/slide3.xml": hide,
    })


# ── Line metrics: the first baseline and the line pitch of one face at six sizes ──
SIZES = [12, 18, 24, 36, 48, 60]
GRID = [(20, 20), (250, 20), (480, 20), (20, 250), (250, 250), (480, 250)]


def line_metric_deck(name, text, **kw):
    boxes = []
    for size, (x, y) in zip(SIZES, GRID):
        boxes.append((f"{size}", x, y, 220, 220, [para(run(text, size, **kw)), para(run(text, size, **kw))]))
    text_deck(name, boxes)


line_metric_deck("lm-noto", "한글가", latin="Noto Sans CJK KR", ea="Noto Sans CJK KR", lang="ko-KR")
line_metric_deck("lm-noto-arial", "한글가", latin="Arial", ea="Noto Sans CJK KR", lang="ko-KR")
line_metric_deck("lm-noto-ja", "かなカ", latin="Arial", ea="Noto Sans CJK KR", lang="ja-JP")
line_metric_deck("lm-noto-underline", "한글가", latin="Noto Sans CJK KR", ea="Noto Sans CJK KR", lang="ko-KR", underline=True)
line_metric_deck("lm-noto-latin", "Hxg", latin="Noto Sans CJK KR", ea="Noto Sans CJK KR")
line_metric_deck("lm-malgun", "한글가", latin="Malgun Gothic", ea="Malgun Gothic", lang="ko-KR")
line_metric_deck("lm-calibri", "Hxg", latin="Calibri")
line_metric_deck("lm-arial", "Hxg", latin="Arial")

# ── Mixed sizes on one line ──
CAL = {"latin": "Calibri"}
NOTO = {"latin": "Noto Sans CJK KR", "ea": "Noto Sans CJK KR", "lang": "ko-KR"}
text_deck("mixed-sizes", [
    ("20+24", 20, 20, 220, 120, [para(run("Ab ", 20, **CAL), run("Cd", 24, **CAL)), para(run("Ab", 20, **CAL))]),
    ("24+20", 250, 20, 220, 120, [para(run("Ab ", 24, **CAL), run("Cd", 20, **CAL)), para(run("Ab", 20, **CAL))]),
    ("12+36", 480, 20, 220, 120, [para(run("Ab ", 12, **CAL), run("Cd", 36, **CAL)), para(run("Ab", 12, **CAL))]),
    ("36+12", 20, 160, 220, 120, [para(run("Ab ", 36, **CAL), run("Cd", 12, **CAL)), para(run("Ab", 12, **CAL))]),
    ("20/20+24", 250, 160, 220, 120, [para(run("Ab", 20, **CAL)), para(run("Ab ", 20, **CAL), run("Cd", 24, **CAL))]),
    ("noto20+24", 480, 160, 220, 120, [para(run("가나 ", 20, **NOTO), run("다라", 24, **NOTO)), para(run("가나", 20, **NOTO))]),
    ("cal12+noto36", 20, 300, 220, 120, [para(run("Ab ", 12, **CAL), run("가", 36, **NOTO)), para(run("Ab", 12, **CAL))]),
    ("24 alone", 250, 300, 220, 120, [para(run("Cd", 24, **CAL)), para(run("Ab", 20, **CAL))]),
    ("36 alone", 480, 300, 220, 120, [para(run("Cd", 36, **CAL)), para(run("Ab", 12, **CAL))]),
])

# ── Baseline-shifted runs at three sizes, and their effect on the line ──
SHIFTS = [10000, 30000, 50000, 100000, -10000, -25000, -40000, -50000]


def scripts_deck(name, size, base_text, **kw):
    paras = [para(run(base_text, size, **kw), run("2", size, extra=f' baseline="{b}"', **kw), run("y", size, **kw)) for b in SHIFTS]
    text_deck(name, [(f"{size}", 20, 20, 400, 500, paras)])


scripts_deck("scripts-12", 12, "Hx", **CAL)
scripts_deck("scripts-24", 24, "Hx", **CAL)
scripts_deck("scripts-48", 48, "Hx", **CAL)
scripts_deck("scripts-noto-24", 24, "한x", **NOTO)


def shifted(b):
    return [para(run("Hx", 24, **CAL), run("2", 24, extra=f' baseline="{b}"', **CAL)), para(run("Hx", 24, **CAL))]


text_deck("scripts-lines", [
    ("plain", 20, 20, 160, 150, [para(run("Hx", 24, **CAL)), para(run("Hx", 24, **CAL))]),
    ("sup30", 190, 20, 160, 150, shifted(30000)),
    ("sup100", 360, 20, 160, 150, shifted(100000)),
    ("sub25", 530, 20, 160, 150, shifted(-25000)),
    ("sub50", 20, 200, 160, 150, shifted(-50000)),
    ("only sup30", 190, 200, 160, 150, [para(run("2", 24, extra=' baseline="30000"', **CAL)), para(run("Hx", 24, **CAL))]),
])

# ── Data label legend keys and number formats (chart fixtures with one setting changed) ──
FULL = '<c:showVal val="1"/><c:showCatName val="{cat}"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/>'


def labels(size, key=1, cat=0):
    txpr = f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>'
    return f'<c:dLbls>{txpr}<c:showLegendKey val="{key}"/>' + FULL.format(cat=cat) + "</c:dLbls>"


charts05 = fixture("writer/05_charts.pptx")
for size in (900, 1400, 2000):
    derive(charts05, f"label-key-{size // 100}", {"ppt/charts/chart1.xml": sub1(r"<c:dLbls><c:showVal val=\"1\"/></c:dLbls>", labels(size))})
derive(charts05, "label-key-cat-14", {"ppt/charts/chart1.xml": sub1(r"<c:dLbls><c:showVal val=\"1\"/></c:dLbls>", labels(1400, cat=1))})
derive(charts05, "label-nokey-14", {"ppt/charts/chart1.xml": sub1(r"<c:dLbls><c:showVal val=\"1\"/></c:dLbls>", labels(1400, key=0))})

scale = fixture("writer/chart-scale.pptx")
NF = '<c:numFmt formatCode="#,##0.0" sourceLinked="{linked}"/>'
ORIGINAL = r'<c:dLbls><c:numFmt formatCode="#,##0.0" sourceLinked="0"/><c:showVal val="1"/></c:dLbls>'


def numfmt(linked=0, cat=0):
    return "<c:dLbls>" + NF.format(linked=linked) + '<c:showLegendKey val="0"/>' + FULL.format(cat=cat) + "</c:dLbls>"


derive(scale, "numfmt-stated", {"ppt/charts/chart4.xml": sub1(ORIGINAL, numfmt())})
derive(scale, "numfmt-stated-cat", {"ppt/charts/chart4.xml": sub1(ORIGINAL, numfmt(cat=1))})
derive(scale, "numfmt-linked", {"ppt/charts/chart4.xml": sub1(ORIGINAL, numfmt(linked=1))})
derive(scale, "numfmt-original", {})
derive(scale, "numfmt-series", {"ppt/charts/chart4.xml": chain(
    sub1(ORIGINAL, ""),
    sub1(r'(<a:srgbClr val="4472C4"/></a:solidFill></a:ln></c:spPr>)', lambda m: m.group(1) + numfmt()),
)})

# ── Placeholders whose whole chain states no geometry ──
latin = os.path.join(TESTING, "corpus", "decks", "generated", "inherit-latin.pptx")
NO_GEOM_TITLE = (
    '<a:off x="609600" y="457200"/><a:ext cx="10972800" cy="762000"/></a:xfrm>'
    '<a:solidFill><a:srgbClr val="FFC000"/></a:solidFill><a:ln w="38100"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr>'
)
NO_GEOM_BODY = '<a:off x="609600" y="1428750"/><a:ext cx="10972800" cy="2857500"/></a:xfrm><a:solidFill><a:srgbClr val="9DC3E6"/></a:solidFill></p:spPr>'
no_geometry = chain(
    sub1(r'<a:off x="609600" y="457200"/><a:ext cx="10972800" cy="762000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>', NO_GEOM_TITLE),
    sub1(r'<a:off x="609600" y="1428750"/><a:ext cx="10972800" cy="2857500"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>', NO_GEOM_BODY),
)
derive(latin, "placeholder-no-geometry", {"ppt/slides/slide1.xml": no_geometry})
MASTER_TITLE = (
    '<p:sp><p:nvSpPr><p:cNvPr id="9" name="Master title"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>'
    '<p:spPr><a:xfrm><a:off x="609600" y="457200"/><a:ext cx="10972800" cy="762000"/></a:xfrm><a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom></p:spPr>'
    '<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-GB"/><a:t>Title</a:t></a:r></a:p></p:txBody></p:sp>'
)
derive(latin, "placeholder-master-ellipse", {
    "ppt/slides/slide1.xml": no_geometry,
    "ppt/slideMasters/slideMaster1.xml": sub1(r"(<p:grpSpPr/>)", lambda m: m.group(1) + MASTER_TITLE),
})

# ── Glyph fallback: which face draws a character the run's face lacks ──
CHARS = "①⑳⑴⒈⒜Ⓐⓐ㉑★☆●■◆▲←∀√≠✓✔☐♠※㈜〒℃№™€"


def glyph_deck(name, **kw):
    half = len(CHARS) // 2
    cols = [CHARS[:half], CHARS[half:]]
    boxes = []
    for k, chars in enumerate(cols):
        boxes.append((f"col{k}", 20 + 300 * k, 20, 280, 500, [para(run("x" + c, 14, **kw)) for c in chars]))
    text_deck(name, boxes)


glyph_deck("glyph-en-arial", latin="Arial")
glyph_deck("glyph-en-calibri", latin="Calibri")
glyph_deck("glyph-en-times", latin="Times New Roman")
glyph_deck("glyph-ko-arial", latin="Arial", lang="ko-KR")
glyph_deck("glyph-ja-arial", latin="Arial", lang="ja-JP")
glyph_deck("glyph-zh-cn-arial", latin="Arial", lang="zh-CN")
glyph_deck("glyph-zh-tw-arial", latin="Arial", lang="zh-TW")
glyph_deck("glyph-ko-malgun", latin="Arial", ea="Malgun Gothic", lang="ko-KR")

# The characters Latin faces hold some of: geometric shapes, boxes and blocks, arrows, technical signs, suits
# and dingbats, punctuation and letterlike signs, 32 to a column.
SIGNS = "".join(map(chr, [
    *range(0x25A0, 0x2600), 0x2500, 0x2502, 0x250C, 0x2550, 0x2551, 0x2580, 0x2588, 0x2591, 0x2592, 0x2593,
    *range(0x2190, 0x219A), 0x21A8, 0x21B5, *range(0x21D0, 0x21D6), 0x21E6, 0x2302, 0x2310, 0x2318, 0x2320, 0x23CE,
    0x2600, 0x2601, 0x260E, 0x2611, 0x2612, 0x2615, 0x263A, 0x263B, 0x263C, 0x2640, 0x2642, *range(0x2660, 0x2670),
    0x2702, 0x2716, 0x271A, 0x2726, 0x2756, 0x2776, 0x278A, 0x2794, 0x27A1, 0x27A4, 0x2B06, 0x2B1B, 0x2B24, 0x2B50,
    0x2016, 0x2017, 0x2023, 0x2025, 0x2030, 0x2032, 0x2033, 0x203C, 0x203E, 0x2042, 0x2044, 0x2070, 0x207F, 0x2081,
    0x20A9, 0x20BF, 0x2105, 0x2113, 0x2120, 0x2126, 0x212E, 0x2153, 0x215B, 0x2160, 0x2170, 0x2202, 0x220F, 0x2211,
]))


def signs_deck(name, **kw):
    columns = [SIGNS[i:i + 32] for i in range(0, len(SIGNS), 32)]
    text_deck(name, [
        (f"col{k}", 20 + 100 * k, 10, 90, 520, [para(run("x" + c, 10, **kw)) for c in chars])
        for k, chars in enumerate(columns)
    ])


for key, face in (("arial", "Arial"), ("calibri", "Calibri"), ("cambria", "Cambria"), ("verdana", "Verdana"),
                  ("georgia", "Georgia"), ("times", "Times New Roman"), ("consolas", "Consolas")):
    signs_deck(f"glyph-signs-{key}", latin=face)
signs_deck("glyph-signs-calibri-malgun", latin="Calibri", ea="Malgun Gothic")
signs_deck("glyph-signs-calibri-ko", latin="Calibri", lang="ko-KR")


def numbered(face, lang="en-US"):
    ppr = '<a:pPr marL="342900" indent="-342900"><a:buAutoNum type="circleNumDbPlain"/></a:pPr>'
    return [para(run(f"{face} {lang}", 18, latin=face, lang=lang), ppr=ppr) for _ in range(2)]


text_deck("glyph-autonumber", [
    ("arial", 20, 20, 330, 120, numbered("Arial")),
    ("calibri", 370, 20, 330, 120, numbered("Calibri")),
    ("times", 20, 160, 330, 120, numbered("Times New Roman")),
    ("arial-ko", 370, 160, 330, 120, numbered("Arial", "ko-KR")),
])

# ── Vertical forms: punctuation standing upright in an eaVert box, one face a box ──
FORMS = "日「日」日、日。日，日ー日（日）日"
FORM_FACES = ["Malgun Gothic", "Yu Gothic", "Noto Sans CJK KR", "Noto Sans CJK JP", "Batang", "Microsoft YaHei"]


def vertical_box(i, x, face):
    e = lambda v: int(round(v * EMU_PER_PT))
    r = run(FORMS, 24, latin=face, ea=face, lang="ja-JP")
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="forms {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(20)}"/><a:ext cx="{e(60)}" cy="{e(500)}"/></a:xfrm>'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody><a:bodyPr vert="eaVert" wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"><a:noAutofit/></a:bodyPr>'
        f"<a:lstStyle/>{para(r)}</p:txBody></p:sp>"
    )


def vertical_forms(s):
    shapes = "".join(vertical_box(i, 20 + 100 * i, face) for i, face in enumerate(FORM_FACES))
    return re.sub(r"(<p:grpSpPr/>).*(</p:spTree>)", lambda m: m.group(1) + shapes + m.group(2), s, count=1, flags=re.S)


BOXES["vertical-forms"] = [{"label": face, "x": 20 + 100 * i, "y": 20, "w": 60, "h": 500} for i, face in enumerate(FORM_FACES)]
derive(fixture("kinsoku-strict.pptx"), "vertical-forms", {
    "ppt/slides/slide1.xml": vertical_forms,
    "ppt/slides/slide2.xml": lambda s: s.replace("<p:sld ", '<p:sld show="0" ', 1),
    "ppt/slides/slide3.xml": lambda s: s.replace("<p:sld ", '<p:sld show="0" ', 1),
})

# ── Breaking inside Latin words: where nothing, the shape, its list style or the deck's styles
# state latinLnBrk (writer/34_creative_portfolio.pptx, whose master styles state it 0 and whose
# presentation states no default text style) ──
LATIN = "The extraordinarily comprehensive documentation explains well-known everything"
MIXED = "한국어 문장과 English vocabulary extraordinarily 섞인 문단입니다"
BREAK_BOXES = [
    ("none", "", "", LATIN, "en-US"),
    ("own 1", ' latinLnBrk="1"', "", LATIN, "en-US"),
    ("own 0", ' latinLnBrk="0"', "", LATIN, "en-US"),
    ("list 0", "", '<a:lvl1pPr latinLnBrk="0"/>', LATIN, "en-US"),
    ("mixed none", "", "", MIXED, "ko-KR"),
    ("mixed 1", ' latinLnBrk="1"', "", MIXED, "ko-KR"),
]


def break_slide(s):
    e = lambda v: int(round(v * EMU_PER_PT))
    shapes = ""
    for i, (label, attr, lst, text, lang) in enumerate(BREAK_BOXES):
        x, y = 20 + 230 * (i % 3), 20 + 190 * (i // 3)
        shapes += (
            f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="{label}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(150)}" cy="{e(170)}"/></a:xfrm>'
            f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
            f'<p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"><a:noAutofit/></a:bodyPr>'
            f'<a:lstStyle>{lst}</a:lstStyle><a:p><a:pPr{attr}/>{run(text, 18, latin="Calibri", ea="Malgun Gothic", lang=lang)}</a:p></p:txBody></p:sp>'
        )
    return re.sub(r"(<p:spTree>.*?<p:grpSpPr>.*?</p:grpSpPr>|<p:spTree>.*?<p:grpSpPr/>).*(</p:spTree>)", lambda m: m.group(1) + shapes + m.group(2), s, count=1, flags=re.S)


def hide_rest(n):
    return {f"ppt/slides/slide{k}.xml": (lambda s: s.replace("<p:sld ", '<p:sld show="0" ', 1)) for k in range(2, n + 1)}


BOXES["latin-breaks"] = [
    {"label": label, "x": 20 + 230 * (i % 3), "y": 20 + 190 * (i // 3), "w": 150, "h": 170}
    for i, (label, *_rest) in enumerate(BREAK_BOXES)
]
portfolio = fixture("writer/34_creative_portfolio.pptx")
DEFAULT_STYLE = '<p:defaultTextStyle><a:lvl1pPr{attr}><a:defRPr sz="1800"/></a:lvl1pPr></p:defaultTextStyle>'
for name, presentation, master in [
    ("latin-breaks", None, None),
    ("latin-breaks-default-0", DEFAULT_STYLE.format(attr=' latinLnBrk="0"'), None),
    ("latin-breaks-default-1", DEFAULT_STYLE.format(attr=' latinLnBrk="1"'), None),
    ("latin-breaks-default-unstated", DEFAULT_STYLE.format(attr=""), None),
    ("latin-breaks-master-1", None, ' latinLnBrk="1"'),
]:
    edits = {"ppt/slides/slide1.xml": break_slide, **hide_rest(5)}
    if presentation:
        edits["ppt/presentation.xml"] = sub1(r"(</p:presentation>)", lambda m, p=presentation: p + m.group(1))
    if master:
        edits["ppt/slideMasters/slideMaster1.xml"] = lambda s, a=master: s.replace(' latinLnBrk="0"', a)
    derive(portfolio, name, edits)
    BOXES[name] = BOXES["latin-breaks"]

with open(os.path.join(OUT, "boxes.json"), "w") as f:
    json.dump(BOXES, f, indent=1, ensure_ascii=False)
