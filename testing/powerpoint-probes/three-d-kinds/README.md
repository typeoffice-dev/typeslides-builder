# 3D formats of pictures and lines probe

Settles how PowerPoint for macOS draws the 3D format (`a:scene3d`, `a:sp3d`) of a picture, an embedded
object's preview, a video's poster and a connector, what lies on the surface of a solid, the contour
round one its camera turns, and how high each bevel preset stands across its width.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes the decks below from the cases of `cases.py`, which `drawing.py` draws, and beside
each a file with the cell every case stands in. `run.sh` has PowerPoint draw them through
`testing/reference render`, one deck a lock hold, and `read.py` (PyMuPDF, NumPy, SciPy, Pillow) writes
`readings.json`. PowerPoint embeds each solid in its PDF as one 300 ppi image with a soft mask, and two
shapes drawn alike as one image object, so the readings take those images and never a page raster. Lengths
below are in pixels at 96 dpi, of which one is 3.125 pixels of an image.

| Deck | What it holds |
| --- | --- |
| `pictures` | pictures, most beside a shape filled with the same picture: a bevel with lines, crops, margins, tiles, turns and flips; clear and recoloured pictures; a turned camera with depth, bevel and side colour; perspective cameras; materials; shadows, glows, reflections, soft edges, the theme's effect style; a group's scene; gradients and patterns; the formats PowerPoint's picture styles are made of |
| `lines` | connectors: straight ones of five widths, elbows and curves, caps, joins, compound lines, arrow heads and dashes, straight on and turned, with gradients, patterns, effects, a contour and a group's scene |
| `flats` | a fill behind a flat picture; a scene with no format; lines aligned inside; compound lines; arcs and brackets with and without a fill; pictures that stay upright |
| `ole`, `video` | the embedded objects of `shapecrawler/009_table.pptx` and the video of `shapecrawler/040_video.pptx` given a scene, a depth and a bevel |
| `contours` | contours of 1, 2, 4 and 8 pt on blocks, discs, stars and frames, with bevels and lines, under twelve cameras |
| `edges` | a 24 pt contour on a shape with and without depth, and an outline that turns by angles from 5 to 75 degrees |
| `bevels` | every bevel preset, and wide bevels on four shapes under six cameras |
| `profiles` | every bevel preset 60 px wide and high over columns of colour, seen from 20 degrees to the side |

## Results

PowerPoint 16.114, macOS 26.1.

### What lies on a solid

- A solid carries the flat look of its shape, its fill or picture with its line on top, laid straight
  through its depth and lit: the face and the bevels show what stands at their place in the shape's box, and
  a side the colour at the outline, all along the depth. What is clear there is clear on the bevels and the
  sides too. A gradient, a pattern and a gradient line run over the bevels and the sides alike.
- A picture and a shape filled with it are one image (`alike` in `readings.json`, 20 of the 33 pairs; the
  images of nine more differ in at most 0.54 percent of their pixels). The four others are pictures with a
  line in a scene alone, whose line lies outside.
- The sides take `a:extrusionClr`, else the line's colour, else what lies at the outline.
- A solid with a line lays its fill and its picture in a box larger on every side by the line's outer half
  or 1 pt, whichever is less. A picture over a fill ends 0.7 px short of the edges of the solid, 0.8 px at
  its sides and 0.6 px at its top and bottom, and the fill shows there and on the sides.
- A camera with perspective shows the picture in perspective. A picture with `rotWithShape="0"` stays
  upright under the bevels, and a flipped shape shows its picture flipped.
- A half clear line, fill or picture is as clear on the face as on the bevels and the sides, and shows
  nothing of the solid behind it.
- What a light adds to a colour is as bright on a clear surface as on an opaque one.
- `metal` and `softEdge` over a picture are not what they are over one colour: `softEdge` does not whiten
  toward the edge, and `metal` adds 0.83 of the light `plastic` adds and 0.95 of that times the colour
  below it. `plastic`, `flat`, `dkEdge` and `clear` are.

### Pictures

- The line of a raised picture lies about its edge, or inside it with `algn="in"`, as a shape's does. In a
  scene alone, with no depth, bevel or contour, the whole line lies outside the picture, whatever `algn`
  says, and keeps its dashes.
- An embedded object's preview and a video's poster are raised as any picture.
- A flat picture with a fill in its `p:spPr` shows it over its whole outline, behind the picture: where the
  picture is clear and where its crop reaches past it.

### Lines

- A connector is raised as the area its line covers: with its caps, with corners that are sharp whatever
  the join, without its dashes, and with its arrow heads as one outline with the shaft, round which the bevel
  goes. A compound line is a bar for each stripe. A line shape is the same solid.
- In a scene alone a line is the flat one seen by the camera, dashes and soft edges included. A format with no
  scene raises nothing.
- An arc or a bracket with no fill is raised as a connector is. With a fill and a line, each open part is
  closed by its chord and grown by half the line's width, and what the flat look leaves clear stays clear.
  With a fill alone the closed part is filled whole.
- A compound line round a closed shape is one line.

### Where the camera looks

- The camera looks at the middle of what the flat look paints, not of the shape's box: of the line's outer
  edges, sharp corners included, or of the fill of a shape that fills part of its box and has no line. Past
  the end of a straight line the box reaches half the line's width to each side, and as far as the head is
  long where it has one. The middles were found from where the images of turned lines, arcs and brackets
  stand, within 0.3 px.
- The image of a solid is the box of the flat look seen from its front to its back, rounded out to whole
  pixels of the image with two more on every side, and the solid is cut there.

### Effects

- The shadow and the reflection of an element in a scene are those of its flat look, with its line and
  with no light on it, laid on the backdrop plane and seen by the camera.
- A solid has no soft edges and no inner shadow. A scene alone keeps the soft edges.

### Contours

- A contour is a tube along every edge that shows: a prism of six sides, its corners half the contour's width
  from the middle of the edge, hidden by the faces before it. Round the front and the back outline the corners
  point within the face, and along the depth up and down. Across an edge it covers the width times the greatest
  `|cos(t - 60k)|` (`tubes`, within 0.02 of the width). A ball as wide as the contour closes every corner.
- The solid moves back until nothing of it stands before the front of its space: by half the contour's width
  less the height of the bevel, if that is more than nothing.
- The edges are the outline of the front, which is the outer edge of a bevel, that of the back, the edges
  along the depth where the outline turns by 15 degrees or more (`ramps`: none at 10 and less, inward turns as
  outward ones), and where a round side turns away from the camera. The inner edge of a bevel has none.
- A `clear` solid shows all of its edges, those behind it through its faces.
- A contour takes no light and no opacity, and is black without a colour.

### Bevels

- `heights` holds how high each preset stands at every share of its width, from -1 at the outline to 0 at its
  highest place. `circle` is a quarter circle and `angle` straight. The face lies below the highest place in
  `relaxedInset` (0.358 of the height), `softRound` (0.666), `hardEdge` (0.175) and `slope` (0.989).
- `cross` and `divot` have upright walls, over which the phase of the columns loses whole turns; these are
  told by the outline standing at -1 and by the width of the walls seen from the side.
- A bevel is lit at the corners of its profile, and the light runs straight from each to the next: `circle`
  20 px wide turns at 1.5, 3.4, 5.8, 8.7, 12.1 and 16.1 px, the corners of a quarter circle in eight steps.

## What is drawn otherwise

- The cells of a pattern on a solid seen straight on are as large as on a flat shape and begin 0.681 pt from
  its left edge and 0.541 pt from its top; on a turned one they are 1.089 times as large. `typecore-render`
  lays them on the page's grid at their own size.
- A glow of 8 pt round a solid falls to half 4.7 px past its sides and 6.8 px past its top and bottom.
  `typecore-render` spreads it 5.25 px every way.
- The scene of a group looks at the middle of the group's box in `typecore-render`; the one connector alone in
  a group (`group`) stood as if it looked at the middle of what the connector paints.
- Soft edges of 5 pt on a line 20 px wide in a scene leave its middle about 0.8 opaque. `typecore-render`
  leaves 0.3 there, as it does on a flat line.
- The end of a turned arc leans by the chord of PowerPoint's own flattening, eight pieces to a quarter turn;
  `typecore-render` cuts it across the arc.
- The far left side and the bottom of a clear box, seen through its front, are paler and bluer in PowerPoint
  (`contours` 5, #6; `edges` 4, #4). `typecore-render` lights them as the sides facing the eye.
- The steep parts of a bevel many times higher than wide take less light in PowerPoint (`profiles`).
  `typecore-render` lights every slope past 75 degrees, of a bevel as high as it is wide, as one of 75.
- The light on the bevel round a curve runs on from edge to edge in PowerPoint. `typecore-render` lights each
  edge of the flattened curve by its own direction, which shows in the highlight of a metal.

`typeslides-render` pins these in `src/slide/drawer_tests/three_d` (`pictures.rs`, `lines.rs`, `effects.rs`,
`turned.rs`, `contours.rs`),
and `typecore-render` in `three_d`, `shape/painted.rs`, `fill/compound/tests.rs` and `picture`.
