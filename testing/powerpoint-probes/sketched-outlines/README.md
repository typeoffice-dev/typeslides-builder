# Sketched outlines probe

Settles how PowerPoint for macOS draws a shape whose outline carries a sketch style
(`ask:lineSketchStyleProps` under the line's extension `{C807C97D-BFC1-408E-A445-0C87EB9F89A2}`),
where it sets the shape's words, and which shapes the style can be picked for.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [<deck>...]
./run.sh --save ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> <deck>...
```

`make_decks.py` writes the decks (one shape per slide in the box (3, 2.5)-(7, 5) in, filled blue
under a 2 pt red outline); `run.sh` has PowerPoint draw them through `testing/reference render`
and `read.py` reads the paths PowerPoint wrote into each PDF page into `readings.json`: per slide
each fill and stroke with its segment count and first segment, the earlier slide it equals within
0.001 pt, and the box of its words. With `--save` PowerPoint opens each named deck and saves a copy
into `<work-dir>/saved`; `extract_saved.py <work-dir>/saved <deck>...` writes each saved slide's
sketched shape into `saved/<deck>-<slide>.xml`, which `typeslides-model`'s `tests/sketch.rs`
compares with the generator's paths.

| Deck | What it states |
| --- | --- |
| `sk-draw` | the sketched rectangle PowerPoint wrote (scribble, seed 1219033472) in `spPr` with the rectangle stored; the same with a triangle stored, with nothing stored, under `lineSketchNone`, without the extension; its outline path alone and its fill path alone; a plain pentagon in `spPr` with the rectangle, an ellipse or a line stored, under each style, and with nothing stored; the curved style at seed 7; a rectangle preset with an ellipse stored |
| `sk-text` | the words `Words here` at the left and top of a sketched shape storing an ellipse, of a plain ellipse, of a plain rectangle, and of a rectangle preset storing an ellipse |
| `sk-line` | a line stored: in a connector and in a shape with the line preset in `spPr`, and in a shape with the pentagon in `spPr`, no fill |
| `sk-vrt` | the VRT case's deck (`testing/vrt/cases/sketched-outlines`) before PowerPoint saves it |
| `sk-box` | over the pentagon: text boxes holding words sized to them (`spAutoFit`) with no fill, with no fill element and no style, and filled; the speech bubbles the Callout component writes, square (freehand) and rounded (scribble, seed 5) |
| `sk-kinds` | under a plain 2 pt red line, for picking 곡선 on screen: a text box with no fill and a filled one, placeholders stating no geometry (body, centred title, subtitle, date, footer, slide number), the square speech bubble, and a filled rectangle with no line |
| `sk-picture` | a picture under a plain 2 pt red line, for picking a style on screen |
| `sk-cust` | stored custom paths: two quarter arcs one after the other, a subpath closed before its last line, three arcs of a sixth of a turn one after the other |
| `sk-guide` | stored custom paths whose vertices stand on the guides `*/ 207 w 5888` and `*/ 161 h 736`, then `*/ 169 w 9984` and `*/ 119 h 544`, at the box's own size (curved) and of no size (scribble) |
| `sk-ph`, `sk-ph-ellipse` | a title placeholder stating no geometry under a plain 2 pt red line, its master's title a rectangle and an ellipse, for picking a style on screen |
| `sk-matrix` | a rectangle, an ellipse and a triangle at 4 by 2.5 in and 1.5 by 4.5 in, seeds 1219033472 and 5, each style, filled |
| `sk-open` | a filled arc and can; stored custom paths in units that do not divide the box (21600), holding a quadratic, a three-quarter arc, an almost vertical side; a box 5000 EMU tall; no fill element under a style's fill reference 0 and 1; an adjusted rounded rectangle, a star, an arrow, a cloud, a wave |
| `sk-presets` | every preset of `../path-validity/preset-names.txt`, the styles in turn |
| `sk-seed` | a sketch stating no seed |
| `sk-ui` | lines and open paths for picking a style on screen: a straight and an elbow connector, a shape whose preset is a line across and in the box, an arc, an open custom path |

## Results

PowerPoint 16.114 for Mac, macOS 26.6.

- **The sketched path is generated when drawn.** A shape whose `spPr` holds a custom geometry and
  whose sketch stores a geometry draws the path generated from the stored geometry, the seed and the
  style, whatever paths the custom geometry holds: the pentagon, the outline path alone and the fill
  path alone all drew the same 21-segment rectangle as the path PowerPoint wrote (`sk-draw` 3, 6
  and 7 equal 1 within 0.001 pt), a triangle stored drew a sketched triangle over the rectangle's
  path (2), an ellipse and a line stored drew theirs (14, 15). The generation is deterministic: the
  pentagon under the curved and the freehand styles drew the decks PowerPoint saved after picking
  those styles to the point (12, 13), and seed 7 drew another path than seed 1219033472 (9).
- **PowerPoint writes the path it generates.** Saving `sk-draw` wrote, for every slide whose sketch
  stores a geometry, the generated path into `spPr` as a custom geometry, byte for byte the one it
  wrote when the style was picked on screen; the stored geometry and the seed stay.
- **The written geometry** holds one guide pair `csX<n>`, `csY<n>` (`*/ <x> w <width>`,
  `*/ <y> h <height>`) and one connection site per vertex of the sketched outline path, the text
  rectangle `l t r b`, and per stored path its sketched paths, each `extrusionOk="0"`. On a shape
  with a fill, a path that fills and strokes becomes two, the outline alone (`fill="none"`) then
  the fill alone (`stroke="0"`); on a shape without one it stays one path, and that path is the one
  the filled shape fills (`sk-line` 3 against `sk-draw` 15, saved). A path that only fills or only
  strokes stays one of that kind (the arc's pie and its open curve, `sk-ui` 5). An ellipse's four
  arcs become four cubic Beziers per path; an open path stays open (`sk-ui` 6).
- **The generator** (`typeslides-model`, `geometry::sketch`) writes, from the stored geometry, the
  seed, the style, the size and the fill, the path PowerPoint saved for every sketched shape and
  picture of `saved/` but `sk-seed-1` (below), every coordinate to the EMU: the whole matrix
  (36 of 36), all 187 presets, every case of `sk-open`, the pictures and the placeholders. A
  normalised path's cubics are judged straight after the path is scaled to the shape:
  `irregularSeal1`'s side (8485, 21600) to (7715, 15627) in 21600 units misses the slope tolerance
  before scaling and passes it after, and PowerPoint drew it as a line. A split arc's pieces start
  and sweep at whole 60,000ths of a degree: without that rounding `circularArrow` ends an arc a unit
  apart and `flowChartMagneticTape` moves one control point of its third piece by a unit, which
  the jitter bounded by the control points carries to thousands of EMU.
- **A custom geometry keeps its closes and arcs as written** (`sk-cust`): a subpath closed before
  its last line is written closed there, the line after it drawn from the subpath's start and
  judged straight or not from the origin; three arcs of a sixth of a turn one after the other are
  three pieces, not the two one arc of half a turn would make. Two presets' standard definitions
  (`accentCallout1`'s closed line, `flowChartMagneticTape`'s four arcs) are drawn as one subpath
  closed at its end and one arc, as PowerPoint's own definitions state them.
- **A multiply-divide guide divides first** (`sk-guide`): `*/ x y z` is x · (y / z) in double, and
  the point is rounded half away from zero. In the 4 by 2.5 in box, multiplied first each guide
  below is a whole unit and a half exactly. Divided first, `*/ 207 w 5888` and `*/ 161 h 736` fall
  just under the half and stand at 128587 and 500062 EMU; `*/ 169 w 9984` and `*/ 119 h 544` fall
  just over it and stand at 61913 and 500063, in both saved paths. A product first rounded half
  away would give 128588 and 500063 for the first pair, one rounded half toward zero or to even
  61912 and 500062 for the second.
- **A sketch stating no seed** is drawn and written by PowerPoint with a seed it takes from its
  session (1890954071 in one); the path it wrote with that seed is not the one the seed draws.
  Opened again (`sk-seed-saved`, the saved copy), PowerPoint drew the path the generator makes
  from the seed it wrote, not the path it wrote with it.
- **A placeholder stating no geometry**: picking 곡선 on a title placeholder whose geometry comes
  from its master wrote the path generated from that geometry (a rectangle; an ellipse under a
  master whose title is one) and a sketch storing no geometry (`sk-ph-1`, `sk-ph-ellipse-1`).
- **Other cases.** With nothing stored, a custom geometry draws as it is (`sk-draw` 4, 11) and a
  preset draws nothing (`../unprobed-rows`, `sketch2`). A preset in `spPr` draws the stored geometry plain in the shape's box
  (`sk-draw` 10, `sk-line` 1 and 2). `lineSketchNone` draws the shape's own geometry (5).
- **The words** stand in the stored geometry's text rectangle, with the sketched path or a preset
  in `spPr` (`sk-text` 1 and 4 set them where the plain ellipse does, 2), not at the custom
  geometry's `l t r b`.
- **Where the style can be picked.** The format pane's 스케치 스타일 list (없음, 곡선, 자유형, 자유
  곡선) is disabled for a straight connector, an elbow connector and a shape whose preset is a line
  across or in the box; it is enabled for an arc, for an open custom path and for a picture.
- **A picture** takes a sketch as a shape does: picking 곡선 wrote the same extension (the
  picture's rectangle stored) and a custom geometry of the two generated paths (`sk-picture-1`, a
  picture counting as filled). PowerPoint cut the picture to the generated fill path and drew the
  line along the generated outline path, and drew the same page with a pentagon in `spPr` in
  place of the paths it wrote (0.000 pt apart).
- **Text boxes, placeholders and speech bubbles** take a sketch as a shape does. The 스케치 스타일
  list is enabled, and picking 곡선 wrote the extension and the generated path, for a text box with
  no fill and a filled one, for a body, centred title, subtitle, date, footer and slide number
  placeholder stating no geometry, and for the square speech bubble (`sk-kinds` 1 to 9). The text
  boxes store their rectangle; the placeholders store no geometry and hold the path generated from
  the rectangle they are drawn as. A text box with no fill holds one path; one with no fill element
  and no style counts as filled and holds two, as does a filled one (`sk-box` 1 to 3). Saving
  regenerates a text box's path at the height it states and keeps that height, though it is sized
  to its words (`spAutoFit`). The generator writes every one of these to the EMU.
- **A shape with no line** (`sk-kinds` 10, `a:ln` holding `a:noFill`): the format pane's 선 section
  shows only 선 없음, 실선 and 그라데이션 선, with no 스케치 스타일 row.
