# Small capitals probe

Settles at what size PowerPoint draws the letters `cap="small"` turns into capitals, which signs between them keep the size
of the run, and how high the lines are.

```bash
python3 -I make_deck.py <out-dir>       # small-capitals.pptx and cases.json
# PowerPoint saves the deck as <pdf-dir>/small-capitals.pdf
python3 ../letter_places.py <out-dir>/cases.json <pdf-dir> readings.json
```

| Deck | Holds |
| --- | --- |
| `small-capitals` | 5 slides. Upper and lower case letters at 28 sizes from 8 to 72 pt, with lines of small letters alone; digits, signs, accented, Greek, Cyrillic and Korean letters, in three faces; kerned and tracked runs, raised and lowered ones, underlined, struck through and highlighted ones, beside runs that state no `cap`; a bullet; the same in cells |

`readings.json` holds each box and cell as it is stated with the baseline, the letters and the places of each of its lines.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.

- A lower case letter is drawn as its capital at 0.8 of the size of its run, at every size alike. Its advance is that of
  the smaller size, on an eighth of a point: `Ab cd Ef` in Arial at 20 pt starts its letters at 0, 13.38, 29.5, 41, 58
  and 71.38 pt.
- Capitals, digits, signs, spaces and Hangul keep the size. Accented, Greek and Cyrillic letters get smaller; `ß` stays
  `ß` at 0.8, `ı` is drawn as `I`, and of the ligature `ﬁ` its `F` alone.
- A line is as high as the size of its run makes it, a line of small letters alone too: 24 pt at 20 pt.
- A raised or lowered run (`baseline`) sets every letter at the size of its script, the lower case ones no smaller:
  `Ab cd Ef` at 20 pt and 30 % starts its letters at 0, 8.88, 21.5, 31.13, 44.5 and 53.38 pt.
- Two letters of a kerned run are kerned by the size of the first, whatever the size of the second.
- A small capital is tracked by 0.8 of the run's `spc`, a capital and a space by all of it: under `spc="200"` `Ab cd Ef` at
  20 pt starts its letters at 0, 15.38, 35.1, 48.2, 68.8 and 84.18 pt.
- Underlines, strikes and highlights are those of the run.
