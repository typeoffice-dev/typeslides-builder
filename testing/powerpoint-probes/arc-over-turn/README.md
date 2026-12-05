# Arc past a full turn

How PowerPoint draws an `a:arcTo` whose swing is a full turn or more, which
`typeslides-model`'s `geometry::formula::drawn_arc` follows for both the drawn path and point
editing.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> <testing/reference binary>
```

`make_deck.py` writes one slide per case: a 4 by 4 in shape whose custom geometry starts on the
circle's rightmost point, swings `swAng` from start angle 0 and draws a line to the centre, no fill
and a 3 pt line. `read.py` reads PowerPoint's render: the direction of the closing line shows
where the arc ended.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6, 2026-10-19, `readings.jsonl`:

| swAng (degrees) | arc drawn | ends at |
| --- | --- | --- |
| 180 | half the circle | 180 degrees |
| 360 | the whole circle | 0 degrees |
| 420, -420, 450, -450, 810 | the whole circle | 0 degrees, where it began |

A swing past a full turn either way is drawn as one full turn: the arc ends where it began, not
at the start angle plus the swing.
