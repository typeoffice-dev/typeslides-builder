# SmartArt text probe

Asks whether PowerPoint draws a SmartArt's node text where it draws the same text body in a text
box (`testing/feature-deck/vrt-findings.md`, F3). PowerPoint lays a diagram out again from its
data model and definitions, so each variant here is saved by PowerPoint first and the bodies it
saved are then set in plain rectangles at their nodes' `txXfrm`.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>
```

`make_decks.py` writes six variants of `../diagram-cache/saved.pptx` (the process SmartArt of
「Plan」, 「Build」 with 「Draft」 and 「Review」, and 「Ship」): the frame 8128000 EMU wide and 2743200
(`base`), 1800000 (`short`), 4000000 (`tall`) or 5418667 (`full`) high, and the sub-items made long
enough to wrap (`wrap`, `long`). `run.sh` has PowerPoint save a copy of each
(`../diagram-cache/save_copy.applescript`, under the lock), `copies.py` writes `copies.pptx`, one
slide a variant holding each node's saved `txBody` in a rectangle at its `txXfrm`, `testing/reference
render` has PowerPoint draw the copies and the text boxes as PDF, and `read.py` writes
`readings.json`: each node's baselines below its `txXfrm` top as the SmartArt and as the text box,
and their difference (`delta`, points, the PDF's grid of 0.24 pt).

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.

- The text box holding a node's body draws it by the text-box rules the renderer follows
  (`../anchored-spacing`).
- The SmartArt draws the same body lower: the first line 0 to 1 pt, the lines after it 1 to 4 pt
  (49 pt: 1, 1, 3; 32 pt: 1, 2, 2; 44 pt with wrapped sub-items: 1, 1, 2, 3, 4, 4). A node held at
  the middle stands within 0.6 pt.
- These are the rule `../smartart-lines` settles: a SmartArt's node text sets each line by its
  face's own line, Calibri's 1.2207 of the size, where a text box takes 1.2, and its spacing
  percents of that line. The rule predicts every baseline of a node held at the top here.
