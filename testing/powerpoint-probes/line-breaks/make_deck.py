"""Writes break-marks.pptx, break-languages.pptx, broken-words.pptx, long-word-marks.pptx, words-without-spaces.pptx,
line-foots.pptx and cases.json into <out-dir>: where PowerPoint may break a line beside a sign, and among letters written
without spaces.

- break-marks: `nn nnn`, a sign and `nnn`, with letters and digits on either side of the sign, in a column that holds the
  sign and not the word after it, in one that ends before the sign, and in one that holds everything.
- break-languages: the same in the first column, for runs in Korean, Japanese, Chinese and German and for one that states
  no language.
- broken-words: words with hyphens beside every kind of character, dates and numbers, and words of two runs, in columns
  that end before each hyphen, after it and one letter on.
- long-word-marks: a word longer than its line with a sign at the letter that passes the line's end, and at the last one
  that does not; long words after spaces, and among East Asian letters and signs.
- words-without-spaces: Thai, Lao, Khmer and Burmese in columns of many widths.
- line-foots: what stands past the end of a line: a hyphen before an East Asian sign, a sign or a space that hangs before a
  line break, a tab or another sign, a soft hyphen at the end of a paragraph, before a line break and in a column that has
  no room for its hyphen, and more spaces than a line holds.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

from fontTools.ttLib import TTFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, paragraph, run, write_decks  # noqa: E402

ARIAL = TTFont("/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts/arial.ttf")
SIZE = 14
# The page of the base deck, in points.
PAGE = (720, 405)
MARKS = [chr(c) for c in range(0x21, 0x7F) if not chr(c).isalnum()] + [
    chr(c)
    for c in (
        0xA0, 0xA1, 0xA2, 0xA3, 0xA5, 0xA7, 0xA9, 0xAB, 0xAD, 0xB0, 0xB1, 0xB4, 0xB6, 0xB7, 0xBB, 0xBD, 0xBF, 0xD7, 0xF7,
        0x58A, 0x5BE, 0x1680, *range(0x2000, 0x200E), *range(0x2010, 0x2017), 0x2018, 0x2019, 0x201C, 0x201D, 0x2020,
        *range(0x2022, 0x2028), 0x202F, 0x2030, 0x2032, 0x2039, 0x203A, 0x2043, 0x2044, 0x2053, 0x205F, 0x2060, 0x20AC,
        0x2122, 0x2160, 0x2192, 0x2212, 0x221E, 0x2248, 0x2264, 0x2460, 0x25CF, 0x2E3A, 0x2E3B, *range(0x3000, 0x3003),
        0x300C, 0x300D, 0x301C, 0x30AB, 0x30FB, 0x30FC, 0x65E5, 0xAC00, 0xFE58, 0xFE63, 0xFF01, 0xFF08, 0xFF09, 0xFF0C,
        0xFF0D, 0xFF11, 0xFF1A, 0xFF21, 0xFF5E,
    )
]
HYPHENS = "-\u00ad\u058a\u05be\u2010\u2011\u2012\u2013\u2014\u2015\u2212/"
LANGUAGES = ("ko-KR", "ja-JP", "zh-CN", "de-DE", None)
WORDS = [
    "nn e-nnnn", "nn n-nnnn", "nn 5-nnnn", "nn nnnn-n", "nn nnnn-5", "nn -nnnn", "nn --nnnn", "nn nnn--nnn", "nn nnn---nnn",
    "nn nnn-nnn-nnn", "nn (nnn-nnn)", "nn nnn-(nnn)", 'nn nnn-"nnn"', "nn nnn-'nnn'", 'nn "nnn"-nnn', "nn (nnn)-nnn",
    "nn nnn.-nnn", "nn nnn-.nnn", "nn nnn-,nnn", "nn nnn-$55", "nn $55-$66", "nn 55%-66%", "nn 5.5-6.6", "nn 2026-12-30",
    "nn 010-1234-5678", "nn AAA-19", "nn 19-AAA", "nn nnn-ééé", "nn ббб-ббб", "nn ααα-ααα", "nn 가가가-가가가", "nn 日日日-日日日",
    "nn 日日日-nnn", "nn nnn-日日日", "nn nnn-가가가", "nn 가가가-nnn", "nn 가가가-55", "nn 日日日-55", "nn nnn-\u00a0nnn", "nn nnn -nnn",
    "nn nnn- nnn", "nn nnn-|nnn", "nn nnn|-nnn", "nn nnn–nnn", "nn 55–66", "nn nnn—nnn", "nn nnn/nnn", "nn 55/66", "nn nnn-/nnn",
    "nn 가가가–가가가", "nn 日日日—日日日", "nn (-nnn)", "nn 日日「-nnn」日", "nn אאא-בבב",
]
LONG = "Donaudampfschifffahrtselektrizität"
AFTER_SPACES = [f" {LONG}", f"   {LONG}", f"nn {LONG}", f"nn    {LONG}", f"nn    {LONG}   nn", f"nn\n{LONG}", f"\t{LONG}", f"nn\t{LONG}", f"(nn) {LONG}-{LONG}"]
AFTER_SPACES += ["   Donaudampf nn", "          nn nn nnnnnn", "nn\n   Donaudampf", "nnn       nnn       nnn"]
AMONG_EAST_ASIAN = [f"日日{LONG}日日", f"日日「{LONG}」日日", f"日日{LONG}。日日", f"「{LONG}」", f"가가 가가{LONG}가가 가가", f"가가 「{LONG}」가 가가", "日日」」」」」」」」」」日日", "日日「「「「「「「「「「日日"]
THAI = (
    "มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิ ต่างมีเหตุผลและมโนธรรม และควรปฏิบัติต่อกันด้วยเจตนารมณ์แห่งภราดรภาพ "
    "ทุกคนย่อมมีสิทธิและอิสรภาพทั้งปวงตามที่กำหนดไว้ในปฏิญญานี้ โดยปราศจากความแตกต่างไม่ว่าชนิดใด ๆ ดังเช่น เชื้อชาติ ผิว เพศ ภาษา ศาสนา"
)
UNSPACED = (
    ("th-TH", "Tahoma", THAI),
    ("lo-LA", "Lao Sangam MN", "ມະນຸດທຸກຄົນເກີດມາມີກຽດສັກສີ, ສິດທິ, ເສລີພາບ ແລະ ຄວາມສະເໝີພາບເທົ່າທຽມກັນ. ທຸກໆຄົນມີເຫດຜົນ ແລະ ຄວາມຄິດຄວາມເຫັນສ່ວນຕົວຂອງໃຜຂອງມັນ"),
    ("km-KH", "Khmer Sangam MN", "មនុស្សទាំងអស់កើតមកមានសេរីភាព និងសមភាពក្នុងផ្នែកសេចក្ដីថ្លៃថ្នូរនិងសិទ្ធិ។ មនុស្សមានវិចារណញ្ញាណនិងសតិសម្បជញ្ញៈជាប់ពីកំណើត"),
    ("my-MM", "Myanmar Sangam MN", "လူတိုင်းသည်တူညီလွတ်လပ်သောဂုဏ်သိက္ခာဖြင့်လည်းကောင်း၊ တူညီလွတ်လပ်သောအခွင့်အရေးများဖြင့်လည်းကောင်း၊ မွေးဖွားလာသူများဖြစ်သည်။"),
)
LONG_MARKS = ".,)(-%$!?:;'\"/&」「。、）（…·"


def wide(text, size=SIZE):
    """The width of `text` in points at PowerPoint's advances, an eighth of a point each: Arial's, a whole em for what it has not."""
    names, widths, em = ARIAL.getBestCmap(), ARIAL["hmtx"], ARIAL["head"].unitsPerEm
    return sum(round((widths[names[ord(c)]][0] / em if ord(c) in names else 1) * size * 8) / 8 for c in text)


def pack(deck, name, items, high=54, gap=5):
    """Slides of `items`, an alignment, a paragraph and the width of its box each, packed row by row."""
    boxes, x, y = [], gap, gap
    for algn, p, width in items:
        if x + width > PAGE[0] - gap:
            x, y = gap, y + high + gap
        if y + high > PAGE[1] - gap:
            deck.add(name, boxes)
            boxes, x, y = [], gap, gap
        boxes.append(deck.box(name, (x, y, width, high), algn, [p]))
        x += width + gap
    if boxes:
        deck.add(name, boxes)


def marked(before, mark, after, lang, past):
    """`nn`, a word broken by `mark`, and the width of a column that ends `past` points after it or 1.5 points before it."""
    head = f"nn {before}"
    column = wide(head) + (wide(mark) + past if past else 1.5)
    return "l", paragraph(run(f"{head}{mark}{after}", lang=lang)), column


def foots():
    """The deck `line-foots`: the lines of `items`, each an alignment, a paragraph and the width of its box."""
    deck = Deck()
    for lang in ("en-US", "ja-JP", "ko-KR", "zh-CN"):
        items = [
            ("l", paragraph(run(f"nn nnn{hyphen}{sign}{after}", lang=lang, ea="Yu Gothic")), wide(f"nn nnn{hyphen}") + 3)
            for hyphen in "-\u2014\u00ad"
            for sign in "「」。、・ー（）！…々ァ：～日가"
            for after in (("nnn", "日日") if hyphen == "-" else ("日日",))
        ]
        pack(deck, f"a hyphen and a sign, {lang}", items)
    items = []
    for word in ("nn 日日日-nnn", "nn nnn-日日日", "nn 日日日-日日日", "nn 가가가-가가가", "nn 日日日-55", "nn (-nnn)", "nn 日日「-nnn」日", "nn nnn-nnn-nnn"):
        for end in [i + 1 for i, c in enumerate(word) if c == "-"]:
            items += [("l", paragraph(run(word, lang="zh-CN", ea="Yu Gothic")), width) for width in (wide(word[: end - 1]) + 1.5, wide(word[:end]) + 2, wide(word[: end + 1]) + 2)]
    pack(deck, "words, zh-CN", items)
    # What hangs past the end of a line, and what comes right behind it.
    items = []
    for lang, mark in (("ja-JP", "。"), ("ja-JP", "、"), ("zh-CN", "。"), ("zh-CN", "」"), ("ko-KR", ".")):
        for behind in ("\n日日", "\n\n日日", " \n日日", "\t日日", "」日日", "」」日日", "。日日", "）\n日日", "", " ", "\u3000日日", "-日日", "nnn"):
            text = f"日日日日日{mark}{behind}"
            items += [("l", paragraph(run(text, lang=lang, ea="Yu Gothic"), hangingPunct=1), width) for width in ((72, 86) if behind.startswith(("」", "。")) else (72,))]
    pack(deck, "behind a sign that hangs", items, high=76)
    items = []
    for behind in ("\nnn", "\n\nnn", " \nnn", "\tnn", " \tnn", "", " ", "\u3000nn", "\u00a0nn"):
        items += [(algn, paragraph(run(f"nn nnn {behind}")), wide("nn nnn") + 1) for algn in ("l", "r", "just")]
    pack(deck, "behind a space that hangs", items, high=76)
    # A soft hyphen where a line, a paragraph or the room ends.
    items = []
    soft = "\u00ad"
    for text in (f"nn nnn{soft}", f"nn nnn{soft}\nnn", f"nn nnn{soft} nn", f"nn nnn{soft}\tnn", f"nn {soft}nnn", f"nn nnn{soft}{soft}nnn", f"nnn{soft}nnn", f"nnnn{soft}nnn", f"nn n{soft}n{soft}n{soft}nn"):
        head = text.split(soft)[0]
        items += [(algn, paragraph(run(text)), width) for width in (wide(head) + 1.5, wide(head) + 6.5, 130) for algn in ("l", "r")]
    pack(deck, "a soft hyphen", items, high=76)
    # More spaces than a line holds, at the start of a paragraph and among its words.
    items = []
    for text in (" " * 20 + "nn nnn", "nn" + " " * 20 + "nnn", "nn" + " " * 20, "\u3000" * 6 + "日日", "日日" + "\u3000" * 6 + "日日", " " * 20 + "\nnn", " " * 20, "\u00a0" * 20 + "nn"):
        items += [(algn, paragraph(run(text, ea="Yu Gothic")), 60) for algn in ("l", "ctr", "r", "just")]
    pack(deck, "more spaces than a line holds", items, high=76)
    return deck


def tails():
    """Words with a space of each kind behind them, where the paragraph ends, where a break ends the line and where the
    next word is too long for it, in lines that stand at the right and in the middle of 100 pt."""
    deck = Deck()
    spaces = ("", *"\u0020\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u200b\u202f\u205f\u2060\u3000\t")
    for algn in ("r", "ctr"):
        for lang, face in (("en-US", "Arial"), ("ja-JP", "Yu Gothic")):
            texts = [form.replace("_", space) for space in spaces for form in ("nn_", "nn__", "nn_\nnn", "nn_nnnnnnnnnn")]
            for first in range(0, len(texts), 44):
                deck.add(f"line tails, {algn}, {lang}", [
                    deck.box(f"{ord(text[2]):04X}" if len(text) > 2 else "nothing", (5 + i % 4 * 105, 5 + i // 4 * 36, 100, 34), algn, [paragraph(run(text, face=face, lang=lang))])
                    for i, text in enumerate(texts[first : first + 44])
                ])
    return deck


def main():
    marks = Deck()
    sides = (("nnn", "nnn"), ("nnn", "555"), ("555", "nnn"), ("555", "555"))
    pack(marks, "past the sign", [marked(b, m, a, "en-US", 10) for m in MARKS for b, a in sides])
    pack(marks, "before the sign", [marked(b, m, a, "en-US", 0) for m in MARKS for b, a in (sides[0], sides[3])])
    pack(marks, "within a line", [marked("nnn", m, "nnn", "en-US", 45) for m in MARKS], high=20)
    languages = Deck()
    for lang in LANGUAGES:
        pack(languages, f"past the sign, {lang}", [
            marked(b, m, a, lang, 10) for m in MARKS for b, a in (sides if m in HYPHENS else (sides[0], sides[3]))
        ])
    words = Deck()
    for lang in ("en-US", "ko-KR", "ja-JP"):
        items = []
        for word in WORDS:
            text = word.replace("|", "")
            ends = [i + 1 for i, c in enumerate(text) if c in HYPHENS]
            pieces = [run(piece, lang=lang) for piece in word.split("|")]
            for end in ends:
                items.append(("l", paragraph(*pieces), wide(text[: end - 1]) + 1.5))
                items.append(("l", paragraph(*pieces), wide(text[:end]) + 2))
                items.append(("l", paragraph(*pieces), wide(text[: end + 1]) + 2))
        pack(words, f"words, {lang}", items)
    long = Deck()
    for lang, hanging in (("en-US", 1), ("ko-KR", 1), ("ja-JP", 1), ("ja-JP", 0), ("zh-CN", 1), ("zh-CN", 0)):
        items = []
        for m in LONG_MARKS:
            for count in (10, 9):
                word = "n" * count + m + "nnnnn"
                column = wide("n" * 10) + 2 if count == 10 else wide("n" * 9 + m) + 2
                items.append(("l", paragraph(run(word, lang=lang, ea="Yu Gothic"), hangingPunct=hanging), column))
        pack(long, f"a sign in a long word, {lang}, hangingPunct {hanging}", items, high=36)
    for lang in ("en-US", "ko-KR"):
        pack(long, f"a long word after spaces, {lang}", [(algn, paragraph(run(text, lang=lang)), 100) for algn in ("l", "ctr", "just") for text in AFTER_SPACES], high=115)
    for lang in ("ja-JP", "zh-CN", "ko-KR", "en-US"):
        pack(long, f"a long word among East Asian letters, {lang}", [("l", paragraph(run(text, lang=lang, ea="Yu Gothic")), 100) for text in AMONG_EAST_ASIAN], high=115)
    unspaced = Deck()
    for lang, face, text in UNSPACED:
        widths = (90, 110, 130, 150, 170, 190, 210, 230) if lang == "th-TH" else (110, 150, 190, 230)
        for size, high in ((14, 260), (12, 260)):
            pack(unspaced, f"words without spaces, {lang}", [("l", paragraph(run(text, size=size, face=face, lang=lang)), width) for width in widths], high=high)
    write_decks(
        sys.argv[1],
        {
            "break-marks": marks,
            "break-languages": languages,
            "broken-words": words,
            "long-word-marks": long,
            "words-without-spaces": unspaced,
            "line-foots": foots(),
            "line-tails": tails(),
        },
    )


if __name__ == "__main__":
    main()
