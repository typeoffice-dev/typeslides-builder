"""Writes line-ends.pptx, last-tabs.pptx, decimal-stops.pptx, stacked-faces.pptx, stacked-letters.pptx and cases.json into
<out-dir>: what PowerPoint does where a line ends in a tab, inside a word longer than the line, and in a column of stacked
letters.

- tabs: a tab whose next stop stands past the end of the line, alone, twice, beside a space, before a break and at the end
  of a paragraph, under each alignment and in a hanging paragraph; stops of the paragraph's own within the line, at its
  end and past it; the same in the cells of a table.
- long words: one word of 80 letters in boxes of many widths, after short words, in runs of two sizes, with kerned
  letters, digits, an address, hyphens, Hebrew, Arabic and Korean letters, and with breaks allowed inside words.
- stacked letters: columns of Latin, Korean, Japanese and mixed words in text boxes and in cells, under the alignments that
  spread them.

last-tabs holds lines that end in a tab, or begin with one, under each alignment, stops of decimals past the end, and tabs
beside the signs that may not end or open a line; decimal-stops the words a stop of decimals aligns, and tabs after tabs
whose stops align their words; stacked-faces two stacked letters in eight faces and eight sizes; stacked-letters a column of narrow and wide letters in the same ones, each
sign between two letters, letters of two sizes and faces, other scripts, tabs, bullets and indents.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, E, japanese, korean, paragraph, run, thai, write_decks  # noqa: E402

LINE = "one two three four five six seven"
TABS = [
    ("l", paragraph(f"{LINE}\teight nine")),
    ("l", paragraph(f"{LINE}\t\teight nine")),
    ("l", paragraph(f"{LINE}\t eight nine")),
    ("l", paragraph(f"{LINE} \teight nine")),
    ("l", paragraph(f"{LINE}\t\neight nine")),
    ("l", paragraph(f"{LINE}\t")),
    ("l", paragraph(f"{LINE}\teight nine ten eleven twelve thirteen\tfourteen")),
    ("r", paragraph(f"{LINE}\teight nine")),
    ("ctr", paragraph(f"{LINE}\teight nine")),
    ("just", paragraph(f"{LINE}\teight nine ten eleven twelve thirteen fourteen")),
    ("dist", paragraph(f"{LINE}\teight nine ten eleven twelve thirteen fourteen")),
    ("r", paragraph(f"{LINE}\teight nine", rtl=1)),
    ("l", paragraph(f"{LINE}\teight nine", marL=36 * E, indent=-36 * E)),
    ("l", paragraph(f"{LINE}\teight nine", marL=20 * E, indent=30 * E)),
    ("l", paragraph("one\ttwo three four five six seven eight nine", tabs=((300 * E, "l"),))),
    ("l", paragraph("one\t\ttwo three", tabs=((300 * E, "l"),))),
    ("l", paragraph("one\ttwo three", tabs=((230 * E, "r"),))),
    ("l", paragraph("one\ttwo three", tabs=((230 * E, "ctr"),))),
    ("l", paragraph("one\ttwo three", tabs=((205 * E, "l"),))),
    ("l", paragraph("one\ttwo three four five six seven eight nine ten eleven", tabs=((200 * E, "r"),))),
    ("l", paragraph("one\ttwo three four five six seven eight nine ten eleven", tabs=((210 * E, "r"),))),
    ("l", paragraph("one\ttwo three four five six seven eight nine ten eleven", tabs=((150 * E, "ctr"),))),
    ("l", paragraph("one\t123456789012345.5 two three", tabs=((150 * E, "dec"),))),
    ("l", paragraph("one two three four five six\tseven\teight", tabs=((60 * E, "l"), (200 * E, "l")))),
]
WORD = "Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaft"
LONG = [
    paragraph(f"and {WORD}"),
    paragraph(f"one two three four {WORD} and more"),
    paragraph(run("AVAWATAYTo" * 8, kern=0)),
    paragraph("AVAWATAYTo" * 8),
    paragraph("1234567890" * 8),
    paragraph("https://www.example.com/some/path/to/a/page.html?first=one&second=two&third=three#place"),
    paragraph("well-known-self-contained-state-of-the-art-thing-with-many-hyphens-in-it"),
    paragraph(run("Donaudampfschiff"), run("fahrtselektri", size=20), run("zitätenhauptbetriebswerkbauunterbeamten")),
    paragraph(run("ושוויםבערכםובזכויותיהםחונובתבונהובמצפוןלפיכך", lang="he-IL"), rtl=1),
    paragraph(run("متساوينيستعملونهاالمهندسيناستقلالهممصطلحاتتفصيلية", lang="ar-SA"), rtl=1),
    paragraph(korean("대한민국헌법전문유구한역사와전통에빛나는우리대한국민은"), eaLnBrk=0),
    paragraph("one two three four five sixteen seventeen", latinLnBrk=1),
    paragraph(run(WORD, spc=100)),
    paragraph(run(WORD, size=13.5)),
    paragraph(run(WORD, face="Calibri", size=18)),
    paragraph(f"{WORD} {WORD}"),
]
WIDTHS = (90, 100, 110, 120, 130, 140, 147, 150, 155, 160, 165, 170, 180, 190, 200, 205, 207, 209, 210, 211, 212, 213)
KOREAN = "모든 국민은 법 앞에 평등하다. 누구든지 성별"
JAPANESE = "吾輩は猫である。名前はまだ無い。「薄暗い」所でカー"
STACKED = [
    ("l", paragraph("one two three four five six")),
    ("l", paragraph(korean(KOREAN))),
    ("l", paragraph(japanese(JAPANESE))),
    ("l", paragraph(run("PowerPoint 2024에서 justify를 쓴 글 (예: A와 B)", ea="Malgun Gothic", lang="ko-KR"))),
    ("l", paragraph("an internationalization of well-known words")),
    ("l", paragraph("2026 12 30 1,234.5 (ten) end.")),
    ("just", paragraph(korean(KOREAN))),
    ("dist", paragraph(korean(KOREAN))),
    ("just", paragraph(japanese(JAPANESE))),
    ("dist", paragraph(japanese(JAPANESE))),
    ("justLow", paragraph("one two three four five six")),
    ("thaiDist", paragraph("one two three four five six")),
    ("l", paragraph("one two three four five six", latinLnBrk=1)),
    ("l", paragraph(korean(KOREAN), eaLnBrk=0)),
    ("l", paragraph("one two \nthree\n\nfour five six")),
    ("l", paragraph("one  two   three four  five six")),
]


LAST_TABS = [
    ("r", paragraph("one two\t")),
    ("ctr", paragraph("one two\t")),
    ("r", paragraph("one two\t\nthree")),
    ("ctr", paragraph("one two\t\nthree")),
    ("r", paragraph("one two\t\t")),
    ("r", paragraph("one two\t ")),
    ("r", paragraph("\tone two")),
    ("ctr", paragraph("\tone two")),
    ("l", paragraph("one\ttwo\t", tabs=((150 * E, "r"),))),
    ("r", paragraph("one\ttwo\t", tabs=((150 * E, "r"),))),
    ("r", paragraph("one\ttwo three", tabs=((230 * E, "r"),))),
    ("ctr", paragraph("one\ttwo three", tabs=((230 * E, "r"),))),
    ("l", paragraph("one\t12345.5 two", tabs=((230 * E, "dec"),))),
    ("l", paragraph("one\t12345.5", tabs=((215 * E, "dec"),))),
    ("l", paragraph("one\t12345.5 two three", tabs=((190 * E, "dec"),))),
    ("l", paragraph("one\t1234567 two", tabs=((205 * E, "dec"),))),
    ("just", paragraph("one two\tthree four five six seven eight nine")),
    ("l", paragraph(japanese("吾輩は猫である名前はまだ「\t薄暗い所で"))),
    ("l", paragraph(japanese("吾輩は猫である名前はまだま\t。薄暗い所で"))),
    ("l", paragraph(japanese("吾輩は猫である\t。薄暗い所で鳴いていた"))),
    ("l", paragraph("one two three four five six sev-\teight")),
]
FACES = (("Arial", "ab"), ("Calibri", "ab"), ("Times New Roman", "ab"), ("Tahoma", "ab"), ("Malgun Gothic", "가나"), ("Yu Gothic", "吾輩"), ("Meiryo", "吾輩"), ("Microsoft YaHei", "吾名"))
SIZES = (10, 12, 14, 18, 20, 24, 28, 32)
DECIMALS = [
    "1234567 two", "12345.5 two", "12 34.5 six", "one two", "$1,234 two", "12% two", "abc 12.5", "(12.5) two", "1,234,567.89 two",
    "12:30 two", "-12.5 two", "a.b.c two", "12.", ".5 two", "one", "12-34 two", "12/30 two", "1 234 567", "one. two", "5 5 5.5",
]
STOPS = [
    ("one\ttwo\tthree four five six seven", ((100, "r"),)),
    ("one\ttwo\tthree four five six seven", ((100, "ctr"),)),
    ("one\ttwo\tthree four five six seven", ((100, "r"), (150, "r"))),
    ("one\ttwo\tthree", ((60, "ctr"), (120, "ctr"))),
    ("one\ttwo\tthree four", ((100, "dec"), (205, "l"))),
    ("one\t\ttwo", ((100, "r"), (150, "r"))),
    ("one two three\tfour five", ((100, "r"),)),
    ("one two three\tfour five", ((100, "ctr"),)),
    ("one two three\tfour five", ((100, "dec"),)),
    ("one two three\tfour five\tsix", ((100, "r"),)),
    ("one two three\tfour five\tsix", ((100, "r"), (110, "l"))),
]
LAST_STOPS = [("one two\t", ((150, "r"),)), ("one two\t", ((150, "ctr"),)), ("one two\t", ((150, "dec"),)), ("one two\t", ((230, "r"),))]
SIGNS = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~¡§©«°±·»¿×÷‐–—―‘’“”•…‹›€™←→−≤●、。「」『』（）［］【】〈〉ー～！？：；，．･･"
STACKED_MORE = [
    paragraph("one\ttwo three"),
    paragraph("a\tb\tc"),
    paragraph("\tab cd"),
    paragraph("one two\t"),
    paragraph("one\ttwo", tabs=((100 * E, "l"),)),
    paragraph("one\ttwo", tabs=((100 * E, "r"),)),
    paragraph("one two three", bullet="•", marL=18 * E, indent=-18 * E),
    paragraph("one two three", marL=30 * E, indent=0),
    paragraph("one two three", marL=30 * E, indent=-30 * E),
    paragraph("one two three", marL=0, indent=30 * E),
    paragraph(run("a", size=14), run("b", size=28), run("c", size=14)),
    paragraph(run("a", size=28), run("b", size=14), run("c", size=28)),
    paragraph(run("ab", size=14), korean("가나"), run("cd", size=14)),
    paragraph(run("ab", size=14), run("cd", face="Tahoma"), run("ef", face="Calibri", size=20)),
    paragraph(run("ab"), run("2", baseline=30000), run("c"), run("2", baseline=-25000), run("d")),
    paragraph(run("Wide", spc=300)),
    paragraph(run("office affair", face="Calibri")),
    paragraph(run("cafe\u0301 e\u0301a")),
    paragraph(run("يولد جميع", lang="ar-SA")),
    paragraph(run("כל בני", lang="he-IL")),
    paragraph(thai("มนุษย์ทั้ง")),
    paragraph(run("सभी मनुष्यों", face="Kohinoor Devanagari", lang="hi-IN")),
    paragraph("well-known co-op"),
    paragraph(korean("제1조 (목적) 「법」")),
    paragraph(japanese("第１条〔目的〕ー～…‥―")),
]


def main():
    deck = Deck()
    for i in range(0, len(TABS), 12):
        deck.grid("tabs", TABS[i : i + 12], wide=210, high=85)
    deck.grid("tabs, a column of three stops", TABS[:4], wide=216, high=85)
    deck.table("tabs", [[[cell] for cell in TABS[i : i + 3]] for i in range(0, 12, 3)], wide=224.4, high=85)
    deck.table("tabs", [[[cell] for cell in TABS[i : i + 3]] for i in range(12, 24, 3)], wide=224.4, high=85)
    boxes, x, y = [], 5, 5
    for wide in WIDTHS:
        if x + wide > 715:
            x, y = 5, y + 130
        if y > 280:
            deck.add("a long word", boxes)
            boxes, x, y = [], 5, 5
        boxes.append(deck.box("a long word", (x, y, wide, 120), "l", [paragraph(WORD)]))
        x += wide + 5
    deck.add("a long word", boxes)
    deck.grid("long words", [("r" if p.get("rtl") else "l", p) for p in LONG[:9]], wide=210, high=125)
    deck.grid("long words", [("r" if p.get("rtl") else "l", p) for p in LONG[9:]], wide=210, high=125)
    deck.table("long words", [[[("l", p)] for p in LONG[i : i + 3]] for i in range(0, 6, 3)], wide=224.4, high=165)
    for body in ("wordArtVert", "wordArtVertRtl"):
        for i in range(0, len(STACKED) if body == "wordArtVert" else 6, 6):
            deck.grid(f"stacked, {body}", STACKED[i : i + 6], wide=230, high=180, body=f'wrap="square" vert="{body}"')
    deck.table("stacked", [[[cell] for cell in STACKED[i : i + 4]] for i in range(0, 8, 4)], wide=170, high=180, cell='vert="wordArtVert"')
    deck.table("stacked", [[[cell] for cell in STACKED[i : i + 4]] for i in range(8, 16, 4)], wide=170, high=180, cell='vert="wordArtVert"')
    tabs = Deck()
    tabs.grid("last tabs", LAST_TABS, wide=210, high=50)
    tabs.table("last tabs", [[[cell] for cell in LAST_TABS[i : i + 3]] for i in range(0, len(LAST_TABS), 3)], wide=224.4, high=50)
    faces = Deck()
    for top in (0, 0.4):
        boxes = []
        for row, (face, text) in enumerate(FACES):
            for column, size in enumerate(SIZES):
                place = (5 + column * 88 + row % 2 * 44, 5 + row // 2 * 98 + top, 42, 95)
                letters = paragraph(run(text, size=size, face=face, lang="en-US" if text == "ab" else "ko-KR" if text == "가나" else "ja-JP"))
                boxes.append(faces.box(f"stacked {face} {size}", place, "l", [letters], body='wrap="square" vert="wordArtVert"'))
        faces.add("stacked faces", boxes)
    decimals = Deck()
    for stop in (120, 200):
        decimals.grid("decimal stops", [("l", paragraph(f"one\t{text}", tabs=((stop * E, "dec"),))) for text in DECIMALS], wide=210, high=30)
    stops = [(algn, paragraph(text, tabs=tuple((at * E, kind) for at, kind in places))) for text, places in STOPS for algn in ("l", "r")]
    stops += [(algn, paragraph(text, tabs=tuple((at * E, kind) for at, kind in places))) for text, places in LAST_STOPS for algn in ("l", "r", "ctr")]
    for i in range(0, len(stops), 27):
        decimals.grid("stops after stops", stops[i : i + 27], wide=210, high=38)
    letters = Deck()
    upright = 'wrap="square" vert="wordArtVert"'
    for sizes in ((10, 12, 14), (18, 20), (24,), (28,), (32,)):
        boxes, y = [], 5
        for size in sizes:
            high = 5 * 1.8 * size
            for i, (face, text) in enumerate(FACES):
                word = paragraph(run("iWl" + text[:1], size=size, face=face, lang="en-US" if text == "ab" else "ko-KR" if text == "가나" else "ja-JP"))
                boxes.append(letters.box(f"stacked {face} {size}", (5 + i * 88, y, 60 + i, high), "l", [word], body=upright))
            y += high + 5
        letters.add("stacked letters", boxes)
    signs = [("l", paragraph(run(f"n{sign}n", ea="Yu Gothic"))) for sign in SIGNS]
    for i in range(0, len(signs), 57):
        letters.grid("stacked signs", signs[i : i + 57], wide=32, high=125, body=upright)
    for i in range(0, len(STACKED_MORE), 14):
        letters.grid("more stacked letters", [("l", p) for p in STACKED_MORE[i : i + 14]], wide=95, high=190, body=upright)
    write_decks(sys.argv[1], {"line-ends": deck, "last-tabs": tabs, "decimal-stops": decimals, "stacked-faces": faces, "stacked-letters": letters})


if __name__ == "__main__":
    main()
