"""Writes deck.pptx and slides.tsv into <out-dir>: the VRT case testing/vrt/cases/text-setting, the rules the probes of
text read, a few cases of each on a slide of its own.

spread-latin, spread-east-asian and spread-right-to-left hold justified and distributed paragraphs (`justified-text`),
directions and wrapped-directions words read from the left and from the right (`text-directions`), tabs, long-words and
stacked what a line ends in (`line-ends`), mixed-sizes letters of two sizes and faces (`text-metrics`), letter-lines and
bent-letters the lines round letters (`text-outline-width`), and leaning-shadows the shadows of a run
(`effects-and-words`). Paragraphs that fill their lines stand in the cells of tables, which PowerPoint lays out alike
whatever it has laid out before (`justified-text/make_state_decks.py`).

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, E, japanese, korean, paragraph, run, write_deck_alone  # noqa: E402

SPREAD = ("just", "justLow", "dist", "thaiDist")
LATIN = "The quick brown fox jumps over the lazy dog, and then it sleeps in the warm sun."
KOREAN = "모든 국민은 법 앞에 평등하다. 누구든지 성별이나 종교에 의하여 차별을 받지 아니한다."
JAPANESE = "吾輩は猫である。名前はまだ無い。どこで生れたか、とんと見当がつかぬ。"
MIXED = "PowerPoint 2024에서 justify를 쓰면 한글과 English 단어가 함께 놓인 줄이 된다."
ARABIC = "يولد جميع الناس أحرارا متساوين في الكرامة والحقوق وقد وهبوا عقلا وضميرا"
HEBREW = "כל בני האדם נולדו בני חורין ושווים בערכם ובזכויותיהם. כולם חוננו בתבונה"
LANGUAGES = {"e": "en-US", "h": "he-IL", "a": "ar-SA"}
LINE = "one two three four five six seven"
WORD = "Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaft"
RED = '<a:srgbClr val="C00000"/>'
BLUE = '<a:srgbClr val="0000C0"/>'
YELLOW = '<a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill>'
NONE = "<a:noFill/>"


def runs(*parts):
    """A text of runs, each written `h:` (Hebrew), `a:` (Arabic) or `e:` (English) and its characters."""
    return [run(part[2:], lang=LANGUAGES[part[0]]) for part in parts]


DIRECTIONS = [
    runs("e:one בני two"),
    runs("h:בני one חורין"),
    runs("e:one two בני חורין three"),
    runs("a:الناس one في"),
    runs("e:one ", "h:בני ", "e:two"),
    runs("h:בני", "e: one", "h: חורין"),
    runs("h:בני 12 חורין"),
    runs("h:12 בני"),
    runs("e:one 12 בני"),
    runs("h:12 34 בני 56 78"),
    runs("h:בני 12-34 חורין"),
    runs("h:בני 50% חורין"),
    runs("h:בני 12ABC חורין"),
    runs("h:בני, חורין."),
    runs("e:one (בני) two"),
    runs("h:(בני)"),
    runs("e:one!"),
    runs("h:בני!"),
    runs('h:בני "one" חורין'),
    runs("e:one-בני"),
    runs("h:1. בני"),
    runs("e:one <בני> two"),
    runs("h:C++ בני C#"),
    runs("h:בני", "e:, ", "h:חורין"),
]
WRAPPED = [
    runs("h:כל בני האדם one two three four נולדו בני חורין five six בערכם 2024 ובזכויותיהם seven כולם"),
    runs("e:one two three כל בני four five six האדם נולדו seven בני eight nine חורין ten eleven 2024 twelve"),
]
TABS = [
    ("l", paragraph(f"{LINE}\teight nine")),
    ("l", paragraph(f"{LINE}\t\teight nine")),
    ("l", paragraph(f"{LINE}\t eight nine")),
    ("l", paragraph(f"{LINE}\t\neight nine")),
    ("r", paragraph(f"{LINE}\teight nine")),
    ("ctr", paragraph(f"{LINE}\teight nine")),
    ("just", paragraph(f"{LINE}\teight nine ten eleven twelve thirteen fourteen")),
    ("l", paragraph(f"{LINE}\teight nine", marL=36 * E, indent=-36 * E)),
    ("l", paragraph("one\ttwo three four five six seven eight nine", tabs=((300 * E, "l"),))),
    ("l", paragraph("one\ttwo three", tabs=((230 * E, "r"),))),
    ("l", paragraph("one\ttwo three", tabs=((205 * E, "l"),))),
    ("l", paragraph("one\ttwo three four five six seven eight nine ten eleven", tabs=((150 * E, "ctr"),))),
]
LONG = [
    ("l", paragraph(f"and {WORD} and more")),
    ("l", paragraph(run("AVAWATAYTo" * 8, kern=0))),
    ("l", paragraph("https://www.example.com/some/path/to/a/page.html?first=one&second=two&third=three#place")),
    ("l", paragraph("well-known-self-contained-state-of-the-art-thing-with-many-hyphens-in-it")),
    ("l", paragraph(korean("대한민국헌법전문유구한역사와전통에빛나는우리대한국민은"))),
    ("l", paragraph(run(WORD, face="Calibri", size=18))),
]
STACKED = [
    ("l", paragraph("one two three four five six")),
    ("l", paragraph(korean("모든 국민은 법 앞에 평등하다. 누구든지 성별"))),
    ("l", paragraph(japanese("吾輩は猫である。名前はまだ無い。「薄暗い」所でカー"))),
    ("just", paragraph(korean("모든 국민은 법 앞에 평등하다. 누구든지 성별"))),
    ("dist", paragraph(japanese("吾輩は猫である。名前はまだ無い。「薄暗い」所でカー"))),
    ("justLow", paragraph("an internationalization of well-known words")),
]


def meiryo(text, size):
    return run(text, size=size, face="Meiryo", lang="ja-JP")


MIXTURES = [
    paragraph(run("Hx", size=48), meiryo("文字", 16), run(" Hx", size=48), "\n", run("next", size=20)),
    paragraph(meiryo("文字", 48), run("Hx", size=20), "\n", run("next", size=20)),
    paragraph(run("Hx", size=48), run(" ", size=72), run("Hx", size=20), "\n", run("next", size=20)),
    paragraph(run("Hx Hx", size=48, ea="Meiryo"), run(" 文", size=48, ea="Meiryo", lang="ja-JP"), "\n", run("next", size=20)),
    paragraph(run("Hx", size=20), korean("가나", size=40), "\n", run("next", size=20)),
    paragraph(run("Hx", size=40, face="Times New Roman"), korean("가나", size=24), "\n", run("next", size=20)),
]


def line(width, paint=f"<a:solidFill>{RED}</a:solidFill>", more="", attributes=""):
    return f'<a:ln w="{width}"{attributes}>{paint}{more}</a:ln>'


def gradient(angle):
    return (f'<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0">{RED}</a:gs><a:gs pos="100000">{BLUE}</a:gs></a:gsLst>'
            f'<a:lin ang="{angle * 60000}" scaled="0"/></a:gradFill>')


def letters(ln, fill=NONE, size=80, text="Hx", **more):
    return paragraph(run(text, size=size, line=ln, fill=fill, **more))


LINES = [
    letters(line(0)), letters(line(500)), letters(line(9525)), letters(line(12700)), letters(line(25400), YELLOW), letters(line(38100)),
    letters(line(38100, gradient(0))), letters(line(38100, gradient(90)), gradient(0)),
    letters(line(38100, more='<a:prstDash val="dash"/>')), letters(line(38100, more='<a:prstDash val="sysDot"/>')),
    letters(line(76200, attributes=' cmpd="dbl"')), letters(line(76200, more='<a:miter lim="800000"/>')),
    letters(line(38100), YELLOW, u="sng"), letters(line(38100), YELLOW, strike="sngStrike"), letters(line(38100, attributes=' cap="rnd"', more='<a:prstDash val="dash"/>')),
]


def shadow(attributes, distance=0, direction=0):
    return (f'<a:effectLst><a:outerShdw blurRad="0" dist="{round(distance * E)}" dir="{direction * 60000}" {attributes} rotWithShape="0">'
            '<a:srgbClr val="8080FF"/></a:outerShdw></a:effectLst>')


BENT = [
    ("textPlain", letters(line(500), YELLOW, 40)),
    ("textPlain", letters(line(38100, gradient(0)), NONE, 40)),
    ("textArchUp", letters(line(19050), YELLOW, 40, "Hxagon")),
    ("textWave1", letters(line(19050, more='<a:prstDash val="dash"/>'), YELLOW, 40)),
    ("textPlain", letters("", YELLOW, 40, effects=shadow('sy="50000" kx="-1200000" algn="bl"', 8))),
    ("textArchUp", letters("", YELLOW, 40, "Hxagon", effects=shadow('algn="tl"', 10))),
    ("textPlain", letters("", YELLOW, 40, u="sng", strike="sngStrike")),
    ("textPlain", letters("", YELLOW, 40, highlight="00FF00")),
]


def leaning(attributes, distance=0, direction=0, size=60):
    lit = {"fill": "<a:solidFill><a:srgbClr val=\"202020\"/></a:solidFill>", "effects": shadow(attributes, distance, direction)}
    return paragraph(run("a ", size=24), run("Hgx", size=size, **lit), run(" b", size=24))


LEANING = [
    leaning('sy="30000" kx="-1800000" algn="bl"'),
    leaning('sy="50000" kx="1800000" algn="br"'),
    leaning('sx="50000" sy="50000" algn="tl"', 20, 90),
    leaning('sx="103000" sy="103000" algn="ctr"', 3, 45),
    leaning('sy="-60000" algn="bl"'),
    leaning('sy="50000" kx="-1200000" algn="b"', 10, 0, 40),
]


def rows_of(cells, across):
    return [cells[i : i + across] for i in range(0, len(cells), across)]


def main():
    deck = Deck()
    keys = []

    def table(key, cells, across, **more):
        keys.append(key)
        deck.table(key, rows_of([[cell] for cell in cells], across), **more)

    def grid(key, items, **more):
        keys.append(key)
        deck.grid(key, items, **more)

    broken = "one two three\nfour\nfive six seven eight nine ten eleven"
    sizes = paragraph("one two ", run("three four ", size=20), "five six seven eight ", run("nine ten eleven", b=1))
    table("spread-latin", [(algn, p) for p in (paragraph(LATIN), paragraph(broken), sizes) for algn in SPREAD], 4, wide=170, high=115)
    table("spread-east-asian", [(algn, p) for p in (paragraph(korean(KOREAN)), paragraph(japanese(JAPANESE)), paragraph(run(MIXED, ea="Malgun Gothic", lang="ko-KR")))
                                for algn in SPREAD], 4, wide=170, high=120)
    arabic, hebrew = paragraph(run(ARABIC, lang="ar-SA"), rtl=1), paragraph(run(HEBREW, lang="he-IL"), rtl=1)
    table("spread-right-to-left", [(algn, arabic) for algn in ("just", "justLow", "dist", "r")] + [(algn, hebrew) for algn in SPREAD], 4, wide=170, high=120)
    table("directions", [("l", paragraph(*text, **way)) for text in DIRECTIONS for way in ({}, {"rtl": 1})], 4, wide=170, high=28)
    table("wrapped-directions", [(algn, paragraph(*text, **way)) for text in WRAPPED for algn, way in (("l", {}), ("r", {}), ("just", {}), ("r", {"rtl": 1}), ("ctr", {"rtl": 1}))],
          5, high=170)
    table("tabs", TABS, 3, wide=224.4, high=85)
    grid("long-words", LONG, wide=210, high=125)
    table("stacked", STACKED, 3, wide=220, high=180, cell='vert="wordArtVert"')
    grid("mixed-sizes", [("l", p) for p in MIXTURES], wide=230, high=180)
    grid("letter-lines", [("l", p) for p in LINES], wide=130, high=110)
    keys.append("bent-letters")
    deck.add("bent-letters", [
        deck.box(warp, (10 + i % 4 * 178, 20 + i // 4 * 190, 160, 110), "ctr", [p], inside=f'<a:prstTxWarp prst="{warp}"><a:avLst/></a:prstTxWarp><a:noAutofit/>')
        for i, (warp, p) in enumerate(BENT)
    ])
    grid("leaning-shadows", [("l", p) for p in LEANING], wide=225, high=130, gap=8)
    out = sys.argv[1]
    write_deck_alone(out, "deck", deck)
    with open(os.path.join(out, "slides.tsv"), "w") as f:
        f.write("section\tkey\tslide\n" + "".join(f"text-setting\ttext-setting/{key}\t{i + 1}\n" for i, key in enumerate(keys)))


if __name__ == "__main__":
    main()
