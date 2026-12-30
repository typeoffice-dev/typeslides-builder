# Extended chart drawing probe

Settles what PowerPoint draws for the extended chart (`cx:`) rows the coverage render column
listed as not drawn (`testing/coverage/coverage.md`): axis titles, units labels, tick marks,
gridlines, the boxes `cx:spPr` draws, title and legend alignment, data label positions, format
indexes and overrides, the chart space's colour map override, and the rows that may draw nothing.
Every deck is written over the masters of `testing/corpus/decks/first-product/chartex-waterfall.pptx`,
one extended chart per slide in a frame 888 by 468 pt at 36 pt, 36 pt.

```bash
REFERENCE=<built testing/reference binary> ./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [<deck>...]
```

`make_decks.py` writes the decks and `cases.json` (what each slide states); `run.sh` has PowerPoint
draw them through `testing/reference render`, one deck per hold of the PowerPoint lock, and
`read.py` (PyMuPDF and Pillow) writes `readings.json`: for every slide, from PowerPoint's PDF, each
line of text (its box, origin, size, face, colour and direction) and each path (its box, fill,
stroke and width, the points of a straight one), in pt from the frame's top-left corner, and for
every deck the slides drawn pixel for pixel alike. Name the `risky-*` decks last or alone: a deck
PowerPoint refuses stops `run.sh`.

| Deck | What it states |
| --- | --- |
| `axes` | a column chart with axis titles (rich text), major and minor tick marks of each type, minor gridlines with and without a line, gridlines and axis lines in their own line, a category axis line of no fill, number formats linked and not linked to the source |
| `units` | the value axis in each `cx:ST_AxisUnit`, with and without an empty units label; a units label with its own text and box, beside a value title, and with data labels |
| `units-percentage` | the value axis in the `percentage` unit, with and without an empty units label, over the values of `units` and over fractions, with data labels and with a number format (not in `readings.json`: read from the PDF's text) |
| `boxes` | the boxes of the chart title, the legend, the plot area, the plot surface, the data labels and one data label; the title at each `align` on top and at the bottom; the legend at each `align` on the right and at the bottom |
| `labels` | data labels at each `cx:ST_DataLabelPos` on columns, and at the positions each layout offers on a waterfall, a funnel and a box and whisker chart |
| `same` | slide 1 a column chart; each later slide states one row more: formulas and their direction, `nf` formulas, a series name formula, level names, `uniqueId`, `formatIdx`, `axisId` |
| `colours` | `cx:clrMapOvr` on a column chart and a waterfall; a `cx:fmtOvr` of index 0 beside series of no, the same and another `formatIdx` |
| `dims` | the values as a numeric dimension of type `x` and `y`; a binned histogram at each `intervalClosed` |
| `titles` | axis titles whose text is a cell's value at the unstated size, 12 and 24 pt, with and without a box; a value title beside a units label; a units label with a size, a box and text of its own; rich titles whose run or `cx:txPr` states a size |
| `external` | the chart's `cx:externalData` naming a workbook embedded beside it |
| `lines` | a column chart whose outlines, gridlines and axis lines are 0, 500, 3175, 9525, 12700 and 19050 EMU wide, and a box and whisker chart of 500, 9525 and 19050 (not in `readings.json`: read from the PDF and from the chart saved as a picture) |
| `risky-offset`, `risky-version`, `risky-fallback` | an axis title's `cx:offset`, the chart space's `version` and `featureList`, and its `fallbackImg`, each beside the slide without it |

## Results

PowerPoint 16.114 for Mac (build 16.114.26101123), macOS 26.1, PNGs by pdftocairo at 96 dpi. Every
deck opened without a prompt except `risky-version`, which stopped at the repair prompt, and the
on-screen window list stayed empty after each run.

- **Rows that draw nothing**: formulas of either direction, `nf` formulas, a series name formula,
  level names, `uniqueId`, `axisId`, `formatIdx="0"` on the first series, `sourceLinked` (the
  stated `formatCode` is drawn either way), `fallbackImg`, and `cx:externalData` naming an embedded
  workbook all drew their chart alike. A plot area's `cx:spPr` drew the chart pixel for pixel as
  the chart without it. A chart space stating `version="1" featureList="regionMap"` stops PowerPoint
  at its repair prompt.
- **Colours**: `cx:clrMapOvr` maps the chart's automatic colours (a column series and a waterfall's
  increases, decreases and totals). A series' automatic colour is the accent its `formatIdx` names
  (`formatIdx="5"` drew `accent6`); a `cx:fmtOvr` of index 0 fills a series stating `formatIdx="0"`
  or none, and not one stating `formatIdx="1"`.
- **Tick marks**: a major mark runs 2.88 pt on each side it is drawn on (`out` away from the plot,
  `in` into it, `cross` both); a minor one 1.8 pt (drawn 1.68 and 1.92 pt, snapped to pixels). On
  the category axis the major marks stand at the band bounds and the minor ones at the bounds and
  the bands' middles; on the value axis at every labelled value and at a fifth of the major unit.
  The marks take the axis line's colour and width.
- **Widths of lines**: outlines, gridlines, axis lines and whiskers are as wide as they state, in the PDF
  and in a picture alike, where one thinner than a pixel is fainter: at 330 dpi 500 EMU laid down 0.25 px
  across the line, 3175 EMU 1.25, 9525 3.5, 12700 4.5 and 19050 6.9. A line of `w="0"` is not drawn. The lines of a flat
  `c:chart` are whole pixels wide instead (`../text-outline-width`).
- **Gridlines and axis lines**: minor gridlines stating no line draw nothing; stating one, they are
  drawn at a fifth of the major unit (or the stated `minorUnit`). Gridlines and axis lines take the
  line their `cx:spPr` states; an axis line of no fill draws none. Category gridlines stand at the
  band bounds.
- **Axis titles**: a title whose text is a cell's value draws 8.88 pt in the label grey unless its
  `cx:txPr` says otherwise. The category title's box stands on the frame's inner bottom edge,
  centred under the plot; the value title reads upwards with its box against the inner left edge,
  centred beside the plot. A title of `s` pt takes `1.221 s + 6.44` pt off the plot's side (17.28,
  21.12 and 35.76 pt at 8.88, 12 and 24 pt). Its box is its line. `cx:offset` moves it in inches,
  the plot staying where it was, and a title moved past the frame stops at its edge. A title or a
  units label typed as `cx:rich` draws as its runs state, else 18 pt Arial in `tx1`, whatever its
  `cx:txPr` says; the paragraphs of `cx:txPr` are drawn in place of a cell's value, so a title
  whose `cx:txPr` holds an empty paragraph draws no text and keeps its room.
- **Units**: the value labels and the series' data labels are divided by the unit. Without
  `cx:unitsLabel` no label is drawn and no room taken; with it, the label (8.88 pt, the label grey)
  reads upwards against the value labels with its end at the plot's top, taking its line off the
  plot's side, and its line and 6.44 pt more beside a value title. Its default text is PowerPoint's
  name of the unit in its interface language (Korean here: 백, 천, x 10000, x 100000, 백만,
  x 10000000, x 100000000, 10억, 조). The `percentage` unit multiplies the value labels by 100
  and ends them in `%` (0.05 reads `5%`, 5 reads `500%`), the series' data labels too (0.1 reads
  `10%`); a `cx:numFmt` of the axis (`0.0`) shows the multiplied number alone (`5.0`). Its empty
  units label reads `Percent`, in English under the Korean interface that wrote 천 and 백만 in the
  same run.
- **Boxes**: the chart title's box is its line; the legend's box pads its entries 7.2 pt above and
  below, 8.88 pt left of the swatches and 5.54 pt right of the text; a data label's box is its line;
  the plot surface's box stands 1.2 pt outside the plot left and right and 0.96 pt above and below.
- **Alignment**: a title at `min` starts 5.7 pt in, at `max` ends 5.77 pt short of the frame's right
  edge, at `ctr` is centred on the frame; at the bottom it stands on the inner bottom edge and pushes
  the plot up as far as at the top it pushes it down. A legend at `min` or `max` has its box at the
  frame's inner edge (5.4 pt in).
- **Label positions on columns and a waterfall**: an unstated position, `outEnd` and `t` stand past
  the bar's end; `inEnd` inside at the end, `ctr` in the middle, `inBase` inside at the start, and
  `b` 1.05 pt lower than `inBase`, all four in white; `l` and `r` beside the bar, level with its
  middle; `bestFit` centred on the bar's end. A funnel draws its labels centred whatever the
  position.
- **Label positions on a box and whisker chart** (`labels` slides 22 to 27): the labels are
  the whiskers' ends, the three quartile lines, the mean and each outlier, 7.92 pt in the label
  grey at every position, the mean written as a `General` number (`17.88888889`). A label
  stands against the mark of its statistic with its edge on the mark's edge: an unstated
  position, like `r`, puts its left on the mark's right edge, level with the mark's centre;
  `l` puts its right on the mark's left edge; `t` centres it above the mark with its bottom on
  the mark's top, and `b` below with its top on the mark's bottom; `ctr` centres it on the
  mark, and an outlier has no label there. The marks are the whisker's cap (0.3 of the box
  wide), the box's edge for a quartile and the median, the outlier's dot, and the mean's X
  (labels stand 3.2 pt beside its centre and 3.0 pt above or below it). The inner points of
  `nonoutliers="1"`, a mean label with `meanMarker="0"`, per-point `cx:dataLabel` and
  `cx:numFmt` on a box and whisker series were not read.
- **Dimensions**: a series whose numbers are an `x` or a `y` dimension draws one count to each
  category; a histogram stating no `intervalClosed` draws as one stating `r`.
