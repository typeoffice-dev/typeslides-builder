# Chart 3D probe

Settles what PowerPoint draws for the chart rows of plan 06 G1a: the 3D chart kinds under each
`c:view3D`, walls and floor, `c:gapDepth`, `c:shape`, surface bands and wireframe,
`c:autoTitleDeleted`, `c:showDLblsOverMax`, a date axis's `c:minorTimeUnit` and patterned chart
lines. Each deck is written over the masters of `writer/05_charts.pptx` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it, one chart a slide in a 648 x 333 pt frame
at (36, 36) pt.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [<deck>...]
```

`make_decks.py` writes the decks and `cases.json` (what each slide states) from the chart parts in
`chart_parts.py`, for `sides`, `rows` and `rooms` in `turned_parts.py` and for `labels`, `pie-labels`,
`pie-fit`, `pie-wide`, `axes` and `crossed` in `labelled_parts.py`, for `crowded` and `outside` in `crowded_parts.py`; `run.sh` checks them with `testing/ooxml-validate`, has PowerPoint
draw the named decks through `testing/reference render` (`$REFERENCE` names a built binary to use
instead of `cargo run`), one deck per lock hold, and `read.py` (PyMuPDF and Pillow) writes
`readings.json`.

| Deck | What it states | What is read |
| --- | --- | --- |
| `view` | clustered 3D columns under the default view, rotX 0 to 30 and -20, rotY 0 to 340, rAngAx 0 with perspective 0, 30 and 100, depthPercent 30 and 300, hPercent 50 and 200, no `c:view3D` | picture, tick marks, solids |
| `light` | clustered 3D columns of C80064 and 0064C8 (one with no green, one with no red, so what a face adds to every channel reads apart from the share of its colour it keeps) under every quarter of rotY, rotX -90 to 90, rAngAx 1 past 90 degrees and perspective 100 and 30; cylinders seen from the front and from behind; a pie of two halves at rotX 10 to 90 and perspective 0, 30 and 100 | picture, tick marks, solids |
| `sides` | walls and floor filled, thin and 10 thick, standard columns, bars, an area, a line and a surface under rAngAx 0 from behind and from the left, standard columns and bars from below, filled walls under rAngAx 1 past 90 degrees, and columns whose category axis leans from 23 to 47 degrees on the page | picture, tick marks, solids |
| `rows` | standard columns of 1 to 6 series over 1 to 8 categories, gapDepth 0 and 500, gapWidth 0 and 500, depthPercent 50, 200 and 1000, clustered columns of 1 and 4 series over 1 to 8 categories, under rAngAx 0 and four of them under rAngAx 1 | picture, tick marks, solids |
| `rooms` | columns whose category axis leans 28 to 38 degrees on the page; names of 1 and 16 letters, at 18 pt, in Arial, at `c:lblOffset` 0 and 300, beside marks `none` and `cross`, and under perspective 60 and 120; long series names and five-digit values; axis titles under six turns; surfaces, areas and lines of other counts, `between` and `midCat`; hPercent 50 and 100 with rows; stacked columns and bars; walls 10 thick seen from 0, 90, 180 and 270 degrees; rotX 90 | picture, tick marks, names |
| `labels` | value labels in boxes of their own on columns, bars, lines and areas under right-angle axes and from every side, stacked, in rows, on cylinders and cones, on negative values, at 18 pt, with every part a label can show, one moved by hand, and over an axis's maximum | picture, names, label boxes |
| `pie-labels` | value and percent labels on a 3D pie at each `c:dLblPos`, at rotX 10, 30 and 75, turned, exploded, beside a legend, at 18 pt and moved with leader lines | picture, names, label boxes |
| `pie-fit` | the labels of a 3D pie at `bestFit` seen from straight above and at 30 degrees without perspective, in one and two lines, at 18 pt, of long names and over six slices, and the same at `outEnd` | picture, names, label boxes |
| `pie-wide` | the labels of a 3D pie at `bestFit` on slices of half the disc and more, on slices of 1 to 3 percent, and at rotX 15 and 60 | picture, names, label boxes |
| `crowded` | labels of slices too narrow for them beside one another, two and four of them at every side of flat pies, 3D pies and doughnuts, at `bestFit` and `outEnd`, with and without leader lines; labels at `bestFit` inside the slices of flat pies | slices, names, label boxes, leader lines |
| `outside` | one label alone outside a narrow slice at every side of a flat pie and of a 3D pie seen from above; two and three of them beside one another, the label of the large slice deleted | names, label boxes |
| `axes` | the three axes of rows turned over, crossing at their maximum and at a value, their names `low`, `high` and `none`, each deleted; gridlines of every axis; minor tick marks; values from -40; a logarithmic axis; display units; skipped and turned names; a data table; a plot placed by hand; two levels of categories; a date axis | picture, tick marks, names |
| `crossed` | the value axis crossing at the third category, the category and the series axis at 20 and at the maximum, of columns in rows and of bars; the value axis turned over from every side and from below, with names `low` and `high`, titles, 18 pt names and walls 10 thick, of columns, areas, lines and a surface | picture, tick marks, names |
| `bars` | 3D columns clustered, stacked, percent stacked and standard (series axis), bars, gapDepth 0, 50 and 500, gapWidth 30, three series, each `c:shape` on the group and on one series | picture, tick marks, solids |
| `walls` | floor, side wall and back wall filled and bordered, thickness 0 and 10, under rAngAx 0 and rotX -20; no walls stated; a floor alone 20 thick | picture, tick marks, solids |
| `kinds` | line 3D, area 3D standard and stacked, pie 3D at rotX 30 and 75, an exploded slice, hPercent 50; surface 3D plain, wireframe and with band formats; the top-view surface (contour) plain, with band formats and wireframe | picture, tick marks, solids |
| `solid` | clustered 3D columns under rAngAx 0 at perspective 0, 1, 2, 3, 30, 31, 32, 100, 101 and 240; a one-colour 3D pie at perspective 0, rotX 10, 20 and 30 at hPercent 100, and rotX 20 at hPercent 50, 200 and 400 | alike; the pie's height against its width on the PDF drawn at 400 dpi |
| `pictures` | 3D columns filled with a picture of four quadrants, without `c:pictureOptions`, with each of `applyToFront`, `applyToSides`, `applyToEnd` alone and all three, `pictureFormat` stack, and cylinders; walls and floor filled with the picture, thin, 10 thick and 10 thick without their fronts | picture, tick marks, solids |
| `flags` | one and two named column series, a nameless one and a 3D one under `c:autoTitleDeleted` 0, 1 and left out, with and without an empty `c:title`; labels over a maximum of 20 under `c:showDLblsOverMax` left out, 1 and 0, on columns, a line and stacked columns | words, title runs |
| `title-lang` | an empty `c:title` under `c:autoTitleDeleted val="1"` with no `c:lang`, `c:lang` en-US, ko-KR, ja-JP and de-DE, and a chart text language of ja-JP and de-DE | words, title runs |
| `g0` | clustered columns whose `c:order` runs 0 1, 1 0 and 2 0 1; a trendline label's `c:numFmt` of 0.000, General and 0% | words, title runs, fills |
| `g0-chartex` | extended column labels without and with the series' name, a legend at the right over the plot and beside it | words, title runs, fills |
| `g0-pareto-owner`, `g0-pareto-unowned` | a Pareto line on a third axis with `ownerIdx` 0 and none | (a dialog about embedded content) |
| `dates` | a day axis with major 7 days and minor 1, 2 and 7 days, a month major, a 14-day major with no minor unit; a month axis over three years with a year major and minor 3 and 12 months | vertical strokes by colour |
| `patterns` | `a:pattFill` lines on a line series, the value gridlines, the value axis line and a column series' border | alike |

## Results

PowerPoint 16.114 for Mac, macOS 26.6, Korean interface, PNGs by pdftocairo at 96 dpi.

- **Perspective** (`solid`, 2026-11-16): perspectives 2 and 3, 30 and 31, 100 and 101 drew pixel for
  pixel alike and 31 and 32 apart, so the field of view is half the perspective as a whole number.
  Perspective 0 drew the chart; perspective 1 drew nothing at all in the chart's frame, neither the
  plot nor its axes.
- **3D pie thickness** (`solid`, 2026-11-16): with the height `H` and width `W` of the disc's
  outline, `(H / W - sin rotX) / cos rotX` is the thickness over the diameter: 0.1200, 0.1197 and
  0.1202 at rotX 10, 20 and 30 (hPercent 100), and 0.0600, 0.2403 and 0.4801 at hPercent 50, 200 and
  400: `0.12 x hPercent / 100` within 0.0003.
- **Automatic title**: `c:autoTitleDeleted val="0"` with no `c:title` and one named series draws
  the series' name as the title; two series, a nameless series, `val="1"` or no element draw no
  title. An empty `c:title` draws the one series' name under `val="0"` and 「차트 제목」 otherwise.
  Both are drawn in the theme's minor face, bold, at 10 pt over a chart space stating no size
  (Calibri Bold, Malgun Gothic Bold). 「차트 제목」 came out under every `c:lang` and chart text
  language (`title-lang`): PowerPoint takes it from its interface's language.
- **Labels over the maximum**: under a maximum of 20 the labels of columns of 30, 26 and 22 stand
  above the plot when `c:showDLblsOverMax` is 1 or left out, and are left out under 0, a line's
  points alike. Of stacked columns labelled in their middles under a maximum of 30, the one whose
  middle stands past 30 loses its label and the two that reach past 30 from below their middles
  keep theirs.
- **Date axis minor unit**: the minor tick marks and gridlines stand at the first slot plus every
  `c:minorUnit` of `c:minorTimeUnit`, left out where a major one stands; with no minor unit they
  stand halfway between two major ones. The major ones stand at the first slot plus every
  `c:majorUnit` of `c:majorTimeUnit`, so a month major over a day axis falls 31 slots on.
- **Series order and the coverage rows**: columns whose `c:order` runs 1 0 drew pixel for pixel as
  0 1 (`g0`). A trendline label's `c:numFmt` writes every number of its equation and R squared
  (`y = 0.600x + 20.000`, `R² = 0.009` under 0.000; `y = 60%x + 2000%` under 0%). An extended
  column label under `seriesName="1"` reads `Series, 10`; a legend over the plot leaves the
  columns the whole width (`g0-chartex`). The Pareto decks stopped at a dialog about embedded
  content, so `ownerIdx` follows [MS-ODRAWXML] CT_Series.
- **Patterned lines**: every patterned chart line is drawn as a stroke tiled with its pattern, in
  its foreground and background colours.
- **3D plot**: the PDF holds the plot body (walls, floor, gridlines, bars, slices, surfaces) as one
  300 dpi picture, and the tick marks and labels as vector strokes and text. A bar's faces are each
  one flat colour while the eye is far: of E04040 the front E14040, the top AB3030, the right side
  8F2828, the left side and the bottom 581818 under right-angle axes (`solids`).
- **Light** (`light`, 2026-12-26): a face keeps `0.4 + 0.75 x N.L` of its colour, `L` (0.4, 0.6, 1)
  normalised, right, up and toward the viewer, and adds `255 x 0.22 x (R.V)^8` levels of white,
  `R` the light's mirror image in the face and `V` the way to the viewer; each of the two is cut to a
  whole level. Under right-angle axes the light stands still and `V` runs along the slanting depth,
  `(sin rotY, sin rotX, -1)`. Where the axes turn, the light's `x` takes the sign of `sin rotY` and
  its depth that of `cos rotY`: the front at 30 and the back at 150 and 210 degrees drew the same
  C90064 of C80064, and either side 800040. The flat faces of the 28 columns drew these colours to
  the level, the tops one level darker. At perspective 100 the white falls evenly from a front's top
  to its foot (19, 16, 13, 11, 8, 5, 2), so it is worked out at the corners. A pie's light stands
  still in the view at (-1, 1, 1): `c:rotY` turns the slices and not the light.
- **Camera** (`light`, `view`, `kinds`, `walls`, 2026-12-26): with the axes turned, the field of view
  is as high as the plot and the eye stands 1.029 times the least distance that shows the whole solid
  away, beside its middle so that the solid stands evenly in the field. The tick marks of every
  turned column slide, of the surfaces and of the walls 10 thick lie within 0.3 pt of it.
- **Walls and axes from every side** (`sides`, `rooms`, 2026-12-26): with the axes turned, the back
  wall stands on the far side of the box and the side wall on the side away from the viewer: behind
  the last row for rotY under 90 and from 270 on, before the first between them; on the left up to
  180 degrees and on the right past it. The value axis runs up the box's left end of the categories,
  its names on its left, and on its right for rotY 90 to 270. The categories' axis runs along the
  floor's edge nearer the viewer and the series' along the end the side wall leaves open. Seen from
  below, the floor's axes draw no line, no marks and no names and keep their rooms. Under right-angle
  axes the side wall alone changes side, past 180 degrees.
- **Names of a leaning axis** (`rooms`, 2026-12-26): the names of an axis along the floor stand under
  it while it falls or climbs no more than 2/3 of its way across on the page, and beside it, on the
  side away from the box, where it is steeper; in perspective the slope on the page decides alike.
  With `A` the face's ascent and `L` its line at the size, a tick mark runs `A/3` straight down or
  straight out. Under the axis a baseline stands `2/3 A + round(A) + w/2 x slope` lower, `w` the
  name's width; beside it a name's near end stands `(A/3 + L/4) sin t + min(L/2, h) cot t` out, `t`
  the axis's angle and `h` how far its upper end lies above the name's tick, its baseline
  `round(A) - L/2` under the tick. `c:lblOffset` adds `L/4` for every 100, and the marks an axis
  draws change neither. Names wider than their slot on the page break into lines between words.
- **Room beside a turned box** (`rooms`, 2026-12-26): each side of the frame gives up the largest of
  what the axes on it ask for: 6.5 pt, the widest value name and `A/3 + L/2` at the value axis; 11 pt
  (6.5 for series), the widest name and `A/3 + L/4` at names beside their axis; 6.5 pt, the lines of
  names and `2/3 A` at the foot under names under it; `5 + L/2` at the top, and at the foot where the
  names stand beside. Under `midCat` the right side gives up half of the last name and 11 pt. An
  axis's title takes 6 pt and its box beyond the names, and stands beside the middle of its axis on
  the page, or under the axis's lowest point. Looked at from straight above, the value axis shrinks to
  a point: its marks run down, its names stand on its left, and the foot gives up the widest of them.
  Contours (`c:surfaceChart`, `kinds` slides 11 to 13) keep that axis's marks and room on the left.
- **Axes that cross elsewhere** (`axes`, `crossed`, 2026-12-26): the value axis stands where it crosses the
  categories, and the categories' and the series' axes at the height they cross the values at. An axis
  turned over starts at the box's far end and takes there what crosses it. Where the categories' axis
  crosses off the floor, the floor's two near edges and all four sides of the box's section at that height
  are drawn, the near two over the series and the two at the walls behind them. At the box's top it runs
  along the back wall and the series' axis along the side wall, their names over them. Names beside an axis
  inside the box take no room; names at `low` and `high` stand at the box's edge there and leave the axis
  where it is. The plots of 32 slides and every name of their axes lie within 0.6 pt of it.
- **Labels of points** (`labels`, 2026-12-26): a column's label stands against the upright rectangle
  that the end of its value on the front's first side and its foot on the second span on the page, as
  one of a flat column of that shape does, whatever the bar's shape and the view, within 0.1 pt; a
  line's against the point in the middle of its row's depth, an area's against the middle of its height
  there. Under a maximum of 20 the labels of 30, 26 and 22 stood at the axis's end with
  `c:showDLblsOverMax` off as with it on.
- **Labels of slices** (`pie-labels`, 2026-12-26), in the disc's radius: a label at `ctr` has its middle
  at 0.491 on the slice's middle line, one at `inEnd` reaches out to 0.957 with its box (the text and
  4 px on either side, 2 px over and under), one at `outEnd` in to 1.0505 from the top's rim on the far
  half and to 1.0365 from the foot's on the near half. Where labels may stand outside, the plot is
  0.871 as wide and 0.867 as high.
- **Labels at `bestFit`** (`pie-fit`, `pie-wide`, `pie-labels`, 2026-12-26), a label stating no place
  alike: the outermost corner of its box stands 3.5 pt inside the rim, along the line from the rim's
  middle through it, at rotX 15, 30, 60 and 90. On slices of less than half the disc the corners nearest
  the two cuts are as far from the one as from the other, on the disc and not on the page: 90 labels
  within 0.9 pt of it, 0.3 on average, once the whole pixels their boxes stand on are taken off. On
  slices of half the disc and more the corner nearest the middle stands on the slice's middle line, and
  the box no more than twice as far from the level or upright line next to it as that line: 39 labels
  within 0.9 pt, 0.4 on average. A box that would reach over a cut stands outside, as on a flat
  pie.
- **Labels at `bestFit` inside flat slices** (`crowded`, 2026-12-26), a label stating no place alike: the
  box starts where it touches both cuts, or on slices of half the pie and more with a corner on the pie's
  middle (with the middle of a side where the slice points straight up, down or across), and moves out
  along the slice's middle line by the radius less 5 px less the distance of its farthest corner from the
  pie's middle at the start. 99 labels of 11 to 67 pt on slices of 2 to 90 percent stand within 0.5 pt of
  that place, and the 75 for which that way is below zero stand outside.
- **Labels outside their slices** (`outside`, `crowded`, 2026-12-26). One label alone stands 3 px off the
  rim, the nearest corner of its box on the slice's middle line, or the middle of the box where that line
  runs within 15 degrees of straight up, down or across: 134 labels on 95 flat pies stand 1.0 pt (the
  median) from that place, 3.3 on average. On a 3D pie the rim is the top's on the far half and the foot's
  on the near half. At 16.2 degrees off the upright either is seen, on the same two slices (`outside`
  slides 94 and 98, `crowded` slide 35).
  Where every slice has its label none of the 91 outside is drawn over another. One of two that would be
  stands further out, at the end of a leader line that runs on along its slice's middle and then 6 px
  level to the middle of the box's side, drawn or not; which of the two it is varies from slide to slide.
  Where the large slice's label is deleted 33 pairs are drawn over one another.
  Drawn here the label that needs the shorter line moves, the first of two that need the same: no pair is
  left over another where 30 would be, and the 91 labels stand 7.7 pt from PowerPoint's on average, 4.2 pt
  the median. On ten 3D pies the 23 stand 14.1 and 12.3 pt from them.
- **Height of the box** (`rows`, `rooms`, `view`, 2026-12-26): a box is as high for its width as the
  plot, or `hPercent / 100` of its width where that is stated. With `n` series in rows and `k`
  categories either is times `floor((n + k) / 2) / k`, and a row is as deep as a category is wide,
  times `depthPercent / 100`, whatever the two gaps are. Right-angle axes change none of it: hPercent
  100 drew boxes of 2 rows over 4 categories 0.75 of their width high under both. The percent is of the
  value axis in the category axis: a box of horizontal bars is `hPercent / 100` of its height wide
  (`axes` slides 73 to 76: 139.3 by 278.6 pt at 50 and 549.6 by 274.8 at 200).
