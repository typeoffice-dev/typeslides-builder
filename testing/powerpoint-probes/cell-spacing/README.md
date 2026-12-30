# Cell spacing probe

Settles where the lines of a table's cell stand under a line spacing in percent, and how high the row is they make.

```bash
python3 -I make_deck.py <out-dir>       # cell-spacing.pptx and cases.json
# PowerPoint saves the deck as <pdf-dir>/cell-spacing.pdf
python3 read_rows.py <out-dir>/cases.json <pdf-dir>/cell-spacing.pdf readings.json
```

| Deck | Holds |
| --- | --- |
| `cell-spacing` | 14 slides. Cells of one, two and three lines and of two paragraphs in Arial at 16 pt and Calibri at 20, under twelve spacings from 70 to 250 %, with insets and without, in rows as high as their words make them, each before a row whose letters tell where it ends; then rows of 190 pt with one and three lines at the top, the middle and the foot |

`readings.json` holds each cell as it is stated with the baseline, the letters and the places of each of its lines. The
baselines of the rows that grow are measured from the top of their table (`"from": "table"`), those of the rows of 190 pt from
the top of the cell's text.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6. With S the size of the words, L = 1.2 S the height of a line, D the
part of L below its baseline and s the spacing:

- The first baseline stands where it does in a text box: L - D below the inset at 100 %, 0.9 s S over 100 %, and the larger
  of 0.9 s S and s L - D under it.
- The lines step by s L, and each baseline is rounded to a whole point.
- The words are as high as their first baseline, the steps between their lines and the D of the last one, not rounded. The
  row is that high and its insets more, and words at the middle and the foot of a cell stand by that height.
- Two paragraphs stand as two lines of one do.
