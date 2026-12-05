# Axis-aligned edge probe

Settles how PowerPoint covers the pixels an axis-aligned edge cuts: black rectangles at fractional
pixel positions and sizes, read from PowerPoint's own drawing (a picture it saves and its window)
and from its PDF rasterized the way `testing/reference` makes the VRT references.

```bash
./run.sh <out-dir>
```

`make_decks.py` writes `edges.pptx` over the masters of `path-fill-modes.pptx` (as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it; a 4:3 slide, 960 by 720 pixels at 96 dpi) and
`boxes.json`. Slide 1 holds filled preset rectangles, slide 2 the same as custom geometry, slide 3
outlined rectangles and abutting blue and red pairs; each column moves its rectangle by a tenth
more of a pixel on both axes. Slides 4 to 6 repeat slides 1 to 3 inside one group of the slide's
size with a white slide-sized rectangle, the shape PowerPoint saves as a picture.

`run.sh` holds the PowerPoint lock (`/tmp/typeoffice-powerpoint.lock`) and works in a job folder
inside PowerPoint's container:

- `export.applescript` saves the deck as PDF and the group on slides 4 to 6 as PNG pictures, then
  closes the deck by name. PowerPoint 16.113 writes nothing for a presentation saved `as save as PNG`
  or `as save as JPG` (the command returns without an error), so the pictures come from
  `save as picture` on the group, which writes only when the file name is a POSIX path string.
- `show.applescript` shows slide 1 at 100 % in the deck's window without activating PowerPoint;
  `window-id.swift` finds that window and `screencapture -l` reads it from the window server
  without raising it (needs Screen Recording permission for the terminal). The deck is closed by
  name in the same lock hold.
- After an AppleScript error the dialog is cancelled (`TYPESLIDES_CANCEL_DIALOG` names another script
  than `../cancel-dialog.applescript`) and the deck closed by name before the lock is released.

`make_kinds.py` writes `kinds.pptx` over the masters of `vector-metafile.pptx` (same commit, same
slide size) and `kinds.json`: slide 1 groups rounded rectangles, rectangles turned by 90, 180 and
30 degrees and plain rectangles at widths a twentieth of a device pixel either side of 1.5; slide 2
groups horizontal, vertical and diagonal connectors and metafile pictures stroking a horizontal
and a vertical line with a hairline pen and a one-unit pen; slide 3 holds 2 by 2 tables edged at
one width each beside plain outlined rectangles of the same widths and phases; slide 4 holds
single shapes. `export_kinds.applescript` saves its PDF, the groups of slides 1 and 2 as pictures
and every shape of slides 3 and 4 as a picture alone; `run.sh` also captures the window showing
slide 3. The window captures are read when PowerPoint shows a window on screen and skipped
otherwise.

`read.py` (Pillow, `pdftocairo`) writes `readings.json`. For every filled rectangle and each axis it
reads the edge pair along the rectangle's middle line: the pixels painted, the pixels painted partly,
and whether the painted run is the centre rule's with an edge on a pixel centre resolved half down
(`ceil(x - 0.5)`) or half up (`floor(x + 0.5)`), computed exactly from the EMU the deck states.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, Retina display, `pdftocairo` 25.12.0.

- **Fills**: PowerPoint's picture of the grouped slides is 3300 by 2475 pixels (330 dpi). Of its
  140 edge pairs on slide 4 and 140 on slide 5, none has a partly painted pixel, and all 140 are
  the centre rule with ties half up; ties half down match 128. A pixel whose centre is on a left or
  top edge is left, one on a right or bottom edge is painted. Preset and custom geometry draw the
  same.
- **Window**: the window shows a slide pixel as 1.5 device pixels at 100 %. Its 140 edge pairs have
  no partly painted pixel; every edge falls on an even device pixel, so the window snaps to its
  logical pixels and gives no reading of the threshold.
- **PDF**: PowerPoint writes each rectangle at its exact position (the first one from 30.0 to
  37.68 px). Rasterized at 96 dpi, every one of its 140 edge pairs on slides 1 and 2 has a partly
  painted pixel.
- **Outlines** (slide 6): a rectangle's outline is drawn at a whole number of device pixels, at
  least one (1.146 device pixels wide draws 1, 2.0 draws 2, 3.438 draws 3, 4.0 draws 4, 4.583
  draws 5, 6.0 draws 6), the same at every phase, with no partly painted pixel. A band of `n` pixels
  around a line at `x` starts at `floor(x + 0.5) - floor(n / 2)`, in all 60 outlines read.
- **Abutting fills**: no pixel at a shared edge is painted as neither fill; the seam is one pixel
  boundary.
`read_kinds.py` writes `kinds-readings.json`: each outline's band across all four sides of a
rectangle (left and right along its middle row, top and bottom along its middle column), across a
connector, or across a metafile's lines, checked against the outline rule below; the partly
painted pixels around each shape; the same from the PDF rasterized at 330 dpi; each shape's
picture alone; and the vertical rules of each table and rectangle in the window.

- **Outline kinds** (pictures of the grouped slides 1 and 2): the outline rule, `n = max(1,
  round(device width))` pixels starting at `floor(c + 0.5) - floor(n / 2)` with no partly painted
  pixel, holds on every band read of plain rectangles turned by 0, 90 and 180 degrees (240 of
  240), of rounded rectangles' straight sides (160 of 160) and of horizontal and vertical
  connectors (80 of 80). Widths round half up: 1.45 device pixels draw 1, 1.55 draw 2, 2.45 draw
  2, 2.55 draw 3. A rounded rectangle's arcs, a rectangle turned by 30 degrees and a diagonal
  connector are anti-aliased. A rectangle's corner pixels are painted partly at some widths (127 at each
  corner of a 2 pixel band, 191 at the right-hand corners of a 1 pixel band), the sides between
  them whole.
- **Metafile lines**: a hairline pen and a pen one logical unit wide (one slide pixel) both draw
  one device pixel wide and are not moved onto the pixel grid: at half the phases the line paints
  two partly painted pixels.
- **Table rules** (window, 1.5 device pixels a slide pixel): anti-aliased. A 1/3 px rule paints one
  pixel at 128 or two at 64, a 1 pt rule (2 device pixels) three pixels with two partly painted at
  three of four phases, a 2 px rule four pixels with two partly painted at three of four phases.
  The rectangles beside them are crisp in the same window: 1, 2 and 3 pixels, none partly painted.
- **PDF outlines**: rasterized at the pictures' 330 dpi, every band of every kind has partly painted
  pixels; PowerPoint's PDF states each outline at its exact position and width.
- **A shape saved as a picture alone** (slide 4) has anti-aliased edges, which the grouped slide's
  picture does not, because the picture's origin is off the slide's pixel grid: it is the whole
  point at or before the shape's left and top edge, which at 330 dpi (4.583 device pixels a point)
  is a fractional device position. The shape is drawn crisp on the slide's grid and moved into the
  picture by that fraction: across each edge pair two partly painted pixels hold exactly the crisp
  width, and the values the model predicts are the values read on all 14 axes of the six squares
  and the one-square group (213 and 42 for the 7.68 px square at 30.3 px, 21 and 234 at 90 px, 85
  and 170 at 150 px), the far edge where the picture cuts it included. A slide-sized group starts at
  the slide's corner, on its grid, so its picture keeps whole pixels.

## The second outline-kind probe

```bash
./run_outlines.sh <out-dir>
```

`make_outlines.py` writes `outlines.pptx` over the same masters as the kinds deck and
`outlines.json`. Every slide is one slide-sized group with a white slide-sized rectangle, ten
copies of a shape a row, the n-th moved by n tenths of a pixel on both axes: slide 1 pictures
(`p:pic`, a white picture) with a line, upright and with rounded-rectangle geometry, and rectangles
filled with the picture (`a:blipFill`) with a line; slide 2 bent and curved connectors; slide 3 a
right triangle, a pentagon arrow, a snipped rectangle, a process box, a triangle and a
parallelogram; slide 4 inset lines (`algn="in"`) and dashed lines on rectangles; slide 5 rounded
rectangles round enough to be circles, ellipses and rectangles turned by 30 degrees; slide 6 a
shape with bent-connector geometry, a shape with the same path as custom geometry, bent connectors
flipped horizontally and vertically, and diagonal straight connectors; slide 7 pictures with a line
and inset lines at whole device-pixel widths. `export_outlines.applescript` saves its PDF and the
group on every slide as a picture; PowerPoint finishes writing a picture after the command returns,
so `run_outlines.sh` waits until each picture's size holds before copying it. `read_outlines.py`
writes `outlines-readings.json` from the pictures and `outlines-pdf-readings.json` from the PDF
rasterized at 330 dpi.

Results, PowerPoint 16.114, pictures at 330 dpi:

- **A shape filled with a picture** (`a:blipFill`) has the crisp outline of a plain rectangle:
  160 of 160 bands.
- **Other presets**: every straight side of the right triangle, the pentagon arrow, the snipped
  rectangle, the process box, the triangle and the parallelogram is crisp, 220 of 220 bands, and
  their slanted sides are drawn at the rounded width (the ink across them averages 4.95 to 4.99
  pixels over the ten phases for a 4.583 pixel line, 3.00 to 3.03 for a 2.55 pixel one).
- **Widths on curves**: a rounded rectangle's arcs and an ellipse are drawn at the rounded width
  (1.2 device pixels draw 1, 2.45 draw 2, 2.55 draw 3, 3.3 draw 3); a rectangle turned by 30
  degrees keeps the stated width (2.445 and 2.553 read).
- **A picture's line** (`p:pic`) lies outside the picture's frame, anti-aliased, `n =
  round(w)` pixels wide, centred on `floor(e + 0.5) - w / 2` on the left and top and
  `floor(e + 0.5) + w / 2` on the right and bottom, rounded to a quarter pixel (`e` the frame's
  edge, `w` the stated width): 280 of 280 bands, widths 1 to 6. The PDF strokes the frame grown by
  `w / 2` at the stated width, and a rounded-rectangle picture's outline offset outward by
  `w / 2`.
- **An inset line** on a rectangle is `n` pixels wide, centred on the whole pixel `E +
  floor((n - 1) / 2)` on the left and top and `E + 1 - floor(n / 2)` on the right and bottom,
  `E = floor(e + 0.5)`, so an odd width paints a half pixel at each side of its band: 280 of 280
  bands. A one-pixel inset line on the right lies outside the frame. The PDF strokes the rectangle
  inset by `w / 2 - 3048` EMU at the stated width, 1/300 inch outward of a true inset.
- **A connector** (`p:cxnSp`) is moved whole by `crisp_centre(x0) - x0` across and
  `crisp_centre(y0) - y0` down (`x0 y0` the box's top-left corner, `crisp_centre(c) = floor(c +
  0.5) - floor(n / 2) + n / 2`) and drawn anti-aliased `n` pixels wide: 240 of 240 bands of bent
  connectors, flipped either way. Its top segment is crisp whatever the flip; a segment a
  fractional number of pixels from the corner is not. A straight connector's one segment is crisp
  under this rule as under the outline rule. A curved connector is anti-aliased. A diagonal
  straight connector's ink across its middle row centres within a quarter pixel of the line moved
  by this rule (-0.25 to 0.25 px over 20 connectors) and up to 0.96 px from the line the deck
  states.
- **An open path in a shape** (`p:sp` with bent-connector or custom geometry) follows the
  outline rule on its first and last segments (60 of 60); its middle segment does at phases 0 to
  0.4 and lies half a pixel to the left, on a whole-pixel centre, at 0.5 to 0.9.
- **Dashes** at a rounded width keep the lengths of the stated width: a `dash` line 2.55 device
  pixels wide repeats every 17.85 pixels (10.2 on, 7.65 off), not every 21.

## The outline-context probe

```bash
TYPECORE_FONTS=<app font set> ./run_contexts.sh <out-dir>
```

Reads whether PowerPoint draws by the outline rules above in the places a slide's own shapes are
not. `make_contexts.py` writes a deck `typeslides export` builds (`$TYPESLIDES_CLI`, default `target/release/typeslides`)
beside copies of the feature deck's `theme.ts`, `check.tsx` and `masters/`, and `contexts.json`:
slide 1 is one chart frame of the slide's size, white, whose user shapes (`c:userShapes`) are the
probe rows (straight connectors 2.9 degrees off the axis dashed and solid, a flat straight
connector, ellipses at 2 pt and 2.55 device pixels, a rectangle at 2.55 device pixels and a right
arrow at 2 pt); slide 2 is a slide-sized group of the same shapes as the slide's own at the same
places, with flat curved connectors at 6.875 and 2 device pixels and a straight connector 2.9
degrees off the vertical; slide 3 is the feature deck's `drawing/diagram-cache` diagram, its parts
as PowerPoint saved them, its frame on a 12 pt boundary; slide 4 a slide-sized group of that
diagram's shapes as the slide's own. Each row holds ten copies, the n-th moved by n tenths of a
pixel. `run_contexts.sh` saves the PDF and shape 1 of each slide as a picture through
`export_outlines.applescript` under the lock, and `read_contexts.py` writes
`contexts-readings.json`: across each line its ink and the centre of that ink against the stated
line and the line the connector rule moves, the ink across each ellipse, the band across each
rectangle's and arrow's top side, the pixels differing between the chart's picture and the
slide's, and each diagram arrow's shaft edges in both pictures. A chart frame of the slide's size
gives a picture on the slide's pixel grid; the diagram's picture starts where its shapes' ink
starts, off the grid, so its edges are read against the slide's as a constant shift.

Results, PowerPoint 16.114, pictures at 330 dpi:

- **A chart's user shapes** are drawn by the slide's rules. A connector is moved whole: the
  centres of the slanted connectors lie 0.06 to 0.09 px from the moved line and 0.28 to 0.48 px
  from the stated one, the flat one on the moved line; widths round (10 for 10.31, 5 for 4.58);
  an ellipse is drawn at the rounded width (ink 9.0 for 9.17 and 3.0 for 2.55, no partly painted
  pixel); a rectangle's and an arrow's straight sides are crisp. The chart's picture and the
  slide's differ in no pixel on ellipses, rectangles, arrows and the flat connector, except one
  rectangle whose edge falls on a tie (874.5 device pixels) that the anchor's fraction rounds the
  other way, and in 4 to 19 pixels on a slanted connector.
- **A diagram's shapes** are drawn by the slide's rules: the process diagram's arrow shaft spans
  538.494 to 673.506 against 538 to 673 on the slide, 135.01 pixels high where the crisp rule
  gives 135 and the stated line 134.85; the shift is the picture's origin.
- **A flat curved connector** (`curvedConnector3` of height 0) is moved whole as a connector is:
  its ink centres on the moved line at 6.875 and 2 device pixels, 7 and 2 pixels wide.
- **An unfilled right arrow's** shaft side is not crisp: at every phase it paints 10 pixels, the
  top one at 64 and the bottom one at 191, 9 pixels of ink, on the slide and in a chart alike; where
  the band lies against the stated side is not settled by these ten phases. A filled one is crisp
  exactly.

## The third outline-kind probe

```bash
TYPECORE_FONTS=<app font set> ./run_remaining.sh <out-dir>
```

`make_remaining.py` writes `remaining.pptx` over the same masters as the second probe and
`remaining.json`, every slide one slide-sized group with ten copies of a shape a row, the n-th moved
by n tenths of a pixel: slide 1 right arrows unfilled and filled, a left and an up arrow unfilled,
and open and closed custom paths along the right arrow's shaft; slide 2 the layered presets
`cube`, `can`, `bevel` and `foldedCorner`, unfilled; slide 3 flat straight connectors with an
arrowhead, with none and with compound lines, a bent connector with an arrowhead and turned by 90,
180 and 270 degrees, a flat straight connector turned upright and flat curved connectors at 2, 4
and 4.583 device pixels; slide 4 compound inset lines, inset lines on a shape with a 3D scene, the
same lines centred and inset lines on a filled shape; slide 5 dashed rectangles, a dashed open
path and open paths of bent-connector shape; slide 6 pictures with a line and rounded-rectangle,
ellipse and triangle geometry beside an upright one. `run_remaining.sh` saves the PDF and every
group as a picture through `export_outlines.applescript`, waits for each file's size to hold
(`../wait-written.sh`), renders the deck with `typeslides render --scale 3.4375` (`$TYPESLIDES_CLI`, default
`target/release/typeslides`) and has `read_remaining.py` write `remaining-readings.json`: the band across
each straight side named for its kind, its edges against the stated side, every side compared with
TypeSlides's and the pixels differing round each shape. A dashed rectangle is read on all four
sides from the corner each starts at. `pixels.py` reads the pictures through `sips`, with no image
library.

Results, PowerPoint 16.114, pictures at 330 dpi:

- **A shape's outline is its geometry fitted to a box on the grid.** PowerPoint moves each of the
  box's four edges to where a band of `n` pixels about it centres, `floor(c + 0.5) - floor(n / 2) +
  n / 2`, evaluates the geometry in that box and strokes it anti-aliased `n` pixels wide. A side on
  the box is crisp; a side inside it lands where the fitted geometry puts it: the shaft sides of
  right, left and up arrows (100 of 100 bands), a cube's front face (40 of 40), a bevel's inner
  sides at 1 pt (40 of 40), a closed custom path's sides inside its box (20 of 20) and the middle
  segment of an open path (50 of 50), which the second probe left unexplained. An unfilled right
  arrow's shaft side is therefore painted over `n + 1` pixels with a partly painted pixel at each
  end at most phases: the box rule, not a rule of the arrow's. The guides are evaluated in the moved
  box (a cube's depth from the moved box's shorter side), so fitting the stated geometry to the box
  by scaling each axis misses such a side by up to 0.126 pixel.
- **Layered presets** follow the same rule on every one of their paths.
- **A connector with an arrowhead** keeps the connector rule (20 of 20), and its head moves with the
  line: the head's ink centres on the moved line in every phase. A compound line's whole band lies
  where the connector rule puts a single line of its width. A flat curved connector at 2 and 4
  device pixels draws as TypeSlides's within no pixel.
- **A compound inset line** on a rectangle lies a whole pixel further in than a single inset line,
  on every side at 6 and 7 device pixels and every phase, its corners square.
- **A bent connector turned** by 90, 180 or 270 degrees has its band where an unturned one has it;
  only its round joins differ, every corner pixel covered in eighths (a multiple of 32), where an
  unturned connector's corners take any value.
- **A picture's line on other geometry** lies outside, `n` pixels wide: the straight sides of a
  rounded rectangle (120 of 120 bands) and a triangle's base (30 of 30) by the rectangle's rule.
- **A rectangle's dash pattern** starts at its top-left corner and runs clockwise, in the pictures and
  in the PDF alike (five dash styles).

## The fourth outline-kind probe

```bash
TYPECORE_FONTS=<app font set> ./run_residue.sh <out-dir>
```

`make_residue.py` writes `residue.pptx` over the same masters as the third probe and `residue.json`,
every slide one slide-sized group with ten copies of a shape a row, the n-th moved by n tenths of a
pixel: slide 1 inset and centred lines on unfilled rectangles with a 3D scene at 3, 4, 4.583 and
2.55 device pixels, beside flat inset lines; slide 2 `dbl`, `thickThin` and `tri` lines 9.167
device pixels wide on flat straight connectors, centred on rectangles and inset on them; slide 3
arrowheads on a shape's open path, straight connectors with a tail turned by 90 and 180 degrees and
rectangles turned by 90 and 180 degrees. `run_residue.sh` saves the PDF and every group as a
picture as `run_remaining.sh` does, renders the deck with `typeslides render --scale 3.4375` and reads both
through `read_remaining.py` into `residue-readings.json`.

Results, PowerPoint 16.114, pictures at 330 dpi:

- **A compound line's gaps** lie at their fractions of the rounded width: a `thickThin` line 9.167
  device pixels wide is drawn 9 pixels wide, its thick line 5.4 pixels and its gap 1.8, on a
  connector, centred on a rectangle and inset on it alike.
- **A line in a 3D scene** is drawn from a raster of the scene on whole pixels: a centred line's
  outer edge lies on the whole pixel `floor(e - w / 2)` (`ceil` on the right and bottom), at
  every phase and width read, and its inner edge one stated width in, anti-aliased over two pixels.
  An inset line lies about the edge too, 0.2 to 0.8 pixel further in than the centred one with
  both edges anti-aliased, the same at every phase. The PDF holds such a shape as a picture.
- **An arrowhead on a shape's open path** moves with the fitted line: its ink centres within 0.05
  pixel of TypeSlides's head moved by the same map.
- **A turned straight connector with a tail** and **a rectangle turned by 90 degrees** draw as
  TypeSlides's within no pixel; a rectangle turned by 180 degrees differs in its round corners
  alone, covered in eighths as a turned bent connector's are.

## The fifth outline-kind probe and the coverage probe

```bash
TYPECORE_FONTS=<app font set> ./run_residue2.sh <out-dir>
TYPECORE_FONTS=<app font set> ./run_coverage.sh <out-dir>
```

`make_residue2.py` writes `residue2.pptx` and `residue2.json`: slide 1 open arrowheads at every
width and length on straight connectors 6 pt wide and at two sizes 2 pt wide, beside a stealth head;
slide 2 circles turned by 0, 90 and 180 degrees, a rounded rectangle, bent connectors and
rectangles 6 pt wide turned by 0 and 180 degrees; slide 3 centred and inset lines on unfilled
rectangles in a 3D scene at 1, 2, 5, 6, 8 and 12 device pixels; slide 4 inset `dbl` lines on
rectangles of four heights. Slide 1's first row starts 40 px down, so no head reaches past the
slide's top and the group's picture keeps the slide's pixel grid (a picture whose group reaches
past the slide starts on a whole point above it, off the grid). `make_coverage.py` writes
`coverage.pptx` and `coverage.json`: unfilled rectangles with a 2 pt line turned by 7, 23, 30, 45
and 61 degrees, filled rectangles turned by 7 and 30 degrees, and straight connectors across boxes
of four slopes, every edge's place known exactly. Both scripts run and read as `run_residue.sh`
does, into `residue2-readings.json` and `coverage-readings.json`.

Results, PowerPoint 16.114, pictures at 330 dpi:

- **A line's coverage is counted by eight samples.** Every partly painted pixel of a shape's or a
  picture's line, turned or not, dashed or solid, is a multiple of 32 levels; a fill's edge, an
  arrowhead, a line stopped under its arrowheads or split into compound lines (which PowerPoint
  draws as filled outlines) and a line in a 3D scene are not. The samples lie one on each row and
  column of eighths of a pixel, the `i`-th at `((2i + 1) / 16, (2 * ((3i + 3) mod 8) + 1) / 16)`:
  99.4 % of the pixels the slanted lines' edges cross hold that count exactly, at all five
  angles; no regular grid, no rounding of the covered area and no other fixed eight-point pattern
  found by search reaches 92 %.
- **An open arrowhead's arms** are as wide as the line's whole width (27.5 device pixels draw 28,
  9.167 draw 9), the tip placed so the miter's outer point stays on the line's end; the mean error
  across the arms' edges is 0.02 to 0.15 at the whole width against 0.03 to 0.22 at the stated
  width. What is left is
  the back of the arms' round caps, a pixel further back in PowerPoint's at the small and medium
  widths 6 pt wide.
- **A 6 pt line at 330 dpi** (27.5 device pixels, halfway between two widths) is drawn 27 pixels
  wide about a pixel's edge when sampled, where its band is placed as one 28 pixels wide; drawn as
  a filled outline (with an arrowhead) it is 28 pixels wide.
- **An inset line in a 3D scene**, in the PDF's 300 dpi raster of the scene, starts 1/300 inch
  outside the rectangle and runs one stated width inward, on the path the PDF strokes a flat inset
  line on; in the pictures its outer edge lies on the same whole pixel at every phase, within 0.1 to
  0.5 pixel of that path's edge rounded to the nearest whole pixel.
- **A 3D scene's inner edges are soft.** A centred line's inner edge spreads over two pixels at
  some widths and not at others (5 and 12 device pixels end crisp, 2, 6 and 8 spread 0.2 of a
  pixel onward), the same at every phase, and an inset line's outer edge spreads too. The PDF's raster
  of the same scene has one partly painted texel at the inner edge. Neither resampling that
  raster to 330 dpi (by area, bilinear or nearest) nor a device-resolution raster shifted and
  filtered bilinearly gives the picture's values; the spread is not drawn.
- **An inset `dbl` line 6 device pixels wide** draws 2-2-2 on every vertical side, and on a
  horizontal side either 2-2-2 or 3-1-3, one pixel further out at some phases. Which one depends on
  where the side lies on the slide, not on its phase, height or fraction: a top side at 20.3 to
  20.9 px and at 120.0 to 120.2 px draws 3-1-3, one at 20.0 to 20.2, 70 to 71 and 120.3 to 120.9 px
  does not, the switches falling between 69.44 and 69.78, 413.19 and 413.53, and 503.3 and 503.6
  device pixels. No rule of the shape's own geometry gives it; it is not drawn.

## The sixth residue probe

```bash
TYPECORE_FONTS=<app font set> ./run_residue4.sh <out-dir>
```

`make_residue4.py` writes `residue4.pptx` and `residue4.json`: slide 1 holds 600 unfilled rectangles
40 by 8 px with an inset `dbl` line 6 device pixels wide, their tops and bottoms spread over the
slide's height a tenth of a device pixel apart; slide 2 the same heights in three columns far apart;
slide 3 centred lines on rectangles in a 3D scene at 2 to 12 device pixels by halves, ten phases each.
`read_residue4.py` reads the painted runs across each `dbl` side and the grey levels across each 3D
line's top side, PowerPoint's beside TypeSlides's, into `residue4-readings.json`.

Results, PowerPoint 16.114, pictures at 330 dpi:

- **The 6 px inset `dbl` line** draws 3-1-3 on 521 of the 1500 horizontal sides and 2-2-2 on the rest,
  every pixel fully painted or not at all. Which one does not depend on the side's place across
  (slide 2: equal heights at 60, 400 and 800 px always agree) and repeats every 11.0 device pixels of
  height, the beat of a 300 dpi grid against the picture's 330 dpi. Within that period the outer edge
  moves a pixel out (215 of 750 top sides) or the inner edge a pixel in (53); one interval of the beat
  phase predicts 93 to 95 % of them, 86.6 % of whole sides with all four intervals, and no rounding of
  the four band edges to the 300 dpi grid and then to the picture's grid predicts more than 73 %. Bands
  kept 2 px wide after the line's start is snapped to the 300 dpi grid, a pixel painted when a band
  covers a set share of it, predict 49 % (65 % without the snap).
- **A 3D scene's centred line** has its inner edge spread over two pixels at most widths, the same at
  every phase: at whole widths of 2, 3, 4, 8, 9, 10, 11 and 12 device pixels the last full pixel keeps
  0.82 to 0.97 of its coverage and the next takes 0.12 to 0.26, at 5 and 7 pixels 0.03 and 0.09 move,
  at 6 pixels none; at half widths the partial pixel is within a few levels of a sharp edge's. A source
  raster of the line at a lower resolution, aligned with the outer edge and resampled bilinearly, comes
  within 7.6 levels rms of these profiles, against 8.9 for the sharp edge drawn now; that source is
  1.15 times the picture's resolution. The PDF holds every shape of slide 3 as a 300 ppi image with a
  soft mask, yet the same resampling of a 300 ppi source comes to 13.9 levels, no closer than a sharp
  edge at the line's width (13.7).

## The sixth outline-kind probe

```bash
TYPECORE_FONTS=<app font set> ./run_residue3.sh <out-dir>
```

`make_residue3.py` writes `residue3.pptx` and `residue3.json`: slide 1 unfilled rounded rectangles,
ellipses, triangles and right arrows with an inset line 2 pt wide, single, `dbl` and `thickThin`;
slide 2 convex presets (pentagon, hexagon, octagon) and presets with a corner bending in (plus,
star, chevron, left arrow) with a single inset line, and a hexagon and a chevron with a `dbl` one.
It runs and reads as `run_residue.sh` does, into `residue3-readings.json`.

Results, PowerPoint 16.114, pictures at 330 dpi:

- **An inset line on other geometry** lies on the geometry moved in by half its width, uncut, a
  compound one split at its fractions of the whole width. A side on the frame takes the
  rectangle's inset rule: a single line on convex geometry the rule of one line, the band of a
  rounded rectangle's, an ellipse's and a pentagon's left side centred on `E + floor((n - 1) / 2)`
  at every phase, the moved geometry fitted by its own box (a triangle's slanted sides then lie
  2.08 pixels in, not 4.58: 216 differing pixels a row against 21 000 for the frame's box); a
  single line on geometry with a corner bending in, and a compound line on any, the compound rule,
  a pixel further in, the frame moved in by half the width fitted to it (a right arrow's shaft side
  4.75 pixels below the stated side).
- A convex shape's single inset line is covered by eight samples, as every shape's line; the
  others are mixed.

## The dense-dash probe

```bash
TYPECORE_FONTS=<app font set> ./run_dense.sh <out-dir>
```

`make_dense.py` writes `dense.pptx` and `dense.json`: flat straight connectors 80 px long and 2 pt
wide with a custom dash (`a:custDash`) of dash and space 100, 10, 1, 0.1 and 0.001 % of the width
each, one of 1 % and 3 %, and a solid one. It runs as `run_residue.sh` does.

Results, PowerPoint 16.114, pictures at 330 dpi: a pattern far finer than a pixel is drawn at the
share of it the dashes cover, the line's ink across each column averaging 4.50 to 4.54 of the solid
line's 9.00 for a 1:1 pattern down to 0.001 % of the width and 2.26 for a 1:3 one, each column
covered by its own count of samples (64 to 160 levels for 1:1). TypeSlides strokes such a line as
its solid line at that share of its opacity once its dashes would number more than 100 000, so no
stroker is handed them.
