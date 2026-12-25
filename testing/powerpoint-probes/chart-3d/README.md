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
`chart_parts.py`; `run.sh` checks them with `testing/ooxml-validate`, has PowerPoint draw the named
decks through `testing/reference render` (`$REFERENCE` names a built binary to use instead of
`cargo run`), one deck per lock hold, and `read.py` (PyMuPDF and Pillow) writes `readings.json`.

| Deck | What it states | What is read |
| --- | --- | --- |
| `view` | clustered 3D columns under the default view, rotX 0 to 30 and -20, rotY 0 to 340, rAngAx 0 with perspective 0, 30 and 100, depthPercent 30 and 300, hPercent 50 and 200, no `c:view3D` | picture, tick marks, solids |
| `light` | clustered 3D columns of C80064 and 0064C8 (one with no green, one with no red, so what a face adds to every channel reads apart from the share of its colour it keeps) under every quarter of rotY, rotX -90 to 90, rAngAx 1 past 90 degrees and perspective 100 and 30; cylinders seen from the front and from behind; a pie of two halves at rotX 10 to 90 and perspective 0, 30 and 100 | picture, tick marks, solids |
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
