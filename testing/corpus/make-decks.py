#!/usr/bin/env python3
"""Write the corpus decks for the script families the upstream corpora lack.

The four upstream corpora are almost entirely Latin: of 593 readable
decks they carry three Japanese, one Simplified Chinese, one Hebrew and
no Korean, Traditional Chinese, Cyrillic, Greek, Arabic, Devanagari,
Thai or Vietnamese at all. A corpus that claims to measure "a complete
PPTX viewer" has to carry the scripts the viewer claims to draw, so the
ones nobody publishes are written here.

The text is short excerpts from Wikipedia, which is CC BY-SA 4.0. Each
excerpt's article and licence are recorded in ``sources.json`` under the
``generated`` entry and in ``NOTICE``, and each deck names its article
on its own last slide so a reader of the deck sees the attribution too.

The OOXML is written out rather than produced by an editor, for the
reason ``create-fixtures.py`` gives: a deck saved from an editor carries
whatever that editor chose to write, and what is under test here is the
text, the language tag and the run properties this file names.

Run from anywhere; paths resolve against this file. Output is
deterministic (fixed zip timestamps, entries in source order), so
re-running without a change to this script leaves every deck
byte-identical.

    python3 testing/corpus/make-decks.py
"""

from __future__ import annotations

import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DECKS = ROOT / "decks" / "generated"
FIXED_TIME = (2020, 1, 1, 0, 0, 0)

EMU_PER_PX = 9525
SLIDE_W, SLIDE_H = 12192000, 6858000


def emu(px: float) -> int:
    return round(px * EMU_PER_PX)


# Each entry: the deck's stem, the language tag its runs carry, the
# typeface PowerPoint would pick for that script, whether it reads right
# to left, the Wikipedia article the text is from, and the lines.
FAMILIES = [
    {
        "stem": "korean",
        "lang": "ko-KR",
        "typeface": "Malgun Gothic",
        "rtl": False,
        "article": "https://ko.wikipedia.org/wiki/한글",
        "title": "한글",
        "lines": [
            "한글은 조선의 제4대 임금 세종이 창제하여 1446년에 반포한 문자이다.",
            "창제 당시에는 훈민정음이라 하였으며, 스물여덟 자로 이루어져 있었다.",
            "닿소리와 홀소리를 모아 한 글자를 이루는 모아쓰기를 한다.",
        ],
    },
    {
        "stem": "japanese",
        "lang": "ja-JP",
        "typeface": "Yu Gothic",
        "rtl": False,
        "article": "https://ja.wikipedia.org/wiki/仮名_(文字)",
        "title": "仮名",
        "lines": [
            "仮名は、日本語を表記するために漢字をもとにして作られた文字である。",
            "平仮名と片仮名の二種類があり、どちらも音節を表す音節文字にあたる。",
            "現代の日本語は、漢字と仮名を交ぜて書くのが普通である。",
        ],
    },
    {
        "stem": "simplified-chinese",
        "lang": "zh-CN",
        "typeface": "Microsoft YaHei",
        "rtl": False,
        "article": "https://zh.wikipedia.org/wiki/简化字",
        "title": "简化字",
        "lines": [
            "简化字是中华人民共和国在二十世纪五十年代整理并推行的汉字书写形式。",
            "这个方案减少了笔画，也合并了一部分意义相近的字。",
            "今天中国大陆、新加坡和马来西亚的中文出版物大多使用简化字。",
        ],
    },
    {
        "stem": "traditional-chinese",
        "lang": "zh-TW",
        "typeface": "Microsoft JhengHei",
        "rtl": False,
        "article": "https://zh.wikipedia.org/wiki/正體字",
        "title": "正體字",
        "lines": [
            "正體字是指未經簡化的漢字書寫形式，臺灣、香港與澳門通行這種寫法。",
            "這些字形大致承襲自楷書，歷經長時間的使用而逐漸固定下來。",
            "同一個詞在兩種字形下的筆畫數往往相差不少。",
        ],
    },
    {
        "stem": "cyrillic",
        "lang": "ru-RU",
        "typeface": "Calibri",
        "rtl": False,
        "article": "https://ru.wikipedia.org/wiki/Кириллица",
        "title": "Кириллица",
        "lines": [
            "Кириллица - это письменность, которой пользуются в нескольких славянских языках.",
            "Её создание связывают с учениками Кирилла и Мефодия в конце девятого века.",
            "Сегодня на кириллице пишут в России, Болгарии, Сербии и ряде других стран.",
        ],
    },
    {
        "stem": "greek",
        "lang": "el-GR",
        "typeface": "Calibri",
        "rtl": False,
        "article": "https://el.wikipedia.org/wiki/Ελληνικό_αλφάβητο",
        "title": "Ελληνικό αλφάβητο",
        "lines": [
            "Το ελληνικό αλφάβητο χρησιμοποιείται για τη γραφή της ελληνικής γλώσσας.",
            "Αποτελείται από είκοσι τέσσερα γράμματα, καθένα με πεζή και κεφαλαία μορφή.",
            "Από αυτό προέρχονται το λατινικό και το κυριλλικό αλφάβητο.",
        ],
    },
    {
        "stem": "arabic",
        "lang": "ar-SA",
        "typeface": "Arial",
        "rtl": True,
        "article": "https://ar.wikipedia.org/wiki/أبجدية_عربية",
        "title": "الأبجدية العربية",
        "lines": [
            "الأبجدية العربية هي النظام الذي تكتب به اللغة العربية وعدد من اللغات الأخرى.",
            "تكتب من اليمين إلى اليسار، وتتصل حروفها ببعضها في الكلمة الواحدة.",
            "يتغير شكل الحرف تبعا لموضعه في أول الكلمة أو وسطها أو آخرها.",
        ],
    },
    {
        "stem": "hebrew",
        "lang": "he-IL",
        "typeface": "Arial",
        "rtl": True,
        "article": "https://he.wikipedia.org/wiki/האלפבית_העברי",
        "title": "האלפבית העברי",
        "lines": [
            "האלפבית העברי הוא מערכת הכתב שבה נכתבת השפה העברית.",
            "הוא מונה עשרים ושתיים אותיות ונכתב מימין לשמאל.",
            "חמש אותיות מקבלות צורה אחרת כשהן באות בסוף מילה.",
        ],
    },
    {
        "stem": "devanagari",
        "lang": "hi-IN",
        "typeface": "Nirmala UI",
        "rtl": False,
        "article": "https://hi.wikipedia.org/wiki/देवनागरी",
        "title": "देवनागरी",
        "lines": [
            "देवनागरी एक लिपि है जिसमें हिन्दी, मराठी और नेपाली जैसी भाषाएँ लिखी जाती हैं।",
            "इसमें अक्षरों के ऊपर एक क्षैतिज रेखा खींची जाती है जिसे शिरोरेखा कहते हैं।",
            "संस्कृत के अधिकांश ग्रंथ आज इसी लिपि में छपते हैं।",
        ],
    },
    {
        "stem": "thai",
        "lang": "th-TH",
        "typeface": "Leelawadee UI",
        "rtl": False,
        "article": "https://th.wikipedia.org/wiki/อักษรไทย",
        "title": "อักษรไทย",
        "lines": [
            "อักษรไทยเป็นระบบการเขียนที่ใช้บันทึกภาษาไทย",
            "พยัญชนะมีสี่สิบสี่รูป และมีรูปสระกับวรรณยุกต์ประกอบอยู่รอบตัวอักษร",
            "การเขียนภาษาไทยไม่เว้นวรรคระหว่างคำ แต่เว้นวรรคระหว่างประโยค",
        ],
    },
    {
        "stem": "vietnamese",
        "lang": "vi-VN",
        "typeface": "Calibri",
        "rtl": False,
        "article": "https://vi.wikipedia.org/wiki/Chữ_Quốc_ngữ",
        "title": "Chữ Quốc ngữ",
        "lines": [
            "Chữ Quốc ngữ là hệ chữ viết dùng chữ cái Latinh để ghi tiếng Việt.",
            "Hệ chữ này dùng nhiều dấu phụ để ghi thanh điệu và một số nguyên âm riêng.",
            "Ngày nay đây là hệ chữ viết chính thức của Việt Nam.",
        ],
    },
    {
        "stem": "latin",
        "lang": "en-GB",
        "typeface": "Calibri",
        "rtl": False,
        "article": "https://en.wikipedia.org/wiki/Latin_script",
        "title": "Latin script",
        "lines": [
            "The Latin script is the writing system used by most of the languages of Europe.",
            "It grew out of the Greek alphabet by way of the Etruscans, and reached its "
            "classical form in Rome.",
            "Letters were added over the centuries as it was adapted to one language after "
            "another.",
        ],
    },
]

# Three decks per family, so the corpus meets its floor without three
# separate bodies of text: one of running text, one of a bulleted list,
# and one of a two-column table.
SHAPES = ("paragraphs", "bullets", "table")


def escape(text: str) -> str:
    return (
        text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    )


def run(text: str, family: dict, *, size: int = 1800, bold: bool = False) -> str:
    """One `<a:r>` carrying the language tag and the typeface."""
    b = ' b="1"' if bold else ""
    face = family["typeface"]
    return (
        f'<a:r><a:rPr lang="{family["lang"]}" sz="{size}"{b} dirty="0">'
        f'<a:latin typeface="{face}"/><a:ea typeface="{face}"/><a:cs typeface="{face}"/>'
        f"</a:rPr><a:t>{escape(text)}</a:t></a:r>"
    )


def bare_run(text: str, family: dict) -> str:
    """One `<a:r>` stating its language and nothing else, which is what
    PowerPoint writes for a run the author never formatted. Its size and
    its typeface come from the shape's placeholder style, the master's
    `<p:txStyles>` and the presentation's `<p:defaultTextStyle>`, in
    that order, and from the theme's fonts through them. `altLang` is
    the other language PowerPoint records beside the run's own, as the
    real deck the styles were copied from writes it."""
    lang = family["lang"]
    alt = "" if lang.startswith("en") else ' altLang="en-US"'
    return f'<a:r><a:rPr lang="{lang}"{alt}/><a:t>{escape(text)}</a:t></a:r>'


def bare_paragraph(text: str, family: dict) -> str:
    rtl = ' rtl="1" algn="r"' if family["rtl"] else ""
    return f"<a:p><a:pPr{rtl}/>{bare_run(text, family)}</a:p>"


def placeholder(
    shape_id: int, name: str, ph: str, x: int, y: int, w: int, h: int, body: str
) -> str:
    """A shape that is a placeholder of type `ph`, so its text inherits
    the master's title or body style rather than the other style."""
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{shape_id}" name="{name}"/>'
        f"<p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr>{ph}</p:nvPr></p:nvSpPr>"
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square"><a:normAutofit/></a:bodyPr><a:lstStyle/>{body}'
        "</p:txBody></p:sp>"
    )


def inherit_master(family: dict) -> str:
    """The shared master with one shape of its own: a running header
    whose run states no size and no typeface, so the master draws it on
    every slide from its own `<p:txStyles>` and the theme."""
    header = text_box(
        2,
        "Running header",
        emu(64),
        emu(8),
        SLIDE_W - 2 * emu(64),
        emu(32),
        bare_paragraph(family["title"], family),
    )
    return SLIDE_MASTER.replace("<p:grpSpPr/></p:spTree>", f"<p:grpSpPr/>{header}</p:spTree>", 1)


def inherit_slide(family: dict) -> str:
    """A title placeholder and a body placeholder, every run stating its
    language and nothing else. The title takes the master's title style
    and the body its body style; neither names a size or a face."""
    title = placeholder(
        2,
        "Title",
        '<p:ph type="title"/>',
        emu(64),
        emu(48),
        SLIDE_W - 2 * emu(64),
        emu(80),
        bare_paragraph(family["title"], family),
    )
    body = "".join(bare_paragraph(line, family) for line in family["lines"])
    content = placeholder(
        3,
        "Body",
        '<p:ph type="body" idx="1"/>',
        emu(64),
        emu(150),
        SLIDE_W - 2 * emu(64),
        emu(300),
        body,
    )
    return slide_xml(title + content)


def paragraph(text: str, family: dict, *, bullet: bool = False, size: int = 1800) -> str:
    rtl = ' rtl="1" algn="r"' if family["rtl"] else ""
    bu = "" if bullet else "<a:buNone/>"
    return f"<a:p><a:pPr{rtl}>{bu}</a:pPr>{run(text, family, size=size)}</a:p>"


def text_box(shape_id: int, name: str, x: int, y: int, w: int, h: int, body: str) -> str:
    return (
        f"<p:sp><p:nvSpPr><p:cNvPr id=\"{shape_id}\" name=\"{name}\"/>"
        "<p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>"
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square"><a:normAutofit/></a:bodyPr><a:lstStyle/>{body}'
        "</p:txBody></p:sp>"
    )


def table(shape_id: int, x: int, y: int, w: int, h: int, family: dict) -> str:
    """A two-column table: the line, and how many characters it has."""
    col = w // 2
    rows = ""
    for line in family["lines"]:
        cells = (
            f'<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{paragraph(line, family, size=1200)}'
            "</a:txBody><a:tcPr/></a:tc>"
            f'<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>'
            f'{paragraph(str(len(line)), family, size=1200)}</a:txBody><a:tcPr/></a:tc>'
        )
        rows += f'<a:tr h="370840">{cells}</a:tr>'
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{shape_id}" name="Table"/>'
        "<p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"
        f'<p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></p:xfrm>'
        '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">'
        f'<a:tbl><a:tblPr firstRow="1"/><a:tblGrid><a:gridCol w="{col}"/><a:gridCol w="{col}"/>'
        f"</a:tblGrid>{rows}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"
    )


def slide_xml(body: str) -> str:
    return (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
        '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">'
        "<p:cSld><p:spTree>"
        '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        '<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/>'
        '<a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>'
        f"{body}</p:spTree></p:cSld>"
        "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


def content_slide(family: dict, shape: str) -> str:
    title = text_box(
        2,
        "Title",
        emu(64),
        emu(48),
        SLIDE_W - 2 * emu(64),
        emu(80),
        paragraph(family["title"], family, size=3200),
    )
    x, y = emu(64), emu(150)
    w, h = SLIDE_W - 2 * emu(64), emu(300)
    if shape == "paragraphs":
        body = "".join(paragraph(line, family) for line in family["lines"])
        content = text_box(3, "Body", x, y, w, h, body)
    elif shape == "bullets":
        body = "".join(paragraph(line, family, bullet=True) for line in family["lines"])
        content = text_box(3, "Bullets", x, y, w, h, body)
    else:
        content = table(3, x, y, w, h, family)
    return slide_xml(title + content)


def list_slide(family: dict) -> str:
    """A title text box and a body **placeholder** holding the family's
    lines as list items: the placeholder takes the master's body style,
    whose first level carries a `•` bullet in a hanging indent, so this
    is the one slide where the family's paragraphs are bulleted. The
    `bullets` shape writes a text box, which inherits the other style
    and no bullet, and so draws none."""
    title = text_box(
        2,
        "Title",
        emu(64),
        emu(48),
        SLIDE_W - 2 * emu(64),
        emu(80),
        paragraph(family["title"], family, size=3200),
    )
    body = "".join(paragraph(line, family, bullet=True) for line in family["lines"])
    content = placeholder(
        3,
        "List",
        '<p:ph type="body" idx="1"/>',
        emu(64),
        emu(150),
        SLIDE_W - 2 * emu(64),
        emu(300),
        body,
    )
    return slide_xml(title + content)


# The `<a:bodyPr @vert>` values a box can stand its text in: `eaVert`
# stands each East Asian character upright in a column read top to
# bottom, `vert` and `vert270` turn the whole box a quarter turn either
# way, and `wordArtVert` and `mongolianVert` are the two the renderer
# draws as `vert` does.
VERTICAL = ("eaVert", "vert", "vert270", "wordArtVert", "mongolianVert")


def vertical_box(shape_id: int, name: str, x: int, y: int, w: int, h: int, vert: str, body: str) -> str:
    """A text box standing its text up as `vert` says, with no autofit,
    so the column is the text's own height."""
    return (
        f"<p:sp><p:nvSpPr><p:cNvPr id=\"{shape_id}\" name=\"{name}\"/>"
        "<p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>"
        f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        f'<p:txBody><a:bodyPr vert="{vert}" wrap="square"/><a:lstStyle/>{body}'
        "</p:txBody></p:sp>"
    )


def vertical_slide(vert: str) -> str:
    """One box per CJK family, each in that family's typeface, all
    standing their text as `vert` says: four columns across the slide,
    the family's title and its first line in each."""
    families = [f for f in FAMILIES if f["stem"] in CJK_STEMS]
    gap = emu(32)
    w = (SLIDE_W - gap * (len(families) + 1)) // len(families)
    shapes = ""
    for i, family in enumerate(families):
        body = paragraph(family["title"], family, size=2400) + paragraph(
            family["lines"][0], family
        )
        shapes += vertical_box(
            2 + i,
            f"{vert} {family['stem']}",
            gap + i * (w + gap),
            emu(48),
            w,
            SLIDE_H - 2 * emu(48),
            vert,
            body,
        )
    return slide_xml(shapes)


CJK_STEMS = ("korean", "japanese", "simplified-chinese", "traditional-chinese")

# The paragraphs of the wrap decks, one list per CJK family: text that
# wraps several times in a 300 px box and carries the punctuation the
# kinsoku tables act on, placed where a greedy break lands on it. The
# box's line holds ten Han or kana (24 px each at 18 pt) or eleven
# Hangul (22 px), so a `。` as the eleventh character of a Han or kana
# line is the first that does not fit and a `「` as the tenth is the
# last that does; the Korean lines put them at the twelfth and the
# eleventh. Korean wraps between words, so its first paragraph is one
# unbroken run of syllables, where a line breaks between characters as
# the other scripts' do.
WRAP_LINES = {
    "korean": [
        "가나다라마바사아자차。카타파하「거너더러」머버서어저처커터퍼허.",
        "한글은 세종이 만든 글자다. 스물여덟 자로 「훈민정음」이라 하였다.",
        "닿소리와 홀소리를 모아 한 글자를 이루는 모아쓰기를 한다.",
    ],
    "japanese": [
        "仮名は漢字をもとにし。た文字である「平仮名」と「片仮名」がある。",
        "現代の日本語は漢字と仮名を交ぜて書くのが普通である。",
        "どちらも音節を表す音節文字にあたる、と説明される。",
    ],
    "simplified-chinese": [
        "简化字是整理并推行的。汉字书写形式「减少笔画」也合并了字。",
        "今天中国大陆新加坡和马来西亚的出版物大多使用简化字。",
        "这个方案减少了笔画，也合并了一部分意义相近的字。",
    ],
    "traditional-chinese": [
        "正體字是未經簡化的漢。字書寫形式「臺灣香港」與澳門通行。",
        "這些字形大致承襲自楷書，歷經長時間的使用而固定下來。",
        "同一個詞在兩種字形下的筆畫數往往相差不少。",
    ],
}


def wrap_slide(family: dict) -> str:
    """A title text box and a narrow body placeholder whose paragraphs
    wrap several times: the witness for where a line breaks under the
    kinsoku tables in horizontal text."""
    title = text_box(
        2,
        "Title",
        emu(64),
        emu(48),
        SLIDE_W - 2 * emu(64),
        emu(80),
        paragraph(family["title"], family, size=3200),
    )
    body = "".join(paragraph(line, family) for line in WRAP_LINES[family["stem"]])
    content = placeholder(
        3,
        "Wrap",
        '<p:ph type="body" idx="1"/>',
        emu(64),
        emu(150),
        emu(300),
        emu(520),
        body,
    )
    return slide_xml(title + content)


# The locale deck: a chart whose labels carry a number format and a
# datetime field, each under two languages, ko-KR and de-DE. PowerPoint
# prints a `datetime1` field's stored text in the run's language when
# it writes the deck (a Korean PowerPoint writes `2026-09-20`, a German
# one `20.09.2026`), and draws the separators of `#,##0.00` in the
# application's own locale, not the deck's. The stored texts here are
# what those PowerPoints would have written for the day the baselines
# were drawn, so a renderer that re-formats the day in the field's
# language draws the same string.
LOCALE_DATE = {"ko-KR": "2026-09-20", "de-DE": "20.09.2026"}
LOCALE_VALUES = (1234.5, 2345.75, 3456.125)


def locale_chart(lang: str, title: str) -> str:
    """A three-bar chart whose data labels and value axis carry
    `#,##0.00` and `#,##0`, its text in `lang`."""
    pts = "".join(
        f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(LOCALE_VALUES)
    )
    cats = "".join(f'<c:pt idx="{i}"><c:v>{c}</c:v></c:pt>' for i, c in enumerate("ABC"))
    txpr = (
        f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1400"/></a:pPr>'
        f'<a:endParaRPr lang="{lang}"/></a:p></c:txPr>'
    )
    return (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
        '<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
        'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
        f'<c:lang val="{lang}"/><c:chart>'
        f'<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="{lang}" sz="1600"/>'
        f"<a:t>{escape(title)}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val=\"0\"/></c:title>"
        '<c:autoTitleDeleted val="0"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/>'
        '<c:grouping val="clustered"/><c:varyColors val="0"/>'
        '<c:ser><c:idx val="0"/><c:order val="0"/>'
        '<c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr>'
        f'<c:cat><c:strRef><c:f>Sheet1!$A$2:$A$4</c:f><c:strCache><c:ptCount val="3"/>{cats}'
        "</c:strCache></c:strRef></c:cat>"
        f'<c:val><c:numRef><c:f>Sheet1!$B$2:$B$4</c:f><c:numCache><c:formatCode>General</c:formatCode>'
        f'<c:ptCount val="3"/>{pts}</c:numCache></c:numRef></c:val></c:ser>'
        f'<c:dLbls><c:numFmt formatCode="#,##0.00" sourceLinked="0"/>{txpr}'
        '<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/>'
        '<c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>'
        '<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>'
        '<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling>'
        f'<c:delete val="0"/><c:axPos val="b"/>{txpr}<c:crossAx val="2"/><c:auto val="1"/>'
        '<c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx>'
        '<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling>'
        '<c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/>'
        f'<c:numFmt formatCode="#,##0" sourceLinked="0"/>{txpr}<c:crossAx val="1"/></c:valAx>'
        '</c:plotArea><c:plotVisOnly val="1"/></c:chart>'
        '<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>'
    )


def chart_frame(shape_id: int, name: str, rid: str, x: int, y: int, w: int, h: int) -> str:
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{shape_id}" name="{name}"/>'
        "<p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"
        f'<p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></p:xfrm>'
        '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
        '<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
        f'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="{rid}"/>'
        "</a:graphicData></a:graphic></p:graphicFrame>"
    )


def datetime_paragraph(lang: str) -> str:
    """`<label>: <datetime1 field>` in `lang`, the field's stored text
    the short date that language's PowerPoint writes."""
    return (
        f'<a:p><a:pPr><a:buNone/></a:pPr><a:r><a:rPr lang="{lang}" sz="2000" dirty="0">'
        '<a:latin typeface="Calibri"/></a:rPr>'
        f"<a:t>{lang}: </a:t></a:r>"
        f'<a:fld id="{{0F8D2C0A-0000-4000-8000-00000000{"0001" if lang == "ko-KR" else "0002"}}}" type="datetime1">'
        f'<a:rPr lang="{lang}" sz="2000" dirty="0"><a:latin typeface="Calibri"/></a:rPr>'
        f"<a:t>{LOCALE_DATE[lang]}</a:t></a:fld></a:p>"
    )


def locale_slide() -> str:
    """Two charts side by side, ko-KR and de-DE, and under them two
    text boxes each holding a datetime field in one of the languages."""
    en = {"lang": "en-US", "typeface": "Calibri", "rtl": False}
    title = text_box(
        2, "Title", emu(64), emu(48), SLIDE_W - 2 * emu(64), emu(80),
        paragraph("Locale formats", en, size=3200),
    )
    half = (SLIDE_W - 3 * emu(64)) // 2
    left = chart_frame(3, "Chart ko-KR", "rId2", emu(64), emu(150), half, emu(360))
    right = chart_frame(4, "Chart de-DE", "rId3", emu(64) * 2 + half, emu(150), half, emu(360))
    dates_ko = text_box(5, "Date ko-KR", emu(64), emu(530), half, emu(60), datetime_paragraph("ko-KR"))
    dates_de = text_box(
        6, "Date de-DE", emu(64) * 2 + half, emu(530), half, emu(60), datetime_paragraph("de-DE")
    )
    return slide_xml(title + left + right + dates_ko + dates_de)


def attribution_slide(family: dict) -> str:
    """The last slide names the article and the licence, so a reader of
    the deck sees the attribution the text is used under."""
    note = {
        "stem": family["stem"],
        "lang": "en-GB",
        "typeface": "Calibri",
        "rtl": False,
    }
    lines = [
        f"Text adapted from {family['article']}",
        "Wikipedia, CC BY-SA 4.0 - https://creativecommons.org/licenses/by-sa/4.0/",
        "Deck generated by testing/corpus/make-decks.py for the TypeSlides corpus.",
    ]
    body = "".join(paragraph(line, note, size=1200) for line in lines)
    return slide_xml(
        text_box(2, "Attribution", emu(64), emu(360), SLIDE_W - 2 * emu(64), emu(120), body)
    )


CONTENT_TYPES = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
    '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
    '<Default Extension="xml" ContentType="application/xml"/>'
    '<Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>'
    '<Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>'
    '<Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>'
    '<Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>'
    "{slides}</Types>"
)

ROOT_RELS = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
    '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>'
    "</Relationships>"
)

# The `<a:font script="…">` entries of a theme, copied verbatim from
# `decks/open-xml-sdk/AllSlidesConverterSC.pptx`, which PowerPoint wrote.
# Every deck PowerPoint writes carries all 29 of them, and a generated
# deck that carries none sends its runs past the one substitution step
# that comes out of the deck rather than off the machine. A corpus whose
# decks are built differently from real ones measures itself, so these
# are taken from a real file rather than invented.
SCRIPT_FONTS = (
    '<a:font script="Jpan" typeface="ＭＳ Ｐゴシック"/><a:font script="Hang" typeface="맑은 고딕"/>'
    '<a:font script="Hans" typeface="宋体"/><a:font script="Hant" typeface="新細明體"/>'
    '<a:font script="Arab" typeface="Times New Roman"/>'
    '<a:font script="Hebr" typeface="Times New Roman"/>'
    '<a:font script="Thai" typeface="Angsana New"/>'
    '<a:font script="Ethi" typeface="Nyala"/><a:font script="Beng" typeface="Vrinda"/>'
    '<a:font script="Gujr" typeface="Shruti"/>'
    '<a:font script="Khmr" typeface="MoolBoran"/><a:font script="Knda" typeface="Tunga"/>'
    '<a:font script="Guru" typeface="Raavi"/><a:font script="Cans" typeface="Euphemia"/>'
    '<a:font script="Cher" typeface="Plantagenet Cherokee"/>'
    '<a:font script="Yiii" typeface="Microsoft Yi Baiti"/>'
    '<a:font script="Tibt" typeface="Microsoft Himalaya"/>'
    '<a:font script="Thaa" typeface="MV Boli"/><a:font script="Deva" typeface="Mangal"/>'
    '<a:font script="Telu" typeface="Gautami"/><a:font script="Taml" typeface="Latha"/>'
    '<a:font script="Syrc" typeface="Estrangelo Edessa"/>'
    '<a:font script="Orya" typeface="Kalinga"/><a:font script="Mlym" typeface="Kartika"/>'
    '<a:font script="Laoo" typeface="DokChampa"/>'
    '<a:font script="Sinh" typeface="Iskoola Pota"/>'
    '<a:font script="Mong" typeface="Mongolian Baiti"/>'
    '<a:font script="Viet" typeface="Times New Roman"/>'
    '<a:font script="Uigh" typeface="Microsoft Uighur"/>'
)


# The `<p:txStyles>` of the same deck's slide master, verbatim. It is
# what a run inherits its size and its typeface from when it states
# neither, which is what PowerPoint writes by default: a title takes
# 44pt and the major fonts, body text 32pt at the first level and the
# minor fonts, and any other shape the minor fonts and no size of its
# own. A master without it leaves such a run nothing to inherit, so the
# inheritance a renderer implements has no witness in the corpus.
TXSTYLES = (
    '<p:txStyles><p:titleStyle><a:lvl1pPr algn="ctr" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="0"/></a:spcBef><a:buNone/><a:defRPr sz="4400" kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/>'
    '<a:ea typeface="+mj-ea"/><a:cs typeface="+mj-cs"/></a:defRPr></a:lvl1pPr></p:titleStyle>'
    '<p:bodyStyle><a:lvl1pPr marL="342900" indent="-342900" algn="l" rtl="0" latinLnBrk="0">'
    '<a:spcBef><a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/>'
    '<a:buChar char="•"/><a:defRPr sz="3200" kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl1pPr>'
    '<a:lvl2pPr marL="742950" indent="-285750" algn="l" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="–"/>'
    '<a:defRPr sz="2800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl2pPr>'
    '<a:lvl3pPr marL="1143000" indent="-228600" algn="l" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="•"/>'
    '<a:defRPr sz="2400" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl3pPr>'
    '<a:lvl4pPr marL="1600200" indent="-228600" algn="l" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="–"/>'
    '<a:defRPr sz="2000" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl4pPr>'
    '<a:lvl5pPr marL="2057400" indent="-228600" algn="l" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="»"/>'
    '<a:defRPr sz="2000" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl5pPr>'
    '<a:lvl6pPr marL="2514600" indent="-228600" algn="l" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="•"/>'
    '<a:defRPr sz="2000" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl6pPr>'
    '<a:lvl7pPr marL="2971800" indent="-228600" algn="l" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="•"/>'
    '<a:defRPr sz="2000" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl7pPr>'
    '<a:lvl8pPr marL="3429000" indent="-228600" algn="l" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="•"/>'
    '<a:defRPr sz="2000" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl8pPr>'
    '<a:lvl9pPr marL="3886200" indent="-228600" algn="l" rtl="0" latinLnBrk="0"><a:spcBef>'
    '<a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="•"/>'
    '<a:defRPr sz="2000" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl9pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr marL="0" algn="l" rtl="0">'
    '<a:defRPr kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl1pPr><a:lvl2pPr marL="457200" algn="l" rtl="0"><a:defRPr kern="1200">'
    '<a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl2pPr>'
    '<a:lvl3pPr marL="914400" algn="l" rtl="0"><a:defRPr kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl3pPr>'
    '<a:lvl4pPr marL="1371600" algn="l" rtl="0"><a:defRPr kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl4pPr>'
    '<a:lvl5pPr marL="1828800" algn="l" rtl="0"><a:defRPr kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl5pPr>'
    '<a:lvl6pPr marL="2286000" algn="l" rtl="0"><a:defRPr kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl6pPr>'
    '<a:lvl7pPr marL="2743200" algn="l" rtl="0"><a:defRPr kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl7pPr>'
    '<a:lvl8pPr marL="3200400" algn="l" rtl="0"><a:defRPr kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl8pPr>'
    '<a:lvl9pPr marL="3657600" algn="l" rtl="0"><a:defRPr kern="1200"><a:solidFill>'
    '<a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
    '<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl9pPr></p:otherStyle>'
    '</p:txStyles>'
)


# The `<p:defaultTextStyle>` of the same deck's presentation part,
# verbatim, down to the `lang="zh-TW"` its author's PowerPoint wrote. It
# is the bottom of every text run's inheritance chain and states 18pt
# and the minor fonts for a run nothing above it sized. Only the
# `inherit-<family>` decks carry it: it moves how LibreOffice lays out a
# CJK deck whose runs state everything, so putting it under the
# three-per-family decks would move their baselines for a property no
# run of theirs reads.
DEFAULT_TEXT_STYLE = (
    '<p:defaultTextStyle><a:defPPr><a:defRPr lang="zh-TW"/></a:defPPr>'
    '<a:lvl1pPr marL="0" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl1pPr>'
    '<a:lvl2pPr marL="457200" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl2pPr>'
    '<a:lvl3pPr marL="914400" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl3pPr>'
    '<a:lvl4pPr marL="1371600" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl4pPr>'
    '<a:lvl5pPr marL="1828800" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl5pPr>'
    '<a:lvl6pPr marL="2286000" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl6pPr>'
    '<a:lvl7pPr marL="2743200" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl7pPr>'
    '<a:lvl8pPr marL="3200400" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl8pPr>'
    '<a:lvl9pPr marL="3657600" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
    '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>'
    '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
    '</a:defRPr></a:lvl9pPr></p:defaultTextStyle>'
)


THEME = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Corpus">'
    "<a:themeElements>"
    '<a:clrScheme name="Corpus">'
    "<a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1>"
    "<a:lt1><a:sysClr val=\"window\" lastClr=\"FFFFFF\"/></a:lt1>"
    '<a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>'
    '<a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2>'
    '<a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4>'
    '<a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6>'
    '<a:hlink><a:srgbClr val="0563C1"/></a:hlink><a:folHlink><a:srgbClr val="954F72"/></a:folHlink>'
    "</a:clrScheme>"
    '<a:fontScheme name="Corpus">'
    '<a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/>'
    + SCRIPT_FONTS
    + "</a:majorFont>"
    '<a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/>'
    + SCRIPT_FONTS
    + "</a:minorFont>"
    "</a:fontScheme>"
    '<a:fmtScheme name="Corpus">'
    '<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
    '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
    '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst>'
    '<a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>'
    '<a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>'
    '<a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>'
    "<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle>"
    "<a:effectStyle><a:effectLst/></a:effectStyle>"
    "<a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>"
    '<a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
    '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
    '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>'
    "</a:fmtScheme></a:themeElements></a:theme>"
)

SLIDE_MASTER = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">'
    "<p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>"
    "<a:effectLst/></p:bgPr></p:bg><p:spTree>"
    '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
    "<p:grpSpPr/></p:spTree></p:cSld>"
    '<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" '
    'accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" '
    'folHlink="folHlink"/>'
    '<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>'
    f"{TXSTYLES}"
    "</p:sldMaster>"
)

SLIDE_MASTER_RELS = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
    '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>'
    '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>'
    "</Relationships>"
)

SLIDE_LAYOUT = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank">'
    "<p:cSld><p:spTree>"
    '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
    "<p:grpSpPr/></p:spTree></p:cSld>"
    "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
)

SLIDE_LAYOUT_RELS = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
    '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>'
    "</Relationships>"
)

SLIDE_RELS = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
    '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>'
    "</Relationships>"
)


def presentation(slide_count: int, *, default_text_style: bool = False) -> str:
    ids = "".join(
        f'<p:sldId id="{256 + i}" r:id="rId{i + 2}"/>' for i in range(slide_count)
    )
    return (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
        '<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">'
        '<p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>'
        f"<p:sldIdLst>{ids}</p:sldIdLst>"
        f'<p:sldSz cx="{SLIDE_W}" cy="{SLIDE_H}"/>'
        f'<p:notesSz cx="{SLIDE_H}" cy="{SLIDE_W}"/>'
        f"{DEFAULT_TEXT_STYLE if default_text_style else ''}"
        "</p:presentation>"
    )


def presentation_rels(slide_count: int) -> str:
    rels = (
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>'
    )
    for i in range(slide_count):
        rels += (
            f'<Relationship Id="rId{i + 2}" '
            'Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" '
            f'Target="slides/slide{i + 1}.xml"/>'
        )
    rels += (
        f'<Relationship Id="rId{slide_count + 2}" '
        'Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" '
        'Target="theme/theme1.xml"/>'
    )
    return (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f"{rels}</Relationships>"
    )


def write_deck(
    path: Path,
    slides: list[str],
    *,
    master: str = SLIDE_MASTER,
    default_text_style: bool = False,
    charts: list[str] | None = None,
) -> None:
    """Writes the deck. `charts` are chart parts the first slide relates
    to as `rId2`, `rId3`, … in order, written as `ppt/charts/chartN.xml`."""
    charts = charts or []
    overrides = "".join(
        f'<Override PartName="/ppt/slides/slide{i + 1}.xml" '
        'ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>'
        for i in range(len(slides))
    ) + "".join(
        f'<Override PartName="/ppt/charts/chart{i + 1}.xml" '
        'ContentType="application/vnd.openxmlformats-officedocument.drawingml.chart+xml"/>'
        for i in range(len(charts))
    )
    entries: list[tuple[str, str]] = [
        ("[Content_Types].xml", CONTENT_TYPES.format(slides=overrides)),
        ("_rels/.rels", ROOT_RELS),
        (
            "ppt/presentation.xml",
            presentation(len(slides), default_text_style=default_text_style),
        ),
        ("ppt/_rels/presentation.xml.rels", presentation_rels(len(slides))),
        ("ppt/theme/theme1.xml", THEME),
        ("ppt/slideMasters/slideMaster1.xml", master),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels", SLIDE_MASTER_RELS),
        ("ppt/slideLayouts/slideLayout1.xml", SLIDE_LAYOUT),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", SLIDE_LAYOUT_RELS),
    ]
    for i, slide in enumerate(slides):
        entries.append((f"ppt/slides/slide{i + 1}.xml", slide))
        rels = SLIDE_RELS
        if i == 0 and charts:
            chart_rels = "".join(
                f'<Relationship Id="rId{k + 2}" '
                'Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" '
                f'Target="../charts/chart{k + 1}.xml"/>'
                for k in range(len(charts))
            )
            rels = SLIDE_RELS.replace("</Relationships>", chart_rels + "</Relationships>")
        entries.append((f"ppt/slides/_rels/slide{i + 1}.xml.rels", rels))
    for k, chart in enumerate(charts):
        entries.append((f"ppt/charts/chart{k + 1}.xml", chart))

    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as out:
        for name, data in entries:
            info = zipfile.ZipInfo(name, date_time=FIXED_TIME)
            info.compress_type = zipfile.ZIP_DEFLATED
            out.writestr(info, data)


def main() -> None:
    written = 0
    for family in FAMILIES:
        for shape in SHAPES:
            path = DECKS / f"{family['stem']}-{shape}.pptx"
            write_deck(path, [content_slide(family, shape), attribution_slide(family)])
            written += 1
    # One deck per family outside the product, whose every run states
    # its language and nothing else, so the size and the face come by
    # inheritance alone. No attribution slide: the text is the same
    # excerpt as the family's other decks and `NOTICE` names it, and a
    # Latin slide in a deck of another script would put Latin in that
    # script's figure.
    for family in FAMILIES:
        path = DECKS / f"inherit-{family['stem']}.pptx"
        write_deck(
            path,
            [inherit_slide(family)],
            master=inherit_master(family),
            default_text_style=True,
        )
        written += 1
    # One deck per right-to-left family whose body is a placeholder, so
    # its paragraphs carry the master's bullet: the witness for where a
    # bullet hangs on a right-to-left paragraph. No attribution slide,
    # for the reason the inherit decks have none.
    for family in FAMILIES:
        if not family["rtl"]:
            continue
        path = DECKS / f"rtl-list-{family['stem']}.pptx"
        write_deck(path, [list_slide(family)])
        written += 1
    # One deck per `vert` value, a box per CJK family standing its text
    # up that way: the corpus otherwise has no deck that stands CJK. No
    # attribution slide: the text is the four families' excerpts again.
    for vert in VERTICAL:
        path = DECKS / f"vertical-{vert}.pptx"
        write_deck(path, [vertical_slide(vert)])
        written += 1
    # One deck per CJK family with a narrow body, so its lines wrap
    # several times in horizontal text and the kinsoku tables are
    # exercised where the wide decks never break a line. No attribution
    # slide, as the vertical decks.
    for family in FAMILIES:
        if family["stem"] not in CJK_STEMS:
            continue
        path = DECKS / f"wrap-{family['stem']}.pptx"
        write_deck(path, [wrap_slide(family)])
        written += 1
    # The locale deck: two charts with number formats and two datetime
    # fields, ko-KR and de-DE, on one slide.
    write_deck(
        DECKS / "locale-formats.pptx",
        [locale_slide()],
        charts=[locale_chart("ko-KR", "매출"), locale_chart("de-DE", "Umsatz")],
    )
    written += 1
    print(f"wrote {written} decks under {DECKS.relative_to(ROOT.parent.parent)}")


if __name__ == "__main__":
    main()
