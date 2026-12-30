# Justified text probe

Settles where PowerPoint puts the room of the lines of a paragraph that fills its column (`a:pPr@algn` `just`, `justLow`,
`dist`, `thaiDist`): which lines are filled, between which letters the room goes and in which shares, in every script
and in every kind of body.

```bash
python3 -I make_deck.py <out-dir>                      # justified-{text,cells,words}.pptx and cases.json
# PowerPoint saves each deck as <pdf-dir>/<deck>.pdf
python3 ../letter_places.py <out-dir>/cases.json <pdf-dir> readings.json
python3 -I make_state_decks.py <out-dir>               # the decks of 「Two ways of laying out a deck」
```

| Deck | Holds |
| --- | --- |
| `justified-text` | 52 slides, a text each, in six boxes of 210 x 180 pt: `l`, which gives every letter its natural place and the lines their breaks, the four alignments, and `just` in a paragraph of the other direction. Latin, Korean, Japanese, Chinese, Thai, Arabic, Hebrew and Hindi words, alone and mixed; runs of spaces, tabs, breaks, no-break spaces, other sizes and faces, lines of one word and of one letter; bullets, indents, insets, columns, shrunk, turned, upright and stacked bodies, text that does not wrap, centred blocks, warps, equations |
| `justified-cells` | 12 slides of tables: the same questions in cells, words under other languages than their own, and lines of the runs of two languages |
| `justified-words` | 8 slides of tables: 230 Arabic, Persian and Urdu words, a word a line, `l` beside `justLow`; equations beside letters |

`readings.json` holds each box and cell as it is stated with the baseline, the letters and the places of each of its lines.
`crates/typeslides-text/tests/letters_probe` lays out again every one that runs across the page.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6. Every place below is met within 0.02 pt beside the grid of the PDF.

**The lines.** The breaks are those of `l`. `just`, `justLow` and `thaiDist` fill every line but the paragraph's last, those a
break ends and the one before an empty last line among them; `dist` fills the last line too. A body that does not wrap
fills none. A line with nothing to widen stays at its start where its width broke it, and stands in the middle of its
column where a break ended it or where it is the last of a `dist` paragraph. A line with a tab is filled after its last
tab alone, and stays as it is where nothing after it widens.

**The room.** The column less the start of the line and the natural width of its words, the tracking after the last
letter included and the spaces it ends in left out. A closing mark that hangs starts at the column's end, so its width is
added to the room and the letter before it widens as well. `justLow` and `thaiDist` hang no marks.

**`just` and `dist`.** Each space (U+0020, U+00A0) is first widened to half an em, where it is not as wide already; what is
left goes in one share to every space and every letter that widens, the last letter of the line never among them. Where
the room does not reach that far, no letter widens and each space ends the same amount under half an em, none under its
own width. A space of another kind (U+2002, U+2003, U+2009, U+3000, U+200B) is a letter.

- `dist` widens every letter but those of Thai, Devanagari, Arabic and Hebrew and those before one.
- `just` widens a letter whose run's language is Korean, Japanese or Chinese, or whose next letter's run's is: Latin
  letters and digits of such a run widen too, and Korean letters under English do not.
- An equation among words is one letter.

**`justLow` and `thaiDist`.** The room goes to the spaces (U+0020 alone) in proportion to their own widths, none to the
spaces within a stretch of Thai, Devanagari, Hebrew or Arabic. Where a line of `thaiDist` has no other space, every
letter of Thai, Devanagari and Hebrew but the last of the line widens alike, a Hebrew one with a kashida (U+0640) after
it, whatever stands there next. A letter here is a glyph that advances, the vowel sign beside a consonant too; in
Devanagari a sign that stands over or under its letter is one as well, in Thai it is not.
In Arabic both draw words out by kashidas:

- each word is drawn out at one of its joins. The room is shared in proportion to the widths of one kashida for each word and
  of the spaces that widen; where it holds less than that, the words take one kashida each, from the last of the line on,
  while it lasts, and the spaces share the rest, the Arabic ones too;
- the join is the last of the first of these kinds a word holds: after a kashida of its own; after an initial or medial
  seen, sheen, sad or dad; before a final teh marbuta, heh, dal or thal; before a final beh, teh, theh or peh; before a
  final alef, tah, zah, lam, kaf or gaf; before a final waw, ain, ghain, feh or qaf; before a final reh, zain, jeh or
  yeh; before a medial beh, teh, theh, noon, yeh or peh; any other. A lam and the alef after it are never parted
  (230 words, 414 readings, all met).

**The bodies.** Bullets, indents, insets, columns, a shrunk body (its room is that of the shrunk words), a turned one and
those of `vert`, `vert270` and `eaVert` are filled alike, as are cells. Under `anchorCtr` a body with a filled line is as
wide as its column. In a stacked body a column is a line and its letters widen as the letters of a line do
(`../line-ends`). On a warp that bends a block of words (`textPlain`, `textWave1`) a `dist` line is spread over the
width of the box and bent then; on one along a path (`textArchUp`) no alignment spreads the words.

### Two ways of laying out a deck

The boxes of one deck are not all laid out by one rule. A box whose Arial letters hold a combining mark (「cafe」 with
U+0301) is laid out in another way, and so are boxes after it in the same deck: PowerPoint sets boxes in eight states in
turn, and such letters turn the state they are set in. `make_state_decks.py` writes readers before and after a slide of each
of eight texts; the marks alone turn them, Calibri, ligatures, Korean letters and cells do not. A box of Cambria letters
is laid out in that way itself and turns none. A table's cells, and every box drawn in the window, are laid out by the
rules above, whatever stands before them.

In the other way no mark hangs, `just` and `dist` widen the spaces alone, a line without one stays as it is (in the middle
where it is the last of `dist`), `justLow` leaves Latin words as they are, and `thaiDist` widens every letter of every line
but the last alike. The rules above are the ones the renderer follows: they are what PowerPoint shows on the screen.
