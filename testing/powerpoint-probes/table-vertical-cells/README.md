# Table vertical cell probe

Settles how tall PowerPoint for macOS makes a table row whose cell turns its words with
`a:tcPr@vert`, against the same cell left horizontal.

```bash
./run.sh <out-dir>
```

`run.sh` takes the PowerPoint lock itself and closes the deck on every way out
(`../lib/powerpoint.sh`).

`make_cases.py` writes one slide per case, each a one-row, one-column table 3 cm wide
whose cell holds `Words turned in a cell` in 18 pt Calibri. The cases cross the
direction (`horz`, `vert`, `vert270`, `eaVert`), the margins (`tb`: 1 cm top and bottom,
none on the sides; `lr`: the reverse; `none`) and the stated row height (0.5 cm and
0.01 cm). `read_rows.applescript` reads the first row's height; `run.sh` writes
`readings.tsv`, which the doc crate's `layout_table` test replays.

Results, PowerPoint 16.113.4 for Mac, in points:

```
case        row 0.5 cm   row 0.01 cm
horz-tb     121.49       121.49
horz-lr     129.60       129.60
horz-none    64.80        64.80
vert-tb      58.69        58.69
vert-lr      14.17         2.00
vert-none    14.17         2.00
```

`vert270` and `eaVert` read as `vert` in every case.

A horizontal cell grows its row to its lines (three lines of 21.6 pt in the 3 cm column,
six in the 1 cm one) plus its top and bottom margins. A turned cell never grows its row
for its words: the row is its stated height, or the cell's top and bottom margins and
2 pt, whichever is more.
