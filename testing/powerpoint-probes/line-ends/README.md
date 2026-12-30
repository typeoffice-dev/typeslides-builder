# Line ends probe

Settles what PowerPoint does where a line ends in a tab, inside a word longer than the line, and in a column of stacked
letters.

```bash
python3 -I make_deck.py <out-dir>       # the decks below and cases.json
# PowerPoint saves each deck as <pdf-dir>/<deck>.pdf
python3 ../letter_places.py <out-dir>/cases.json <pdf-dir> readings.json
```

| Deck | Holds |
| --- | --- |
| `line-ends` | 16 slides. A tab whose next stop stands past the end of the line, under each alignment, and stops of the paragraph's own within the line, at its end and past it, in boxes of 210 and 216 pt and in cells; a word of 80 letters in 22 boxes from 90 to 213 pt wide; long words after short ones, in runs of two sizes, with kerned letters, digits, an address, hyphens, Hebrew, Arabic and Korean letters, with breaks allowed inside words; columns of stacked Latin, Korean, Japanese and mixed words in boxes and in cells |
| `last-tabs` | 21 lines that end or begin in a tab, in boxes and in cells: under each alignment, before a break, at stops of decimals past the end, beside the marks that may not end or open a line |
| `decimal-stops` | 4 slides. Twenty words, numbers and dates at a stop of decimals within the line and near its end; tabs after tabs whose stops align their words to the right, by the middle and by the decimal point; such a tab at the end of a paragraph |
| `stacked-faces` | two stacked letters in eight faces and eight sizes, from two heights |
| `stacked-letters` | 9 slides. A narrow, a wide and a narrow letter and one of the face's own script in the same faces and sizes; each of 86 signs between two letters; letters of two sizes and faces, raised and lowered ones, Korean, Japanese, Thai, Arabic, Hebrew and Hindi words, tabs, bullets and indents |

`readings.json` holds each box and cell as it is stated with where its letters stand: the baseline, the letters and the
places of each line, or the places of the letters alone for a stacked body. `crates/typeslides-text/tests/letters_probe`
lays out again every one that runs across the page.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6. Boxes and cells of one width are laid out alike.

### Tabs

- A line may break before a tab and never after one, so a tab and the word after it stand on one line; a tab before a space
  or another tab stands alone. Japanese words follow a tab by their first letter and break after it as they do elsewhere.
- A tab whose stop stands past the end of the line opens the next line, from which its stop is counted again; a stop at the
  end itself is within the line. A tab and a word that do not fit a line of their own break inside the word, the tab
  counted as its first letter, so a line can hold a tab alone.
- At a stop past the end of the line that aligns its words to the right, by the middle or by their decimal point, the words
  end at the end of the line. The tab gives up its width to the words after it, as many as fit the line with the tab at
  no width.
- A stop of decimals takes the first decimal point after the tab, a digit before it or none (`12345.5`, `.5`, `one. two`,
  `a.b.c`), or the end of the first number where that comes first (`12 34.5`, `12:30`, `$1,234 two`, `12% two`, `5 5 5.5`);
  the separators of thousands belong to a number and a space does not. Words without either end at the stop.
- Of two tabs in a row of such stops the first one is settled by the words up to the second, and the second starts from
  where they end: `one⇥two⇥three` at 100 pt aligned to the right ends `two` there and stands `three` at the next default
  stop. A tab whose stop its line has passed goes to the next one.
- The rules on the marks that may not end or open a line (`p:kinsoku`) do not look across a tab: an opening bracket may end
  a line before one, and a full stop may open a line after one.
- A tab at the end of a paragraph, or before a break, counts in the width its line is aligned by where its stop is within
  the line; the spaces after it do not. A tab at the start of a line counts as well.
- `just` fills a line from its last tab on.

### Words longer than the line

A word that fits no line starts one of its own and is broken at the letter where its width, kerning and tracking
included, passes the width of the line; what follows it stands after its last piece. The end of a run changes nothing.
Digits and addresses break at any letter, not at `/`, `?`, `=` or `.`; a hyphen is a place to break. `latinLnBrk="1"` breaks
Latin words at any letter, and Korean words without spaces break at any letter under `eaLnBrk="0"` too, as do Hebrew and
Arabic ones, of a letter's width as it is joined.

### Stacked letters (`wordArtVert`)

- A column is a line of the text: it ends where a line may be broken, between words, inside one that fits no column of its
  own, by the marks that may not end or open a line, with a closing mark hanging past its foot. Korean words are kept
  whole whatever `eaLnBrk` says, Japanese ones break between letters. A break opens a column, an empty line one of its own.
  Each space takes a letter's height; one a column ends in opens no column.
- The height of a letter's cell is 7/6 of its face's line, the larger of the single line and of the `hhea` ascender,
  descender and line gap less 0.1 em, not rounded. A bracket `(` or `)` lies on its side and takes its own width.
- The first letter of a column stands a whole number of points below the top of the text, and each letter a whole number of
  points from the column's edge.
- The alignments that fill a line fill a column by the same rule: `just`, `justLow` and `thaiDist` every column but the
  paragraph's last, `dist` the last too, between the letters or at the spaces as `../justified-text` says.
