"""Writes text-directions.pptx, direction-languages.pptx, more-languages.pptx and cases.json into <out-dir>: where PowerPoint
puts the parts of a line whose words are read from the left and from the right, and the spaces, digits, signs and brackets
between them.

The first slides of text-directions hold a table, each text of which stands in two cells side by side, in a paragraph that states no
direction and in one of `rtl="1"`, both `algn="l"`. The texts are Hebrew and Arabic words among Latin ones, in one run and
in runs of their own, with the space between two words in either's run or in one of its own; then digits, signs, brackets,
marks, tabs and East Asian words among them. Then the same first texts in text boxes, lines that end in spaces under
each alignment, and paragraphs that wrap, in cells and in text boxes.

direction-languages holds, in such a table, runs whose language and whose letters are read from different sides, runs of
digits, signs and spaces in each language, and runs that state no language; then lines in columns of a width that is no
whole point, and words set along a preset warp. more-languages holds a few of the texts in runs of nine more languages, and
runs that state `a:rtl`.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, korean, paragraph, run, write_decks  # noqa: E402

LANGUAGES = {"e": "en-US", "h": "he-IL", "a": "ar-SA", "k": "ko-KR", "n": None}


def runs(*parts):
    """A text of runs, each written `h:` (Hebrew), `a:` (Arabic), `e:` (English), `k:` (Korean) or `n:` (no language) and its characters."""
    return [run(part[2:], lang=LANGUAGES[part[0]]) for part in parts]


SPACES = [
    runs("e:one בני two"),
    runs("h:בני one חורין"),
    runs("e:one two בני חורין three"),
    runs("h:בני חורין one two שווים"),
    runs("e:one  בני  two"),
    runs("h:בני  one  חורין"),
    runs("e:one الناس two"),
    runs("a:الناس one في"),
    runs("e:one ", "h:בני ", "e:two"),
    runs("e:one", "h: בני", "e: two"),
    runs("h:בני ", "e:one ", "h:חורין"),
    runs("h:בני", "e: one", "h: חורין"),
    runs("e:one", "e: ", "h:בני", "h: ", "e:two"),
    runs("h:בני", "h: ", "e:one", "e: ", "h:חורין"),
]
OTHERS = [
    # Digits.
    runs("h:בני 12 חורין"),
    runs("h:12 בני"),
    runs("h:בני 12"),
    runs("e:one 12 בני"),
    runs("h:בני 12 one"),
    runs("a:الناس 12 في"),
    runs("a:الناس ٣٤ في"),
    runs("e:one ٣٤ two"),
    runs("h:12 34 בני 56 78"),
    runs("h:בני 12 34 חורין"),
    runs("h:בני ", "e:12", "h: חורין"),
    runs("h:בני 12 one 34 חורין"),
    # Digits with signs.
    runs("h:בני 12-34 חורין"),
    runs("h:בני 1,234.5 חורין"),
    runs("h:בני 50% חורין"),
    runs("h:בני $20 חורין"),
    runs("h:בני 12/30/2026 חורין"),
    runs("h:בני 10:45 חורין"),
    runs("h:בני +5 -3 חורין"),
    runs("a:الناس 12-34 في"),
    runs("a:الناس 50% في"),
    runs("a:الناس ٣٤-٥٦ في"),
    runs("a:الناس ٣٤,٥ في"),
    runs("h:ABC-12 בני"),
    runs("h:בני ABC-12 חורין"),
    runs("h:בני 12ABC חורין"),
    runs("h:א12 ב34"),
    runs("e:one12 בני34"),
    # Marks and brackets.
    runs("h:בני, חורין."),
    runs("e:one (בני) two"),
    runs("h:בני (one) חורין"),
    runs("h:(בני)"),
    runs("e:(one)"),
    runs("h:בני!"),
    runs("e:one!"),
    runs("e:one: בני."),
    runs('h:"בני" two'),
    runs('h:בני "one" חורין'),
    runs("e:one/בני"),
    runs("h:בני/one"),
    runs("e:one-בני"),
    runs("h:בני-one"),
    runs("e:[one] בני"),
    runs("h:בני [חורין] one"),
    runs("h:בני..."),
    runs("h:- בני"),
    runs("e:- one"),
    runs("e:one, בני, two."),
    runs("h:בני, one, חורין."),
    runs("e:one. בני. two."),
    runs("h:1. בני"),
    runs("e:(12)"),
    runs("e:12."),
    runs("e:..."),
    runs("e:one <בני> two"),
    runs("h:בני · one · חורין"),
    runs("h:בני – one – חורין"),
    runs("e:one & בני"),
    runs("h:C++ בני C#"),
    runs('h:הוא "one, בני!" חורין'),
    runs("h:בני (one, two) חורין"),
    runs("e:one (", "h:בני", "e:) two"),
    runs("h:בני", "e:, ", "h:חורין"),
    # Marks of direction, which draw nothing.
    runs("e:one!\u200f בני"),
    runs("h:בני!\u200e one"),
    # Tabs.
    runs("e:one\tבני\ttwo"),
    runs("h:בני\tone\tחורין"),
    runs("h:בני\t12"),
    # East Asian words.
    [korean("가나 "), *runs("h:בני "), korean("다라")],
    [*runs("h:בני "), korean("가나 "), *runs("h:חורין")],
    [run("가나 בני 다라", ea="Malgun Gothic", lang="ko-KR")],
]
ENDS = [
    runs("e:one two   "),
    runs("h:בני חורין   "),
    runs("h:בני one   "),
    runs("e:one בני   "),
    runs("e:one", "h:   "),
    runs("h:בני", "e:   "),
    runs("e:   one two"),
    runs("h:   בני חורין"),
    runs("h:בני 12   "),
    runs("h:בני.   "),
]
WRAPPED = [
    runs("h:כל בני האדם one two three four נולדו בני חורין five six בערכם 2024 ובזכויותיהם seven כולם"),
    runs("e:one two three כל בני four five six האדם נולדו seven בני eight nine חורין ten eleven 2024 twelve"),
    runs("a:يولد جميع الناس ", "e:one two three four ", "a:أحرارا متساوين في ", "e:five six ", "a:الكرامة 2024 والحقوق ", "e:seven"),
]
LANGUAGE_TEXTS = [
    # Letters read from one side in a run of a language read from the other.
    runs("e:בני חורין!"),
    runs("e:!בני חורין"),
    runs("h:one two!"),
    runs("h:!one two"),
    runs("a:one two!"),
    runs("h:הוא", "h: one two!"),
    # More letters of the one side, the first of the other.
    runs("h:one two three בני!"),
    runs("h:!בני one two three"),
    runs("h:!one two three בני"),
    runs("e:בני חורין one!"),
    runs("e:!one בני חורין שווים"),
    runs("e:!בני חורין שווים one"),
    # No language.
    runs("n:בני חורין!"),
    runs("n:!one two"),
    runs("n:one two בני!"),
    runs("n:!בני one two three"),
    runs("n:one בני חורין!"),
    # Digits and signs alone.
    runs("h:12!"),
    runs("h:(12)"),
    runs("n:(12)"),
    runs("h:..."),
    runs("h:- 12"),
    # Digits, signs and spaces in a run of their own among words.
    runs("e:one", "h: 12 ", "e:two"),
    runs("e:one", "h:, ", "e:two"),
    runs("e:one", "h: ", "e:two"),
    runs("h:בני", "e: 12 ", "h:חורין"),
    runs("h:בני", "n:, ", "h:חורין"),
    runs("h:בני", "k:, ", "h:חורין"),
    runs("h:בני", "k: 12 ", "h:חורין"),
    runs("e:one", "n: ", "h:בני"),
    runs("e:one", "k: ", "h:בני"),
    runs("e:one", "h: 12"),
    runs("h:בני", "e: 12"),
    runs("h:בני ", "h:12"),
    runs("e:one ", "h:12", "h: בני"),
    # Runs of a language that is written in neither.
    runs("k:one בני two"),
    runs("k:!בני חורין!"),
    runs("k:!one two!"),
    runs("k:בני 12"),
    runs("k:(בני)"),
]
WARPED = [
    runs("h:בני חורין"),
    runs("a:الناس في"),
    runs("e:one בני two"),
    runs("h:בני one 12"),
]
MORE_LANGUAGES = ("ja-JP", "zh-CN", "zh-TW", "th-TH", "hi-IN", "fa-IR", "ur-PK", "de-DE", "ru-RU")
SHORT_TEXTS = ("one בני two", "!בני חורין!", "(בני) 12", "בני 12 one", "12 בני")
STATED = [run(text, lang=lang, rtl=way) for lang in ("en-US", "he-IL") for text in ("one two!", "בני חורין!", "one בני two", "12 one (בני)") for way in (0, 1)]
# Widths of a column, in points.
FRACTIONS = (120, 120.1, 120.25, 120.4, 120.5, 120.6, 120.75, 120.9, 121)
# The direction and the alignment of the columns of a wrapped text.
WAYS = [(None, "l"), (None, "r"), (None, "ctr"), (None, "just"), (None, None), (1, "l"), (1, "r"), (1, "ctr"), (1, "just"), (1, None)]


def directed(text, rtl):
    return paragraph(*text) if rtl is None else paragraph(*text, rtl=rtl)


def rows_of(cells, across):
    return [cells[i : i + across] for i in range(0, len(cells), across)]


def main():
    deck = Deck()
    pairs = [[("l", directed(text, rtl))] for text in SPACES + OTHERS for rtl in (None, 1)]
    pairs += [[("l", paragraph(""))]] * (-len(pairs) % 4)
    for i in range(0, len(pairs), 56):
        deck.table("words of two directions", rows_of(pairs[i : i + 56], 4), wide=170, high=26)
    deck.grid("words of two directions, boxes", [("l", directed(text, rtl)) for text in SPACES + OTHERS[:14] for rtl in (None, 1)], wide=170, high=22)
    ends = [[(algn, directed(text, rtl))] for text in ENDS for rtl in (None, 1) for algn in ("l", "r", "ctr", "just")]
    deck.table("spaces at the ends", rows_of(ends[:40], 4), wide=170, high=36)
    deck.table("spaces at the ends", rows_of(ends[40:], 4), wide=170, high=36)
    deck.grid("spaces at the ends, boxes", [cell[0] for cell in ends[:56]], wide=170, high=22)
    for text in WRAPPED:
        deck.table("wrapped", rows_of([[(algn, directed(text, rtl))] for rtl, algn in WAYS], 5), high=180)
        deck.grid("wrapped, boxes", [(algn, directed(text, rtl)) for rtl, algn in WAYS], wide=121.5, high=180)
    languages = Deck()
    pairs = [[("l", directed(text, rtl))] for text in LANGUAGE_TEXTS for rtl in (None, 1)]
    for i in range(0, len(pairs), 56):
        languages.table("languages", rows_of(pairs[i : i + 56], 4), wide=170, high=26)
    columns = [(width, rtl, algn) for rtl in (None, 1) for algn in ("l", "r", "ctr") for width in FRACTIONS]
    languages.add("columns of a fraction", [
        languages.box("columns of a fraction", (5 + i % 5 * 140, 5 + i // 5 * 30, width, 24), algn, [directed(runs("e:one two"), rtl)])
        for i, (width, rtl, algn) in enumerate(columns)
    ])
    languages.table("columns of a fraction", [[[("r", directed(runs("e:one two"), 1))]] for _ in range(3)], wide=134.9, high=26)
    for shape in ("textPlain", "textArchUp"):
        languages.grid(f"warped, {shape}", [("l", directed(text, rtl)) for text in WARPED for rtl in (None, 1)], wide=230, high=100,
                       inside=f'<a:prstTxWarp prst="{shape}"><a:avLst/></a:prstTxWarp><a:noAutofit/>')
    more = Deck()
    texts = [[run(text, lang=lang)] for lang in MORE_LANGUAGES for text in SHORT_TEXTS] + [[piece] for piece in STATED]
    pairs = [[("l", directed(text, rtl))] for text in texts for rtl in (None, 1)]
    pairs += [[("l", paragraph(""))]] * (-len(pairs) % 4)
    for i in range(0, len(pairs), 56):
        more.table("more languages", rows_of(pairs[i : i + 56], 4), wide=170, high=26)
    write_decks(sys.argv[1], {"text-directions": deck, "direction-languages": languages, "more-languages": more})


if __name__ == "__main__":
    main()
