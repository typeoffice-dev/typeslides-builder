# Number formats probe

Settles what PowerPoint writes in a chart for a number and the code of a number format (`c:numFmt@formatCode`,
`c:formatCode`, `cx:numFmt@formatCode`): the whole language of ECMA-376 Part 1, 18.8.30 and 18.8.31, the codes outside it,
and which code each place of a chart takes.

| Module | Holds |
| --- | --- |
| `digits`, `sections`, `dates`, `languages`, `signs`, `calendars` | codes of the language, in groups of codes and values |
| `odd` | codes outside the language, and codes of unusual lengths |
| `labels` | the charts those codes stand in: a label a code and value |
| `axes`, `places`, `own`, `extended` | charts that write numbers on axes, in tables, equations and fields, in labels of single points, and in extended charts |
| `chart_xml` | the elements of all of them |

```bash
python3 -I make_decks.py <work-dir>
python3 -I read.py <work-dir> <readings.json>
python3 -I table.py <readings.tsv> <readings.json>
python3 -I charts.py <charts.json> <work-dir> <readings.json>
```

`make_decks.py` writes the decks `tf-<name>.pptx` and `cases.json`, what each chart states. PowerPoint exports each deck
as a PDF, `tf-<name>.ref.pdf` in the same folder (`testing/reference render` writes it), and `read.py` (PyMuPDF) reads the
words of every chart from it, with the gaps between them and their colours. TypeCORE holds what the other two write in its own
`testing/powerpoint-probes/number-formats`, and its tests compare every word of them:

| File | Holds | Compared by |
| --- | --- | --- |
| `readings.tsv` | 2265 codes and the 15462 words their values had | `number_format::tests` of `typecore-data` |
| `charts.json` | 744 charts and their 3357 words | `chart::tests::numbers` and `chart::chartex::tests::numbers` of `typecore-render` |

| Deck | What it states |
| --- | --- |
| `digits-1`, `digits-2` | places, groups, scales, percent, powers of ten, fractions, text, `_x`, `*x`, `@`, `General` |
| `sections`, `signs` | one to four sections, conditions, colours, the minus of a section |
| `dates`, `counts` | days and times in both date systems, `[h]`, `[m]`, `[s]`, decimals of a second |
| `languages`, `names`, `calendars`, `east` | locales with their names, calendars and numerals, `[DBNumN]`, the forms of a region |
| `odd-letters`, `odd-brackets`, `odd-marks`, `odd-lengths`, `odd-limits` | what is refused, and how long a code may be |
| `axes`, `axes-general`, `bands` | value, category and date axes; the bands of a surface |
| `places`, `places-coloured` | data tables, trendlines, fields, percentages, names, sizes, codes at several levels |
| `own-labels` | labels of single points beside those of their series |
| `extended`, `extended-refused`, `extended-empty` | columns, bins, a waterfall, a funnel, boxes, a treemap and a sunburst |

## What the readings hang on

PowerPoint 16.114 (build 16.114.26101123) for Mac, macOS 26.6, on a machine whose region and interface are Korean. The texts
of the decks are `en-US`.

- **Not on the language of the text**, nor on `c:lang`: labels in nine languages, and in a chart of another one, drew alike.
- **On the region of the machine**: what parts a date (`/` is drawn as `.`); `m/d/yyyy`, `m/d/yy`, `m-d-yy`, `m/d/yy h:mm`, `d-mmm-yy`,
  `d-mmm`, `mmm-yy`, `h:mm AM/PM` and `h:mm:ss AM/PM` where they are the whole code (`2024.3.5`, `9:05 오전`); `[$-F800]` and
  `[$-F400]`; the names `aaa` and `aaaa` write; the numerals of `[DBNumN]` without a locale; the names of the Hebrew months. Only the
  forms of Korea are measured. For every other region the reader of `typecore-data` writes the forms of the United States, for
  Japan, China and Taiwan with their own names and numerals.
- **On the interface**: names PowerPoint gives, such as `계열1` of a series without a name.
- **On neither**: months, days and `AM/PM` without a locale, which are English.

PowerPoint takes some 240 codes in a presentation and writes the numbers of every later one by `General`, so the codes are
spread over decks of fewer.

## What a code writes

**Refusal.** A part that is not read refuses the whole code, and the number is written by the `General` of its place. Refused
are: more than four sections, places in the fourth, a condition in the third; two `%`, a fraction beside a point or a second
fraction; places, `%`, `@` or a power of ten beside a part of a date; `E` without a sign or without places; an open quote or
bracket, and `\\`, `_` or `*` at the end; brackets of no meaning (`[foo]`, `[Color57]`, `[y]`); `General` twice or beside
places; the letters `b`, `d`, `e`, `g`, `h`, `m`, `n`, `s` and `y` in text without quotes where they write no date (`0 kg`, `0 units`,
`0 USD`), `n` everywhere. Any other letter stands for itself. A code holds at most 120 to 149 characters of text in quotes, 80 to 83
without, five to nine dates.

**Places.** `0` writes a zero, `?` a blank and `#` nothing where the number has no digit. The digits left over stand at the first
place, text between places stays between its digits. A number is taken by fifteen significant digits and rounded half away from
zero. A comma between places groups by three; commas behind the last place divide by a thousand each; other commas stand for
themselves or are dropped. `%` multiplies by a hundred wherever it stands. `_x` is one blank whatever `x` is, `*x` is nothing.

**Powers of ten.** The exponent is a multiple of the count of whole places. Zero fills every whole place.

**Fractions.** The last convergent of the continued fraction, in doubles, whose denominator has no more digits than the code
has places; over a stated denominator the nearest, half up. Where nothing is left over, `?` leaves blanks in the width of the
fraction, `#` leaves nothing.

**Sections.** One section is for all numbers, the second for those below zero, the third for zero. `-` stands before all else, but
not in a section only numbers below zero reach, and not where nothing but zeros are left: such a number is written without its
minus, by the section it then belongs to. A value no condition holds for is written by `General`, or by nothing where a
section for text stands behind.

**Dates.** A serial number is rounded once, to the smallest part the code shows, and then taken apart. 0 is `1900-01-00`, 60 is
`1900-02-29`; with 1904 dates 0 is 1 January 1904. `m` means minutes behind an hour or a second and before a second. Numbers below
zero and behind 9999-12-31 write nothing. `c:date1904` left out counts from 1904, as one that states 1 does.

**Locales.** `[$text-locale]` writes its text and names a language, and in the two bytes above it a calendar and numerals. The
names of 68 languages are read, with the form of a month beside its day where the language has one (`[$-FC19]`).

## Which code a place takes

A `c:numFmt` is stated only where `sourceLinked` is 0: left out it is 1. *The cells* are those of the cache: a point's own
`c:pt@formatCode`, else the `c:formatCode` of the cache, else `General`. An empty code that is stated writes nothing, and `-` for a
number below zero.

| Place | Code | Colour of the section | Room of `General` |
| --- | --- | --- | --- |
| value axis, both axes of a scatter, radar | stated; `0%` on an axis stacked to 100%; the cells' of the first value | drawn, over a stated colour too | 9 characters with the minus |
| category axis | stated, for all; else each name by its cell | none | 11 |
| date axis | stated, else that of the cache | none | 11 |
| data table | each value by its cell | none | 11 with the minus |
| label, value, x or size | stated, else the cells'; the cells' where the label shows a share too | drawn on the whole label where it shows the value without a field | 11 |
| label, share | stated; `0%` where that is `General`, linked, left out or refused | none | |
| label, name | by its cell | none | 11 |
| trendline | the code of its label, linked or not | none | 6 |
| extended chart: labels, value axis, treemap | the code of its element, linked or not, else the cells' | none | 11 |
| extended chart: bins | that of the category axis, else the cells' | none | 11 |

- **A label that leaves a part out shows it**, the share too.
- **The label of one point** (`c:dLbl`) that states neither a format, a shape nor a text of its own takes all three from its
  series; one that states any of them takes none, and is drawn in the text of the chart.
- **A date axis** follows a code that writes a day, a month, a year or an era. `mm:ss` and `h:mm` give an axis of names. A label over
  it writes the first day of its slot.
- **A trendline** writes the magnitude of each coefficient by the code and the signs itself. R² stands on a line of its own,
  centred below the equation. The words end 9 pt before the end of the curve, the middle of both lines at that height; near the
  bottom of the plot they stand on it, and one wider than its room starts 3 pt from the edge of the frame.
- **Ticks** keep their digits however small the unit: `1.235E-09`.
- **An aggregated column** (`cx:aggregation`) whose sum is below zero is not drawn.
- **A surface** names its bands in the legend by the code of the value axis: `2.0a-4.0a`.

## What differs

The words of these are written otherwise by TypeCORE; its tests set them aside by name.

- The lunisolar calendars (locales with the calendar bytes 0E, 0F and 11 to 13) write their days in the Gregorian calendar.
- Hebrew months stand in Hebrew. On this machine PowerPoint names them in Korean.
- The Hebrew and the Persian calendar are counted by their rules up to 9999-12-31, where PowerPoint is some days off.
- `# ?/08`, `[$-F419]d mmmm yyyy` and codes of more than 255 characters: PowerPoint draws the 8 as a blank, letters that are not those of the
  month, and the number.
- The letters of Hindi, Bengali, Tamil, Telugu, Marathi, Nepali, Sinhala, Khmer and Lao stand in a page as shapes that name no
  character, so the names of these languages are not read; they are written in English.
- An R² of 1 written to its last digits is what the sums behind it leave there (`1.0000000000596`).
- Words that stand elsewhere: a name on an axis as wide as its room is cut a point sooner, a typed text in a box too narrow for
  it is broken within a word, the label of a waterfall's column that ends past the axis stands inside the column, a funnel has no
  labels, and the bands of a surface are its series in the legend.
