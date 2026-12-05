# Text fit probe

Settles how wide a wrapping text box has to be for PowerPoint for macOS to keep one line
of text on one line, against the line's width on PowerPoint's advance grid (each glyph's
advance put on the nearest 1/8 pt, summed).

```bash
./run.sh <out-dir>
```

`run.sh` takes the PowerPoint lock itself and closes the deck on every way out
(`../lib/powerpoint.sh`).

`make_cases.py` writes one deck with PowerPoint's own Calibri metrics: one slide per text
and size, each slide a column of text boxes with no insets, `wrap="square"` and no
autofit, differing only in width. A box's name is its width less the line's width, in
EMU; `-0.5` and `+0.5` are the line's width rounded down and up to whole EMU where it
ends in half an EMU (an odd number of eighths of a point). `read_lines.applescript`
reads each box's line count and the width of its first line; `report.py` joins them with
the manifest and writes `readings.tsv`, which the text crate's `powerpoint_text_fit` test
replays with Carlito (Calibri's advances under another name).

Results, PowerPoint 16.113.4 for Mac: 70 boxes, every one as the rule predicts. A box
under the line's width wraps, half an EMU under included; a box from the line's width
rounded up to whole EMU holds it. PowerPoint reports the first line's width as the grid
sum plus 0.005 pt.

```
'12345 67890' at 18 pt: line 95.375 pt = 1211262.5 EMU
  offset   cx         lines  pp width
    -1587    1209675      2  49.75
     -794    1210468      2  49.75
       -2    1211260      2  49.75
       -1    1211261      2  49.75
     -0.5    1211262      2  49.75
     +0.5    1211263      1  95.379997253418
       +1    1211264      1  95.379997253418
       +2    1211265      1  95.379997253418
     +794    1212057      1  95.379997253418
```

The other slides (`12345 67890` at 19, 21 and 24 pt; `1234 5678 9` at 18, 19, 21 and
24 pt) break at the same place relative to their line's width; `readings.tsv` holds
every box.
