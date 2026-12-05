# Arrow-key series probe

Settles how far a series of → presses moves a selected shape in PowerPoint's normal view: the
time between presses that keeps a series running, and the most one press of a series moves.

```bash
python3 -I probe.py ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir> <out-dir> [<rounds> [<key tool>]]
```

`probe.py` writes `nudge.pptx` (one 120 x 60 pt rectangle at left 100 pt), opens it under the
PowerPoint lock at zoom 100, and per case and round puts the rectangle back at left 100 pt, selects
it, waits a second, presses → `count` times `gap` ms apart (key down, 20 ms, key up) and reads the
rectangle's left (`readings.json`: the move of each round with the one-minute load average). The
presses are posted by `keys.swift`, or by a key tool already allowed to post input, named last;
macOS lets only a tool it allows post keys, and holds a new one's first press.

With a series counted press by press, press `n` moving `min(10, (n + 2) / 3)` points, six presses in
one series move 9 pt and six single presses 6 pt; 36 presses in one series move 225 pt, and 234 pt
without the top of 10.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, 2026-11-16 (`readings.json`).

A first run of three rounds, while the load average was 7 to 19 on 16 cores (`loaded`):

| Case | Moved (pt), each round |
| --- | --- |
| 36 presses 40 ms apart | 225, 225, 225 |
| 6 presses 100 ms apart | 9, 9, 9 |
| 6 presses 130 ms apart | 9, 6, 8 |
| 6 presses 145 ms apart | 8, 6, 6 |
| 6 presses 155, 170, 250 ms apart | 6 in every round |

A second run of five rounds while it was 4 to 6 (`quiet`):

| Case | Moved (pt), each round |
| --- | --- |
| 6 presses 100 ms apart | 9, 9, 9, 6, 9 |
| 6 presses 120 ms apart | 9 in every round |
| 6 presses 130 ms apart | 9 in every round |
| 6 presses 140 ms apart | 6, 8, 6, 6, 6 |
| 6 presses 145 ms apart | 7, 6, 6, 8, 6 |
| 6 presses 150 and 155 ms apart | 6 in every round |

The step grows a point every third press and stops at 10 points. With the machine quiet a series
runs on through presses 130 ms apart and ends at 140 ms in most rounds: the bound lies between
130 and 140 ms of key-down to key-down. The rounds that ran partly on at 140 and 145 ms, and the
one 100 ms round that did not, are the presses' spacing moving by a few milliseconds.
