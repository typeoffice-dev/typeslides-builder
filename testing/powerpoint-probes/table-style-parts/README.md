# Table style part probe

Settles which part of a table style PowerPoint for macOS applies where two cover one
cell, and which rows and columns the bands skip.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-table-style-parts
```

`run.sh` takes the PowerPoint lock itself and closes each deck on every way out
(`../lib/powerpoint.sh`).

`make_cases.py` writes decks of one 4 by 4 table with every `a:tblPr` flag on
(`firstRow`, `lastRow`, `firstCol`, `lastCol`, `bandRow`, `bandCol`) under a table
style whose parts each fill a cell with a colour of their own; the cells state no fill.
`read_cells.applescript` asks PowerPoint for each cell's fill colour, so the colour
names the part that won there. Decks must sit inside PowerPoint's container.

Colours: wholeTbl 101010, band1H 202020, band2H 303030, band1V 404040, band2V 505050,
lastCol 606060, firstCol 707070, lastRow 808080, seCell 909090, swCell A0A0A0,
firstRow B0B0B0, neCell C0C0C0, nwCell D0D0D0.

Results, PowerPoint 16.113.4 for Mac, rows top to bottom:

```
A_all_parts                      B_no_corners
D0D0D0 B0B0B0 B0B0B0 C0C0C0      B0B0B0 B0B0B0 B0B0B0 B0B0B0
707070 404040 505050 606060      707070 404040 505050 606060
707070 404040 505050 606060      707070 404040 505050 606060
A0A0A0 808080 808080 909090      808080 808080 808080 808080

C_bands_only                     D_row_bands_only
404040 505050 404040 505050      202020 202020 202020 202020
404040 505050 404040 505050      303030 303030 303030 303030
404040 505050 404040 505050      202020 202020 202020 202020
404040 505050 404040 505050      303030 303030 303030 303030

E_row_bands_and_edges            F_column_bands_and_first_column
B0B0B0 B0B0B0 B0B0B0 B0B0B0      707070 404040 505050 404040
202020 202020 202020 202020      707070 404040 505050 404040
303030 303030 303030 303030      707070 404040 505050 404040
808080 808080 808080 808080      707070 404040 505050 404040
```

So a later part in this order wins: the whole table, the row bands, the column bands,
the last column, the first column, the last row, the first row, the corner cells (A, B,
C). A header or footer row or column leaves the banding only when its flag is on and the
style has that part (C, D against E, F). `typeslides_model::resolve::regions` follows
both rules, and `crates/typeslides-model/tests/resolve_table.rs` checks it against
these readings.
