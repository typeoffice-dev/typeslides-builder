# Bottom-clip probe

Reads how PowerPoint draws a body that does not grow (`vertOverflow` `clip` and `ellipsis`) when its
paragraphs overflow the frame and the block is anchored at the bottom or the middle, and where its
text ranges stand the same lines. The drawing is `typeslides-text`'s `drawn::overflow`; the ranges
are `EditBody`'s carets.

```bash
swiftc -O -o target/probes/screen-windows testing/powerpoint-probes/screen-windows.swift
PATH=$HOME/.local/opt/typeslides-tools/bin:$PATH \
  testing/powerpoint-probes/bottom-clip/run.sh \
  ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>
```

`make_deck.py` writes one deck of four slides over `kinsoku-strict.pptx`'s masters (Arial 24 pt, no
insets, one-line paragraphs named `<code>1`, `<code>2`, ...). `run.sh` has PowerPoint draw it through
`testing/reference render` and, under the PowerPoint lock, report its text ranges with
`caret-places/read_places.applescript`. `read.py` (poppler's `pdftotext -bbox` and `pdftoppm`) joins
the two into `readings.json`: for each box, the ranges' line tops, the PDF position of each
paragraph's first word, and the bands of the raster that carry ink, all in points from the box's top
left corner.

| Boxes | What is read |
| --- | --- |
| `a` to `d` | anchor `b`, `clip`, a 60 pt frame (two 28.8 pt lines) holding 3, 4, 5 and 6 paragraphs |
| `e`, `f` | anchor `b`, `clip`, frames of 70 and 85 pt: two whole lines and 27.4 pt of the third |
| `g`, `h` | anchor `b`: one paragraph wrapping into five lines, and `ellipsis` |
| `o`, `p` | anchor `b`, `clip`, bodies that fit (2 lines in 60 pt, 3 in 100 pt) |
| `i` to `n` | anchors `t` and `ctr`, `clip`, `ellipsis` and `overflow` |
| `q` to `x` | `vert`, `vert270` and `eaVert` in a 60 pt wide frame, anchors `b`, `t` and `ctr`, `clip` and `overflow`, and an 85 pt frame |

What PowerPoint 16.114 (build 16.114.26101123) reads (110 s with the lock for the ranges, 10 s for
the render):

- The drawing keeps the first lines that fit the frame, counted from the top of the block whatever
  the anchor, and anchors those lines: four paragraphs in a two-line frame, anchored at the bottom,
  draw paragraphs 1 and 2 with the last line's bottom on the frame's bottom (`b1` 3.6 pt, `b2` 32.7 pt
  from the box's top; a body of those two alone stands them there). At the middle (`j`, `m`, `n`)
  the two kept lines are centred (`j1` 2.4 pt). A frame of 85 pt holding two lines and 27.4 pt of
  the third keeps two (`f`), a body that fits is drawn whole (`o`, `p`), and `ellipsis` draws the
  same lines as `clip`. A turned body keeps its first columns and anchors them at the left (`b`) or
  right (`t`) edge of a `vert` frame (`q`, `r`, `w`), and `vert270` likewise (`u`, `v`).
- The text ranges stand the whole uncut block anchored: with anchor `b` the first paragraphs
  above the frame (`b1` at -55.2 pt) and the cut ones inside it (`b3` at 2.4 pt, where the drawing
  stands `b2`), with anchor `ctr` the block centred (`j1` at -27.6 pt). The ranges are no
  picture of the page: the lines they put in the frame are not the ones drawn there.
