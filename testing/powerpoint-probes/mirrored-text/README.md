# The words of a mirrored shape

Where PowerPoint sets the words of a shape stating `flipH`, `flipV` or both, when the text rectangle
of its geometry is off the middle of its box. `make_deck.py` writes `mirrored-text.pptx` (32 slides):
a right triangle, an arrow callout, a rectangle with one corner cut, and a custom geometry with a
rectangle of its own, each four times, as it is and in the three mirrorings, the words in the first or
in the last corner of the rectangle; upright, turned by 90 and by 30, with uneven insets, with
`@upright`, `@rot` and `@vert` on the body, in mirrored groups, and with a long line cut off.
`read.py` lists where the words begin and the angle they run at in PowerPoint's PDF export, and writes
`readings.json`.

Run from the repository's root, for a new output directory `<out>` outside the repository:

```
python3 -I testing/powerpoint-probes/mirrored-text/make_deck.py <out>
cd testing/powerpoint-probes/mirrored-text
python3 -I read.py <out>/cases.json <PowerPoint's PDF of mirrored-text.pptx> readings.json
```

## Results

PowerPoint 16.114 for Mac, macOS 26.6.2.

- The text rectangle is mirrored with the outline inside the box: across for `flipH`, down for `flipV`.
  The words of a right triangle 150 by 100 pt begin 12.5 pt from the box's left as it is, and 62.5 pt
  mirrored across.
- The words are not mirrored. `flipV` turns them by half a turn about the middle of the mirrored
  rectangle, `flipH` leaves them, and both flips turn them as `flipV` does.
- The insets go with the words, not with the outline: a left inset is on the side the lines begin on.
- `@rot` turns the words about the middle of the mirrored rectangle, not of the box. `@upright` does the
  same, and an upright body gets no half turn from `flipV`: its words run level on the page.
- `horzOverflow="clip"` cuts a line at the sides of the mirrored rectangle, not at the insets and not
  at the box.
- A mirrored group round the shape gives the same places as the shape mirrored itself.
