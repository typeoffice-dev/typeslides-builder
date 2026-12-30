"""Writes the table of codes, values and words the test of the reader holds, from what read.py read.

Usage: python3 -I table.py <table.tsv> <readings.json> ...

A group is a line `== <name>\t<date system>\t<value> ...`, then a line a code: the code and the words of each value. A blank is
written as `␣`, a tab as `␉`, the colour of words that are not black behind them as `{#RRGGBB}`, and `~` where the page gives no
words that can be read back: a label that is not found, letters of a script the page draws by shapes, a label of more than
one line.

A page tells which shapes it draws. Characters that share one are written as the character the code asks for: the digits of
Persian and Urdu that look like those of Arabic, and the Kazakh letter that looks like one of the phonetic alphabet.
"""

import json
import re
import sys
import unicodedata

# The width of a blank in hundredths of the size, that of the narrow one French and Spanish write, and the least of a tab.
BLANK, NARROW, TAB = 27.8, 20, 400
UNREAD = "~"
# Scripts whose letters a page holds as the shapes they take beside each other.
SCRIPTS_BY_SHAPE = ("ARABIC LETTER", "HEBREW", "DEVANAGARI", "BENGALI", "TAMIL", "TELUGU", "SINHALA", "KHMER", "LAO")
ARABIC_DIGITS = re.compile("[\u0660-\u0669\u06f0-\u06f9]")
PERSIAN_NUMERALS = re.compile(r"\[\$-3[0-9A-Fa-f]{6}\]")
PERSIAN = {0x660 + digit: 0x6F0 + digit for digit in range(10)}
# A label of so large a number is wider than its slide.
LARGEST = 1e300


def shared_shapes(code, words):
    """The words with the characters the code asks for in place of those that look the same."""
    if re.search("[\u0400-\u04ff]", words):
        words = words.replace("\u0259", "\u04d9")
    return words.translate(PERSIAN) if PERSIAN_NUMERALS.search(code) else words


def plain(code, value, words):
    """The words of `code` with the gaps in them as blanks, or none where the page does not tell."""
    if words is None or "|n|" in words or "\ufffd" in words or abs(float(value)) > LARGEST:
        return None
    if "<0>" in code:
        # The number stands between the signs a gap is marked by.
        return words

    def gap(mark):
        width = int(mark.group(1))
        if width == NARROW:
            return "\u202f"
        if "\t" in code and width >= TAB:
            return "\t"
        return " " * round(width / BLANK) if width > 0 else ""

    words = shared_shapes(code, re.sub(r"<(-?\d+)>", gap, words))
    if any(unicodedata.name(c, "").startswith(SCRIPTS_BY_SHAPE) and not c.isdigit() for c in words):
        return None
    if " " in words and ARABIC_DIGITS.search(words):
        # Blanks beside digits written from the right stand elsewhere on the page than in the words.
        return None
    return words


def main():
    out, readings = sys.argv[1], sys.argv[2:]
    lines, codes, words_read = [], 0, 0
    for path in readings:
        with open(path, encoding="utf-8") as file:
            decks = json.load(file)
        for deck, groups in decks.items():
            if not isinstance(groups, dict):
                continue
            for name, group in groups.items():
                look = group["look"]
                values, held = [], {}
                for code, value, words, *colour in group["rows"]:
                    if value not in values:
                        values.append(value)
                    words = plain(code, value, words)
                    if words is not None and colour:
                        words += "{#" + colour[0] + "}"
                    held.setdefault(code, {})[value] = words
                system = "1900" if look.get("date1904", "0") == "0" else "1904"
                lines.append("\t".join([f"== {deck}, {name}", system, *values]))
                for code, words in held.items():
                    cells = [words.get(value) for value in values]
                    if all(cell is None for cell in cells):
                        continue
                    codes += 1
                    words_read += sum(cell is not None for cell in cells)
                    cells = [UNREAD if cell is None else cell for cell in cells]
                    cells = [cell.replace(" ", "␣").replace("\t", "␉") for cell in cells]
                    lines.append("\t".join([code.replace("\t", "␉"), *cells]))
    with open(out, "w", encoding="utf-8") as file:
        file.write("\n".join(lines) + "\n")
    print(f"{codes} codes, {words_read} words")


main()
