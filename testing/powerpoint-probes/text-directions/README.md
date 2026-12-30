# Text directions probe

Settles where PowerPoint puts the parts of a line whose words are read from the left and from the right (`a:pPr@rtl`,
`a:rPr@lang`), and the spaces, digits, signs and brackets between them.

```bash
python3 -I make_deck.py <out-dir>       # the decks below and cases.json
# PowerPoint saves each deck as <pdf-dir>/<deck>.pdf
python3 ../letter_places.py <out-dir>/cases.json <pdf-dir> readings.json
```

| Deck | Holds |
| --- | --- |
| `text-directions` | 14 slides. 85 texts, each in a paragraph that states no direction and in one of `rtl="1"`: Hebrew and Arabic words among Latin ones, in one run and in runs of their own, digits, signs, brackets, marks, tabs and Korean words among them, in cells and in text boxes; ten texts that begin or end in spaces, under each alignment; three texts that wrap |
| `direction-languages` | 6 slides. Runs whose language is read from the other side than their letters, runs of digits, signs and spaces in each language, runs that state none; one line in columns of a width that is no whole point; words set along a preset warp |
| `more-languages` | 3 slides. Five texts in runs of nine more languages, and runs in English and Hebrew that state `a:rPr/a:rtl` as 0 and as 1 |

`readings.json` holds each box and cell as it is stated with the baseline, the letters and the places of each of its lines.
`crates/typeslides-text/tests/letters_probe` lays out again every one that runs across the page.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6. Text boxes and cells order their words alike.

**A line is a row of stretches, each read from one side.** The direction of the paragraph orders the stretches and nothing
else: from the left without `rtl`, whatever the first letter is, from the right under `rtl="1"`.

**What a stretch is.** Each run is read by itself, before its lines are broken, and neighbouring stretches of one direction
are one whatever runs they come from:

- a letter is read from its own side. A run in a language read from the right (`he-IL`, `ar-SA`, `fa-IR`, `ur-PK`) is a
  run from the right, every other one and one that states no language from the left: spaces, digits and signs take the
  direction of the letters on both of their sides in the run, and the run's where these differ or one side has none;
- a run in Korean, Japanese or Chinese is one stretch from the left as it is written, its brackets and its Hebrew letters
  in the order of the text;
- `a:rPr/a:rtl` changes nothing;
- digits after letters read from the right belong to their stretch and are written from the left within it: `בני 12 חורין`
  is one stretch in either paragraph, `12 34 בני 56 78` too, and `12-34`, `1,234.5`, `12/30/2026` and `10:45` hold together
  in Hebrew. In Arabic `12-34` stands as `34-12`, `50%` as `%50`. A sign before digits stands after them (`+5`, `$20`);
  `50%` beside Hebrew is a stretch from the left;
- digits after a Latin letter are of its stretch (`one12`), digits before one of the stretch before them (`בני 12ABC`);
- a bracket within a stretch from the right is drawn as its mirror.

**Spaces at the ends of a line.** The spaces a line ends in stand at the end of their stretch. Where the stretch is read in
the paragraph's direction they hang past the line's end and take no room, and where it is read in the other one they
stand inside the line and take their width: in the paragraph's last line and in a wrapped one, in the room a word needs
to fit as well. Under `rtl="1"` a line that is one stretch from the left hangs them past the line's start. Spaces a
paragraph begins with take their width always. `just` widens none of these.

**Columns that are no whole points.** In a paragraph of `rtl="1"` every line is moved to the right by what its column, down
to an eighth of a point, rounds up or down to a whole one: 120.25 pt by −0.25, 120.75 by +0.25. A half is rounded down,
under `algn="l"` up. A paragraph read from the left is not moved.

**Warps.** Words set along `textPlain` and `textArchUp` are ordered by the same rules and then bent.
