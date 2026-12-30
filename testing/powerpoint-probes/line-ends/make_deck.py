"""Writes line-ends.pptx, last-tabs.pptx, stacked-faces.pptx and cases.json into <out-dir>: what PowerPoint does where a line
ends in a tab, inside a word longer than the line, and in a column of stacked letters.

- tabs: a tab whose next stop stands past the end of the line, alone, twice, beside a space, before a break and at the end
  of a paragraph, under each alignment and in a hanging paragraph; stops of the paragraph's own within the line, at its
  end and past it; the same in the cells of a table.
- long words: one word of 80 letters in boxes of many widths, after short words, in runs of two sizes, with kerned
  letters, digits, an address, hyphens, Hebrew, Arabic and Korean letters, and with breaks allowed inside words.
- stacked letters: columns of Latin, Korean, Japanese and mixed words in text boxes and in cells, under the alignments that
  spread them.

last-tabs holds lines that end in a tab, or begin with one, under each alignment, stops of decimals past the end, and tabs
beside the signs that may not end or open a line; stacked-faces two stacked letters in eight faces and eight sizes.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, E, japanese, korean, paragraph, run, write_decks  # noqa: E402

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
    write_decks(sys.argv[1], {"line-ends": deck, "last-tabs": tabs, "stacked-faces": faces})


if __name__ == "__main__":
    main()
