"""Writes the text-metrics probe decks over kinsoku-strict.pptx's masters, with every `kern`
the base deck's styles state removed so a run that names none is unkerned by inheritance too.

- `kerning.pptx`: one line a paragraph, each a string of pairs the face's GPOS `kern` feature
  adjusts, repeated so the shift adds up past the PDF's position grid. A box holds one face,
  string class, size and kerning arm, one line a language. The arms are `run` (`kern="1200"` on
  the run), `style` (`kern="1200"` in the box's list style, the run silent) and `none`.
- `kerning-faces.pptx`: the Latin line at 28 pt, `run` and `none`, in faces holding the GPOS
  feature, the TrueType `kern` table or both.
- `mixed.pptx`: stacks of lines in one face and in runs naming two (a Latin face and an East Asian
  face), at sizes where the candidate rules for a line drawn in several faces disagree; and the
  boxes that tell which faces join a line (the paragraph mark, breaks, wrapping, two runs).
- `breaks.pptx`: a line ended by an `<a:br>` whose run names a face other than the text's, as the
  first line of a box and as the second, in Arial and four East Asian faces, Latin text breaking in
  an East Asian face and East Asian text in Arial, at 80, 100 and 150 %; the same lines breaking in
  their own face beside them.
- `rounding.pptx`: three one-line paragraphs a box in Malgun Gothic, Meiryo, Arial, Calibri and
  Han in a Calibri + Noto Sans CJK KR run, at every size from 10 to 72 pt in hundredths where the
  rule of README.md puts one of the three baselines in [n + 0.490, n + 0.502].
- `rounding-deep.pptx`: deep stacks at half-point sizes already read near a half.
- `rounding-pct.pptx`: boxes at line spacings from 100 % down to 99.95 % in steps of 0.001 %, and
  fifteen Calibri lines at spacings from 95 to 101 % in steps of 0.05 %.
- `pitch.pptx`: ten single-spaced paragraphs a box in Calibri and Noto Sans CJK KR at 10, 12, 18
  and 28 pt, at 100, 90 and 150 %; the same lines broken by `<a:br/>` and by wrapping; boxes moved
  down by fractions of a point; Han lines whose run names Calibri as its Latin face; and the boxes of feature-deck slide `text/scripts`.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/kerning.pptx, <out dir>/kerning-faces.pptx, <out dir>/pitch.pptx, <out dir>/mixed.pptx,
<out dir>/breaks.pptx, <out dir>/rounding.pptx, <out dir>/rounding-deep.pptx,
<out dir>/rounding-pct.pptx and
<out dir>/boxes.json (each box's slide, place and lines).
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, write_deck  # noqa: E402

# The last commit holding the base deck, deleted when the feature deck took its check over.
BASE_COMMIT = "fc01edbe7e77534cd50f443825e8e4338483ca3f"
BASE = "testing/fixtures/kinsoku-strict.pptx"
OUT = sys.argv[1]
EMU_PER_PT = 12700
SLIDE_W, SLIDE_H = 720.0, 540.0
MARGIN = 10.0
BOXES = {}

CALIBRI = {"latin": "Calibri", "ea": "Calibri"}
NOTO = {"latin": "Noto Sans CJK KR", "ea": "Noto Sans CJK KR"}
SERIF = {"latin": "Noto Serif CJK KR", "ea": "Noto Serif CJK KR"}
FACES = {"calibri": CALIBRI, "noto-sans-kr": NOTO, "noto-serif-kr": SERIF}
# Faces that tell the font's GPOS `kern` feature from its TrueType `kern` table: GPOS only (Yu
# Gothic, Noto Sans), both (Meiryo, Arial), the table only (Malgun Gothic, Verdana).
TABLE_FACES = {name: {"latin": family, "ea": family} for name, family in [
    ("yu-gothic", "Yu Gothic"), ("noto-sans", "Noto Sans"), ("meiryo", "Meiryo"), ("arial", "Arial"),
    ("malgun-gothic", "Malgun Gothic"), ("verdana", "Verdana"), ("noto-sans-kr", "Noto Sans CJK KR"),
]}

# The pairs each face's kern feature adjusts (values in kerning README), three of each.
LATIN = "AVAVAVToToToWaWaWaYoYoYo"
KANA = {"noto-sans-kr": "べてべてべてアノアノアノすへすへすへ", "noto-serif-kr": "アノアノアノすイすイすイアイアイアイ"}
KANA_PUNCT = "ア、ア、ア、す。す。す。"
# No Hangul or Han pair is kerned by any face on this machine; these lines show nothing else moves.
HANGUL = "글자를나란히놓습니다"
HANS = "文字并排排列"
HANT = "文字並排排列"


def esc(t):
    return t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def e(v):
    return int(round(v * EMU_PER_PT))


def rpr(size, face, lang, kern=None):
    k = f' kern="{kern}"' if kern is not None else ""
    return (
        f'<a:rPr lang="{lang}" altLang="en-US" sz="{int(round(size * 100))}"{k}>'
        '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        f'<a:latin typeface="{face["latin"]}"/><a:ea typeface="{face["ea"]}"/></a:rPr>'
    )


def para(text, size, face, lang, kern=None, spacing=None, breaks=False):
    lnspc = f'<a:lnSpc><a:spcPct val="{int(spacing * 1000)}"/></a:lnSpc>' if spacing else ""
    ppr = f"<a:pPr>{lnspc}<a:buNone/></a:pPr>"
    if breaks:
        parts = [f"<a:r>{rpr(size, face, lang, kern)}<a:t>{esc(t)}</a:t></a:r>" for t in text]
        body = f'<a:br>{rpr(size, face, lang, kern)}</a:br>'.join(parts)
    else:
        body = f"<a:r>{rpr(size, face, lang, kern)}<a:t>{esc(text)}</a:t></a:r>"
    return f"<a:p>{ppr}{body}</a:p>"


def shape(i, x, y, w, h, paras, list_kern=None, insets=False):
    """A text box at x, y (pt), w by h; with no insets and anchored at the top unless `insets`."""
    body = '<a:bodyPr/>' if insets else (
        '<a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"><a:noAutofit/></a:bodyPr>'
    )
    lst = f'<a:lstStyle><a:lvl1pPr><a:defRPr kern="{list_kern}"/></a:lvl1pPr></a:lstStyle>' if list_kern else "<a:lstStyle/>"
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="probe {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm>'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f"<p:txBody>{body}{lst}{''.join(paras)}</p:txBody></p:sp>"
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
    """kinsoku-strict.pptx with every kern attribute of its styles removed."""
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


class Deck:
    """Boxes flowed into columns, top to bottom and left to right, slide after slide."""

    def __init__(self, name):
        self.name = name
        self.slides = [[]]
        self.x, self.y, self.col_w = MARGIN, MARGIN, 0.0
        BOXES[name] = []

    def new_slide(self):
        self.slides.append([])
        self.x, self.y, self.col_w = MARGIN, MARGIN, 0.0

    def place(self, w, h):
        if self.y + h > SLIDE_H - MARGIN and self.y > MARGIN:
            self.x += self.col_w + MARGIN
            self.y, self.col_w = MARGIN, 0.0
        if self.x + w > SLIDE_W - MARGIN and self.x > MARGIN:
            self.new_slide()
        at = (self.x, self.y)
        self.y += h + MARGIN
        self.col_w = max(self.col_w, w)
        return at

    def add(self, label, w, h, paras, lines, at=None, meta=None, **kw):
        x, y = at if at else self.place(w, h)
        shapes = self.slides[-1]
        shapes.append(shape(len(shapes), x, y, w, h, paras, **kw))
        BOXES[self.name].append({"label": label, "slide": len(self.slides), "x": x, "y": y, "w": w, "h": h, "lines": lines, **(meta or {})})

    def write(self, base):
        write_deck(base, os.path.join(OUT, self.name + ".pptx"), [slide(s) for s in self.slides if s])


def width_em(text):
    return sum(0.8 if ord(c) < 0x2000 else 1.0 for c in text)


def kerning_deck(base):
    deck = Deck("kerning")
    for face_name, face in FACES.items():
        classes = [("latin", LATIN, ["en-US", "ko-KR", "ja-JP", "zh-CN", "zh-TW"])]
        if face_name != "calibri":
            classes.append(("kana", KANA[face_name], ["ja-JP", "en-US", "ko-KR", "zh-CN"]))
            classes.append(("kana-punct", KANA_PUNCT, ["ja-JP", "en-US"]))
            classes.append(("hangul", HANGUL, ["ko-KR", "en-US"]))
            classes.append(("hans", HANS, ["zh-CN", "en-US"]))
            classes.append(("hant", HANT, ["zh-TW", "en-US"]))
        for cls, text, langs in classes:
            sizes = [28] if cls in ("hangul", "hans", "hant") else [10, 12, 28]
            for size in sizes:
                for arm in ("run", "style", "none"):
                    run_kern = 1200 if arm == "run" else None
                    paras = [para(text, size, face, lang, kern=run_kern) for lang in langs]
                    lines = [{"text": text, "lang": lang, "size": size} for lang in langs]
                    w = width_em(text) * size + 30
                    h = len(langs) * size * 1.25 + 6
                    deck.add(f"{face_name}/{cls}/{size}/{arm}", w, h, paras, lines,
                             list_kern=1200 if arm == "style" else None)
    deck.write(base)


def kerning_faces_deck(base):
    deck = Deck("kerning-faces")
    langs = ["en-US", "ja-JP"]
    for face_name, face in TABLE_FACES.items():
        for arm in ("run", "none"):
            paras = [para(LATIN, 28, face, lang, kern=1200 if arm == "run" else None) for lang in langs]
            lines = [{"text": LATIN, "lang": lang, "size": 28} for lang in langs]
            deck.add(f"{face_name}/latin/28/{arm}", width_em(LATIN) * 28 + 30, len(langs) * 35 + 6, paras, lines)
    deck.write(base)


PITCH_SIZES = [10, 12, 18, 28]
PITCH_TEXT = {"calibri": "Hxg", "noto-sans-kr": "한글가"}
PITCH_LINES = 10


def pitch_deck(base):
    deck = Deck("pitch")
    for face_name in ("calibri", "noto-sans-kr"):
        face = FACES[face_name]
        for spacing in (100, 90, 150):
            if deck.slides[-1]:
                deck.new_slide()
            for k, size in enumerate(PITCH_SIZES):
                texts = [f"{PITCH_TEXT[face_name]} {n + 1}" for n in range(PITCH_LINES)]
                paras = [para(t, size, face, "ko-KR" if face_name != "calibri" else "en-US", spacing=spacing) for t in texts]
                lines = [{"text": t, "size": size} for t in texts]
                deck.add(f"{face_name}/{spacing}/{size}/paragraphs", 170, 520, paras, lines,
                         at=(MARGIN + k * 177, MARGIN))
    # The same lines broken inside one paragraph, and wrapped.
    deck.new_slide()
    for k, (face_name, size) in enumerate([("calibri", 12), ("noto-sans-kr", 12), ("calibri", 28), ("noto-sans-kr", 28)]):
        face = FACES[face_name]
        lang = "ko-KR" if face_name != "calibri" else "en-US"
        texts = [f"{PITCH_TEXT[face_name]} {n + 1}" for n in range(PITCH_LINES)]
        deck.add(f"{face_name}/100/{size}/breaks", 170, 520, [para(texts, size, face, lang, breaks=True)],
                 [{"text": t, "size": size} for t in texts], at=(MARGIN + k * 177, MARGIN))
    deck.new_slide()
    for k, (face_name, size, word) in enumerate([("calibri", 12, "Hxg"), ("noto-sans-kr", 12, "한글가"), ("calibri", 28, "Hxg"), ("noto-sans-kr", 28, "한글가")]):
        face = FACES[face_name]
        lang = "ko-KR" if face_name != "calibri" else "en-US"
        text = " ".join([word] * PITCH_LINES)
        w = width_em(word) * size * 1.3
        deck.add(f"{face_name}/100/{size}/wrapped", w, 520, [para(text, size, face, lang)],
                 [{"text": word, "size": size}], at=(MARGIN + k * 177, MARGIN))
    # Boxes moved down by fractions of a point: is the grid the box's or the page's?
    for face_name, size in (("calibri", 12), ("noto-sans-kr", 28)):
        deck.new_slide()
        face = FACES[face_name]
        lang = "ko-KR" if face_name != "calibri" else "en-US"
        for k, dy in enumerate([0.0, 0.1, 0.37, 0.73]):
            texts = [f"{PITCH_TEXT[face_name]} {n + 1}" for n in range(PITCH_LINES)]
            deck.add(f"{face_name}/100/{size}/offset-{dy}", 170, 520,
                     [para(t, size, face, lang) for t in texts], [{"text": t, "size": size} for t in texts],
                     at=(MARGIN + k * 177, MARGIN + dy))
    # Han lines in a run whose Latin face is Calibri and East Asian face Noto Sans CJK KR, alone
    # and after a Calibri line: where a line stands whose letters are all drawn in its East Asian face.
    deck.new_slide()
    mixed = {"latin": "Calibri", "ea": "Noto Sans CJK KR"}
    for size in (12, 18, 24, 28, 36, 48, 60):
        han = [para("文字并排", size, mixed, "zh-CN") for _ in range(6)]
        lines = [{"text": "文字并排", "size": size} for _ in range(6)]
        h = 6 * size * 1.2 + 10
        deck.add(f"han-calibri/100/{size}/alone", 4 * size + 20, h, han, lines)
        deck.add(f"han-calibri/100/{size}/after-calibri", 4 * size + 20, h,
                 [para("Hxg", size, CALIBRI, "en-US")] + han[1:], [{"text": "Hxg", "size": size}] + lines[1:])
    # feature-deck text/scripts: default insets, kern from the list style, Calibri and Noto Sans CJK KR.
    scripts = [("en-US", "Glyphs set side by side"), ("ko-KR", "글자를 나란히 놓습니다"), ("zh-CN", "文字并排排列"),
               ("zh-TW", "文字並排排列"), ("ja-JP", "文字を並べて置きます")]
    font = {"latin": "Calibri", "ea": "Noto Sans CJK KR"}
    columns = [(12, 36.0, 216.0), (18, 261.0, 279.0), (28, 36.0, 375.0)]
    for k, (size, x, w) in enumerate(columns):
        if k != 1:
            deck.new_slide()
        paras = [para(t, size, font, lang) for lang, t in scripts]
        deck.add(f"scripts/{size}", w, 252.0, paras, [{"text": t, "lang": lang, "size": size} for lang, t in scripts],
                 at=(x, 117.0), list_kern=1200, insets=True)
    deck.write(base)


def face_of(family):
    return {"latin": family, "ea": family}


def run_of(latin, ea, text, lang):
    return {"latin": latin, "ea": ea, "text": text, "lang": lang}


def run_xml(run, size):
    face = {"latin": run["latin"], "ea": run["ea"]}
    return f"<a:r>{rpr(size, face, run['lang'])}<a:t>{esc(run['text'])}</a:t></a:r>"


def mixed_para(lines, size, spacing=100, end=None):
    """One paragraph whose `lines` (each a list of runs) are separated by `<a:br/>`; `end`, the
    faces of an `<a:endParaRPr>`, or none."""
    lnspc = f'<a:lnSpc><a:spcPct val="{int(round(spacing * 1000))}"/></a:lnSpc>'
    brk = f"<a:br>{rpr(size, {'latin': lines[0][0]['latin'], 'ea': lines[0][0]['ea']}, lines[0][0]['lang'])}</a:br>"
    body = brk.join("".join(run_xml(r, size) for r in line) for line in lines)
    tail = ""
    if end:
        tail = (f'<a:endParaRPr lang="en-US" altLang="en-US" sz="{int(round(size * 100))}">'
                '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
                f'<a:latin typeface="{end["latin"]}"/><a:ea typeface="{end["ea"]}"/></a:endParaRPr>')
    return f"<a:p><a:pPr>{lnspc}<a:buNone/></a:pPr>{body}{tail}</a:p>"


def line_spec(runs, size, end=None, ends="paragraph"):
    """A drawn line as read.py predicts it: its runs and the faces of the mark that ends it, which is
    the paragraph mark (`end`, else the last run's faces) on a paragraph's last line, the `<a:br>`
    (the first run's faces, as `mixed_para` writes it) on a line it breaks, and nothing on a wrapped
    line."""
    if ends == "paragraph":
        mark = end or {"latin": runs[-1]["latin"], "ea": runs[-1]["ea"]}
    elif ends == "break":
        mark = {"latin": runs[0]["latin"], "ea": runs[0]["ea"]}
    else:
        mark = None
    return {"text": "".join(r["text"] for r in runs), "size": size, "runs": runs, "ends": ends, "mark": mark}


# Two-face runs (Latin face, East Asian face) and the sizes where the candidate rules of README.md
# (`Mixed faces`) put at least one baseline of a stack on different whole points.
MIXED_PAIRS = [
    ("Calibri", "Noto Sans CJK KR", "ko-KR", [10, 12, 14, 18, 19, 20.5, 24, 26, 28, 36, 48, 53, 60, 61.5, 72]),
    ("Arial", "Noto Sans CJK KR", "ko-KR", [10, 11.5, 12, 14, 16.5, 18, 24, 27.5, 28, 36, 48, 60, 70, 72]),
    ("Calibri", "Malgun Gothic", "ko-KR", [10, 12, 14, 18, 18.5, 24, 28, 29.5, 36, 37.5, 48, 60, 72]),
    ("Noto Sans", "Noto Sans CJK KR", "ko-KR", [10, 12, 14, 16, 18, 23.5, 24, 28, 31, 33, 36, 40.5, 48, 55.5, 60, 67, 72]),
    ("Calibri", "Yu Gothic", "ja-JP", [10, 12, 14, 15.5, 17, 18, 24, 28, 33.5, 36, 48, 51.5, 52.5, 60, 72]),
    ("Calibri", "Meiryo", "ja-JP", [10, 12, 14, 18, 24, 28, 36, 43, 48, 48.5, 60, 72]),
    ("Arial", "Meiryo", "ja-JP", [10, 12, 14, 16, 18, 24, 28, 36, 48, 53, 60, 72]),
    ("Calibri", "Microsoft JhengHei", "zh-TW", [12, 23, 24, 48, 49.5]),
]
# Sizes where the rule puts a baseline of a stack within 0.005 pt below a half point: half-point
# sizes for one face, whole sizes and further half sizes for a pair (`Rounding` in README.md).
NEAR_HALF_SINGLE = {"Arial": [14.5, 43.5], "Noto Sans": [58.5], "Noto Sans CJK KR": [41.5],
                    "Malgun Gothic": [44.5, 55.5, 66.5], "Yu Gothic": [24.5, 46.5, 68.5], "Meiryo": [14.5, 39.5, 64.5]}
NEAR_HALF_PAIR = {("Noto Sans", "Noto Sans CJK KR"): [13, 44.5], ("Calibri", "Microsoft JhengHei"): [23, 49.5],
                  ("Calibri", "Malgun Gothic"): [24], ("Calibri", "Meiryo"): [18, 43], ("Arial", "Meiryo"): [16, 53]}
MIXED_FACES = ["Calibri", "Arial", "Noto Sans", "Noto Sans CJK KR", "Malgun Gothic", "Yu Gothic", "Meiryo",
               "Microsoft JhengHei"]
EAST_ASIAN = {"Noto Sans CJK KR": "ko-KR", "Malgun Gothic": "ko-KR", "Yu Gothic": "ja-JP", "Meiryo": "ja-JP",
              "Microsoft JhengHei": "zh-TW"}
MIXED_BASE_SIZES = [10, 12, 14, 18, 24, 28, 36, 48, 60, 72]
MIXED_TEXT = {"ea": "文字", "latin": "Hxg", "mixed": "Hx文字"}


def stack_lines(size, spacing=100):
    """Lines a stack box holds: as many as fit in 440 pt, three to eight."""
    return max(3, min(8, int(440 / (1.2 * size * spacing / 100))))


def mixed_deck(base):
    deck = Deck("mixed")

    def stack(label, size, runs, spacing=100, count=None):
        """A box of one-line paragraphs, each holding `runs` (a list, or a list of lists one a line)."""
        per_line = runs if runs and isinstance(runs[0], list) else [runs] * (count or stack_lines(size, spacing))
        paras = [mixed_para([r], size, spacing) for r in per_line]
        lines = [line_spec(r, size) for r in per_line]
        w = max(width_em("".join(x["text"] for x in line)) for line in per_line) * size * 1.25 + 20
        h = len(per_line) * size * 1.2 * spacing / 100 + size
        deck.add(label, w, h, paras, lines, meta={"spacing": spacing})

    # Every face alone, its own Latin and, for an East Asian face, Han lines.
    for family in MIXED_FACES:
        for kind in ("latin", "ea") if family in EAST_ASIAN else ("latin",):
            lang = EAST_ASIAN.get(family, "en-US")
            for size in MIXED_BASE_SIZES + NEAR_HALF_SINGLE.get(family, []):
                stack(f"single/{family}/{kind}/100/{size}", size, [run_of(family, family, MIXED_TEXT[kind], lang)])
    # Each pair: Han lines, Latin lines and lines holding both, in one run naming both faces.
    for latin, ea, lang, sizes in MIXED_PAIRS:
        for kind in ("ea", "latin", "mixed"):
            for size in sorted(set(sizes) | set(NEAR_HALF_PAIR.get((latin, ea), []))):
                stack(f"pair/{latin}+{ea}/{kind}/100/{size}", size,
                      [run_of(latin, ea, MIXED_TEXT[kind], "en-US" if kind == "latin" else lang)])
        for spacing in (90, 150):
            for size in (12, 24, 48):
                stack(f"pair/{latin}+{ea}/ea/{spacing}/{size}", size, [run_of(latin, ea, MIXED_TEXT["ea"], lang)], spacing=spacing)
    # Hangul in a run whose East Asian face lacks it: PowerPoint draws it from a third face.
    for latin, ea in (("Calibri", "Yu Gothic"), ("Calibri", "Meiryo")):
        for size in (12, 18, 24, 36, 48, 60):
            stack(f"fallback/{latin}+{ea}/hangul/100/{size}", size, [run_of(latin, ea, "한글", "ko-KR")])
    # Which faces join a line, on Calibri + Noto Sans CJK KR.
    cal, noto, lang = "Calibri", "Noto Sans CJK KR", "ko-KR"
    han = run_of(cal, noto, "文字", lang)
    for size in (12, 20.5, 36, 61.5):
        n = stack_lines(size)
        # Latin lines in a ko-KR run.
        stack(f"join/latin-ko/100/{size}", size, [run_of(cal, noto, "Hxg", lang)])
        # The paragraph mark in Noto alone under Han lines in a Calibri + Noto run, and in Calibri
        # under Han lines in a Noto run.
        for label, run, end in (("end-noto", han, face_of(noto)), ("noto-end-calibri", run_of(noto, noto, "文字", lang),
                                                                    {"latin": cal, "ea": noto})):
            paras = [mixed_para([[run]], size, 100, end) for _ in range(n)]
            deck.add(f"join/{label}/100/{size}", 2 * size * 1.25 + 20, n * size * 1.2 + size, paras,
                     [line_spec([run], size, end) for _ in range(n)], meta={"spacing": 100})
        # Han lines broken by <a:br/> and by wrapping inside one paragraph: only the last line holds
        # the paragraph mark.
        deck.add(f"join/breaks/100/{size}", 2 * size * 1.25 + 20, n * size * 1.2 + size,
                 [mixed_para([[han]] * n, size, 100)],
                 [line_spec([han], size, ends="paragraph" if k == n - 1 else "break") for k in range(n)],
                 meta={"spacing": 100})
        deck.add(f"join/wrapped/100/{size}", 2 * size + 0.6 * size, n * size * 1.2 + size,
                 [mixed_para([[run_of(cal, noto, "文字" * n, lang)]], size, 100)],
                 [line_spec([han], size, ends="paragraph" if k == n - 1 else "wrap") for k in range(n)],
                 meta={"spacing": 100})
        # One line of a Calibri run then a Noto run.
        stack(f"join/two-runs/100/{size}", size, [run_of(cal, cal, "Hxg", "en-US"), run_of(noto, noto, "文字", lang)])
        # Lines of one face and of two in turn, at 100 and 150 %.
        alternating = [[run_of(cal, cal, "Hxg", "en-US")], [han], [run_of(noto, noto, "文字", lang)], [han]] * 2
        for spacing in (100, 150):
            stack(f"join/alternating/{spacing}/{size}", size, alternating[:stack_lines(size, spacing)], spacing=spacing)
    # `Hxg` in a Calibri run beside a Microsoft JhengHei run, the case
    # crates/typecore-text/src/text_block/mixed_line_tests.rs pins at 12, 24 and 48 pt.
    jhenghei = "Microsoft JhengHei"
    for size in (12, 24, 48):
        stack(f"join/two-runs-jhenghei/100/{size}", size,
              [run_of(cal, cal, "Hxg", "en-US"), run_of(jhenghei, jhenghei, "文字", "zh-TW")])
    deck.write(base)


# A break in another face: each face's text and language. The East Asian faces draw their own
# letters (Hangul in Malgun Gothic, Han in the others) with `x` and `y` in the same run.
BREAK_TEXT = {"Arial": ("Hx", "Hy", "en-US"), "Malgun Gothic": ("한x", "한y", "ko-KR"),
              "Yu Gothic": ("文x", "文y", "ja-JP"), "Microsoft YaHei": ("文x", "文y", "zh-CN"),
              "Microsoft JhengHei": ("文x", "文y", "zh-TW")}
BREAK_EAST_ASIAN = ["Malgun Gothic", "Yu Gothic", "Microsoft YaHei", "Microsoft JhengHei"]
BREAK_PAIRS = ([("Arial", ea) for ea in BREAK_EAST_ASIAN] + [(ea, "Arial") for ea in BREAK_EAST_ASIAN]
               + [(face, face) for face in BREAK_TEXT])


def breaks_deck(base):
    """Boxes of three lines in face `text`, one of them ended by an `<a:br>` whose run names `brk`:
    `first`, a paragraph `Tx <a:br/> Ty` then a paragraph `Tx`; `later`, a paragraph `Tx` then
    `Tx <a:br/> Ty`."""
    deck = Deck("breaks")
    for spacing in (80, 100, 150):
        for variant in ("first", "later"):
            for text, brk in BREAK_PAIRS:
                for size in (12, 20, 32, 54):
                    a, b, lang = BREAK_TEXT[text]
                    face, brk_face = face_of(text), face_of(brk)
                    ta, tb = run_of(text, text, a, lang), run_of(text, text, b, lang)
                    lnspc = f'<a:lnSpc><a:spcPct val="{int(spacing * 1000)}"/></a:lnSpc>'
                    ppr = f"<a:pPr>{lnspc}<a:buNone/></a:pPr>"
                    broken = (f"<a:p>{ppr}{run_xml(ta, size)}<a:br>{rpr(size, brk_face, BREAK_TEXT[brk][2])}</a:br>"
                              f"{run_xml(tb, size)}</a:p>")
                    single = f"<a:p>{ppr}{run_xml(ta, size)}</a:p>"
                    brk_spec = line_spec([ta], size, ends="break")
                    brk_spec["mark"] = brk_face
                    if variant == "first":
                        paras = [broken, single]
                        lines = [brk_spec, line_spec([tb], size), line_spec([ta], size)]
                    else:
                        paras = [single, broken]
                        lines = [line_spec([ta], size), brk_spec, line_spec([tb], size)]
                    deck.add(f"break/{variant}/{text}+{brk}/{spacing}/{size}", 2 * size * 1.25 + 20,
                             3 * size * 1.2 * spacing / 100 + size, paras, lines,
                             meta={"spacing": spacing, "text_face": text, "break_face": brk})
    deck.write(base)


# The faces' shares of a single line above the baseline as readings.json records them (`faces`),
# and the rule of README.md (`Mixed faces`) for a line of several.
FACE_METRICS = json.load(open(os.path.join(HERE, "readings.json")))["faces"]


def face_share(family):
    m = FACE_METRICS[family]
    a, d, _ = m["typo" if m["use_typo_metrics"] else "win"]
    return 1.2 * a / (a + d)


def line_share(families):
    above = max(face_share(f) for f in families)
    below = max(1.2 - face_share(f) for f in families)
    return 1.2 * above / (above + below)


# Face sets of the rounding deck: a run (Latin face, East Asian face, text, language) and the faces
# its lines take their share from (drawn, and the paragraph mark's Latin face).
ROUNDING_SETS = {
    "Malgun Gothic": (run_of("Malgun Gothic", "Malgun Gothic", "文字", "ko-KR"), ["Malgun Gothic"]),
    "Meiryo": (run_of("Meiryo", "Meiryo", "文字", "ja-JP"), ["Meiryo"]),
    "Arial": (run_of("Arial", "Arial", "Hxg", "en-US"), ["Arial"]),
    "Calibri": (run_of("Calibri", "Calibri", "Hxg", "en-US"), ["Calibri"]),
    "Calibri+Noto Sans CJK KR": (run_of("Calibri", "Noto Sans CJK KR", "文字", "ko-KR"), ["Calibri", "Noto Sans CJK KR"]),
    "Arial+Noto Sans CJK KR": (run_of("Arial", "Noto Sans CJK KR", "文字", "ko-KR"), ["Arial", "Noto Sans CJK KR"]),
    "Calibri+Yu Gothic": (run_of("Calibri", "Yu Gothic", "文字", "ja-JP"), ["Calibri", "Yu Gothic"]),
    "Calibri+Malgun Gothic": (run_of("Calibri", "Malgun Gothic", "文字", "ko-KR"), ["Calibri", "Malgun Gothic"]),
    "Calibri+Microsoft JhengHei": (run_of("Calibri", "Microsoft JhengHei", "文字", "zh-TW"), ["Calibri", "Microsoft JhengHei"]),
    "Yu Gothic": (run_of("Yu Gothic", "Yu Gothic", "文字", "ja-JP"), ["Yu Gothic"]),
}
SWEEP_SETS = ["Malgun Gothic", "Meiryo", "Arial", "Calibri", "Calibri+Noto Sans CJK KR"]
SWEEP_LINES = 3
# Sizes already read where a baseline lies within 0.005 pt below a half point (`Rounding near a
# half` in README.md), as deep stacks.
DEEP = [("Calibri+Noto Sans CJK KR", 20.5), ("Arial", 14.5), ("Arial+Noto Sans CJK KR", 27.5),
        ("Arial+Noto Sans CJK KR", 16.5), ("Calibri+Yu Gothic", 15.5), ("Calibri+Malgun Gothic", 18.5),
        ("Yu Gothic", 24.5)]
# Boxes whose line `k` PowerPoint drew on n + 1 from an offset just below n + 0.5, at spacings from
# 100 % down in steps of 0.001 %: each step moves the line up by (k + 1) times the step's share of the pitch.
PCT_SWEEP = [("Calibri+Noto Sans CJK KR", 61.5, 3), ("Malgun Gothic", 55.5, 2), ("Calibri", 36, 5),
             ("Calibri+Noto Sans CJK KR", 12, 4), ("Calibri+Microsoft JhengHei", 49.5, 3), ("Calibri+Yu Gothic", 51.5, 2)]
PCT_STEPS = 51


def rounding_deck(base):
    """Where PowerPoint puts a baseline whose offset lies near a half point: one-line paragraphs at
    every size from 10 to 72 pt in hundredths whose rule offset falls in [n + 0.490, n + 0.502] on
    one of its three lines (`sweep`, `rounding.pptx`), deep stacks at half-point sizes (`deep`,
    `rounding-deep.pptx`), boxes at line spacings just under 100 % (`pct`) and stacks at spacings
    from 95 to 101 % (`spacing`, both `rounding-pct.pptx`)."""
    deck = Deck("rounding")

    def stack(label, name, size, count, spacing=100):
        run, _ = ROUNDING_SETS[name]
        paras = [mixed_para([[run]], size, spacing) for _ in range(count)]
        lines = [line_spec([run], size) for _ in range(count)]
        w = width_em(run["text"]) * size * 1.25 + 20
        h = count * size * 1.2 * spacing / 100 + size
        deck.add(label, w, h, paras, lines, meta={"spacing": spacing, "set": name})

    for name in SWEEP_SETS:
        share = line_share(ROUNDING_SETS[name][1])
        if deck.slides[-1]:
            deck.new_slide()
        for sz in range(1000, 7201):
            size = sz / 100
            offsets = [size * share + k * 1.2 * size for k in range(SWEEP_LINES)]
            if any(0.490 <= o % 1 <= 0.502 for o in offsets):
                stack(f"sweep/{name}/{sz}", name, size, SWEEP_LINES)
    deck.write(base)
    deck = Deck("rounding-deep")
    for name, size in DEEP:
        if deck.slides[-1]:
            deck.new_slide()
        stack(f"deep/{name}/{size}", name, size, int(500 / (1.2 * size)))
    deck.write(base)
    deck = Deck("rounding-pct")
    for name, size, count in PCT_SWEEP:
        if deck.slides[-1]:
            deck.new_slide()
        for step in range(PCT_STEPS):
            spacing = (100000 - step) / 1000
            stack(f"pct/{name}/{size}/{spacing:.3f}", name, size, count, spacing)
    # Fifteen Calibri lines at spacings from 95 to 101 % in steps of 0.05 %: the unit PowerPoint
    # holds a line spacing in.
    deck.new_slide()
    for step in range(121):
        spacing = (95000 + 50 * step) / 1000
        stack(f"spacing/Calibri/24/{spacing:.3f}", "Calibri", 24, 15, spacing)
    deck.write(base)


os.makedirs(OUT, exist_ok=True)
base = unkerned_base()
kerning_deck(base)
kerning_faces_deck(base)
pitch_deck(base)
mixed_deck(base)
breaks_deck(base)
rounding_deck(base)
os.remove(base)
json.dump(BOXES, open(os.path.join(OUT, "boxes.json"), "w"), ensure_ascii=False, indent=1)
for name in ("kerning", "kerning-faces", "pitch", "mixed", "breaks", "rounding", "rounding-deep", "rounding-pct"):
    with zipfile.ZipFile(os.path.join(OUT, name + ".pptx")) as z:
        stray = [n for n in z.namelist() if n.endswith(".xml") and not n.startswith("ppt/slides/") and b' kern="' in z.read(n)]
        assert not stray, stray
    print(name, max(b["slide"] for b in BOXES[name]), "slides,", len(BOXES[name]), "boxes")
