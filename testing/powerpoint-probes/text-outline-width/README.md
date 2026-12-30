# Text outline width probe

Settles how wide PowerPoint draws the outline of letters (`a:rPr/a:ln`), one that states no `w` and very
thin ones, and the lines of shapes, connectors, tables and charts beside it; and what of an outline it draws
round letters besides its width.

```bash
./run.sh [<copy-dir>]
python3 -I make_thin_deck.py <out>
python3 -I make_kinds_deck.py <out>
```

- `make_deck.py` writes `outline.pptx` over the masters of `testing/fixtures/writer/05_charts.pptx` as
  commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`../probe_deck.py`): one slide of five
  text boxes, each a 200 pt Arial `H` with no fill and a solid black outline with no `w`, `w="6350"`,
  `w="9525"`, `w="12700"` or `w="25400"`. `run.sh` has PowerPoint save each box as a PNG picture
  (`save as picture`) under the PowerPoint lock, and `read.py` (Pillow) writes `readings.json`: each
  picture's size and the ink its outline lays down, and the stated width whose ink the unstated
  outline's comes nearest.
- `make_thin_deck.py` writes `thin-outlines.pptx`, `plain-outlines.pptx` and `other-outlines.pptx`, one
  width a slide (none, 0, 1, 100, 500, 1000, 1270, 2000, 3175, 4763, 6350, 7938, 9525, 12700, 19050 and
  25400 EMU) on letters, shapes, a connector, a table and a flat chart; `solid-outlines.pptx`, eight of those
  widths on the 3-D charts; and `solid-sizes.pptx`, lines of 1 and 2 pt on 3-D charts of six sizes.
- `make_kinds_deck.py` writes `outline-kinds.pptx`: sixty boxes of letters whose line is painted, dashed,
  joined, doubled and aligned in different ways, and letters bent by `prstTxWarp`.

PowerPoint saves each deck as PDF, and each shape of the last six as a PNG picture. Widths in a PDF are
those of its `w` operators; those in a picture are the opacities across a line added up. A picture is
330 dpi, 55/12 px a point.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2.

### An outline that states no width

| Outline | Ink |
| --- | --- |
| no `w` | 10507.8 |
| `w="6350"` (0.5 pt) | 7015.6 |
| `w="9525"` (0.75 pt) | 10510.4 |
| `w="12700"` (1 pt) | 17498.8 |
| `w="25400"` (2 pt) | 31463.6 |

A text outline that states no width is drawn at 0.75 pt: its ink is the 0.75 pt outline's within
0.03 %, and every other stated width lays down at least a third less or more.

### Thin lines in pictures

Pixels a line is thick:

| `w` (EMU) | stated | letters, upright shape, flat chart | turned shape | table |
| --- | --- | --- | --- | --- |
| 0 | 0 | 1 | 1.00 | none |
| 1, 100 | 0.04 | 1 | 1.00 | none |
| 500 | 0.18 | 1 | 1.00 | 0.13 |
| 1000 | 0.36 | 1 | 1.00 | 0.38 |
| 1270 | 0.46 | 1 | 1.00 | 0.38 to 0.5 |
| 2000 | 0.72 | 1 | 1.00 | 0.75 |
| 3175 | 1.15 | 1 | 1.15 | 1.13 |
| 4763 | 1.72 | 2 | 1.72 | 1.75 |
| 6350 | 2.29 | 2 | 2.29 | 2.25 to 2.38 |
| 7938 | 2.86 | 3 | 2.87 | 2.88 |
| 9525, none | 3.44 | 3 | 3.44 | 3.38 |
| 12700 | 4.58 | 5 | 4.59 | 4.63 |
| 19050 | 6.88 | 7 | 6.87 | 6.88 |
| 25400 | 9.17 | 9 | 9.16 | 9.13 |

- **Letters**: a whole number of pixels, the width stated in pixels rounded, at least 1; `w="0"` is
  drawn 1 px wide too. A letter turned by 30 degrees has as thick a line as an upright one, and a half goes up: 6 pt
  is 27.5 px and 28 are drawn.
- **A shape's line**: at least 1 px, `w="0"` too. On upright straight sides it is whole pixels wide, a half
  going down (6 pt is drawn 27 px wide); on a turned square it keeps the width it states. A dashed line of
  `w="0"` is solid.
- **A connector's line** is whole pixels wide, at least 1. Its arrowhead is that of a 2 pt line for every
  width up to 2 pt.
- **A table's border** is as wide as it states, fainter below a pixel, and `w="0"` draws none.
- **A flat chart's lines** (gridlines, axes, the outlines of columns, the slanted line of a series) are
  whole pixels wide, at least 1, `w="0"` too. A chart states its own widths where `a:ln` has none: 0.5 pt for
  gridlines and axes, 0.75 pt for the outline of a column, 1.5 pt for the line of the series of this deck.
- The pixels along an edge are counted by eight samples: their opacities are eighths.

### Lines of a 3-D chart

A 3-D chart is drawn as a scene, and its gridlines, the lines of its axes and the outlines of its columns lie
in it. A line is as wide as it states in the units of the box, at least 1 pt: none stated, 0, 500, 3175, 9525
and 12700 EMU are drawn alike (`solid-outlines`). On the page it is that times the scale the box is fitted at,
larger the nearer it runs to the viewer in perspective. How wide the gridline of the back wall is, in points,
and the scale of the box (`solid-sizes`; the mean over the line, the top one or, under right-angle axes, the
middle one):

| view | chart, pt | scale | line of 1 pt | line of 2 pt |
| --- | --- | --- | --- | --- |
| right-angle axes, 15 and 20 degrees | 380 x 240 | 0.838 | 0.846 | 1.664 |
| | 180 x 150 | 0.867 | 0.846 | 1.718 |
| perspective 30, 15 and 20 degrees | 120 x 80 | 0.755 | 0.735 | 1.463 |
| | 325 x 260 | 0.805 | 0.783 | 1.569 |
| | 195 x 60 | 0.531 | 0.486 | 0.960 |
| perspective 0, 15 and 20 degrees | 380 x 240 | 0.761 | 0.735 | 1.464 |
| | 195 x 60 | 0.531 | 0.513 | 1.027 |
| perspective 100, 60 and 45 degrees | 200 x 130 | 0.504 | 0.612 | 1.229 |
| | 325 x 260 | 0.606 | 0.776 | 1.551 |

- The outline of a column is as wide as a gridline on the edges between two faces the viewer sees, and about
  0.7 of it on the edges of the back, whose other half the column hides.
- The box of a pie is twice as wide as its plot, so its lines are half as wide as a column chart's: the front
  edge of the disc is 0.50 to 0.53 of the width stated, times the disc's width in its plot's and the
  perspective there, in all six sizes.
- The tick marks do not lie in the scene: they are lines of the page, as wide as those of a flat chart.

### Thin lines in the PDF

- **Letters**: whole points, at least one. Every width from 0 to 12700 EMU, and none, is 1 pt; 19050 and
  25400 are 2 pt, 38100 is 3 pt and 76200 is 6 pt. Joins are round.
- **Shapes, connectors, tables and charts**: the width as stated, 1 EMU too, and `w="0"` draws nothing
  (a table's border is written 0.0001 pt wide). A line that states no width is 0.75 pt.

### What else of an outline is drawn round letters

- **Paint**: solid, half transparent (over the fill of the letter), gradient and pattern. An `a:ln` that states no paint, or
  `a:noFill`, draws none. The box of a gradient is that of a gradient fill: as wide as the words of the
  line and 1.2 em high from its top, one for each line, shared by the runs of a line, mirrored outside; the
  radius of a circle is half its diagonal. A pattern lies on the page's grid.
- **Dashes** are those of a shape's line, in widths of the line as drawn: `dash` 4 3, `sysDot` 1 1, `lgDashDotDot`
  8 3 1 3 1 3, `a:custDash` as it states.
- **Joins**: round where none or `a:round` is stated, `a:bevel` bevelled, `a:miter` mitred to its `lim`.
  `cap="rnd"` rounds the ends and the joins.
- **`cmpd`** draws two or three parallel lines and **`algn="in"`** a line inside the letters alone. Arrowheads are not drawn.
- The width does not go with the size of the letters, a raised run or a scale of the body.
- An underline and a strike have the same outline: the letters are filled, then outlined, then the underline is.

### Letters bent by `prstTxWarp`

- The outline is drawn as round straight letters: whole points in the PDF, at least one, round joins, dashes,
  parallel lines. The box of its gradient, and of the fill's, is the whole box of the shape, mirrored outside.
- In a body bent into an envelope all letters are one figure: filled, then outlined. Along a path each letter
  is a figure of its own.
- Effects of the run follow the rules of a shape's: a shadow lies as far, and a glow is as wide, as it
  states; a reflection stands right under the box of the letters. Along a path each letter casts its shadow
  right before it is drawn, over the letters before it.
- An underline and a strike are bent with the letters and drawn after them, a highlight before them. The
  envelope is fitted to the letters with their underline and their highlight.
