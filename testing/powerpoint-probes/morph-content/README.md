# Morph content probe

Reads what PowerPoint for macOS does in a morph by object with what the rules of
`docs/design/playback.md` 「모핑」 compare beyond names and geometry: fills that are gradients, and
pictures that only their image can pair.

```bash
python3 -I fills.py <work-dir>/fills.pptx
python3 -I pictures.py <work-dir>/pictures.pptx
python3 -I groups.py <work-dir>/groups.pptx
python3 -I kinds.py <work-dir>/kinds.pptx
python3 -I parts.py <work-dir>/parts.pptx
python3 -I outlines.py <work-dir>/outlines.pptx [counts | contours]
python3 -I mirrors.py <work-dir>/mirrors.pptx
python3 -I lines.py <work-dir>/lines.pptx
python3 -I flat.py <work-dir>/flat.pptx
python3 -I casts.py <work-dir>/casts.pptx
../playback/run.sh <work-dir>/fills.pptx <work-dir>/fills.mp4
../playback/run.sh <work-dir>/pictures.pptx <work-dir>/pictures.mp4
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
Each deck holds a still slide and a slide entered by a 2 s morph by object, so the morph runs from
2 s to 4 s of the movie. `ooxml-validate` refuses `p159:morph` inside `p:transition`, as for the
`playback-morph` deck; PowerPoint opens both decks.

## Results

PowerPoint 16.114 (build 16.114.26101123).

- Fills: the frame at 3.0 s draws each pair as the two fills crossfaded at the morph's progress.
  The box going from solid green to a magenta-cyan gradient reads (179, 58, 183) at its left edge
  and (34, 255, 188) at its right edge, the sRGB mix at progress 0.73 of both ends; a gradient
  into a gradient and a gradient into a solid fill read the same way.
- Pictures: a red and a blue picture with names of no use to the morph swap places between the
  slides; at 2.6 s the two pictures cross in the middle, so each pairs with the picture of the
  same image, not with the one in its place.
- Groups: a group of the same name on both slides whose children, a red and a blue box named
  "Red" and "Blue", swap places inside it (`groups.py`): at 2.6 s both boxes stand where they were
  and turn purple, so the children are not paired by their names; the group morphs as one element.
- Stacking: read per 50 ms where the two swapped pictures cross, the blue picture (above on the
  outgoing slide) covers the red one up to 2.65 s and the red one (above on the incoming slide)
  covers the blue one from 2.70 s, progress 0.485 and 0.529 on the morph's curve: paired elements
  stack as on the outgoing slide until half way and as on the incoming slide after.

### Kinds

`kinds.py` asks what a pair may be and how each part of it changes. The deck is the VRT case
`playback-morph-kinds`, read frame by frame.

- An element whose name begins with `!!` pairs with that name only: where the other slide has none, a box of the
  same colour and a picture of the same image fade out and in where they stand.
- Under one `!!` name a connector and a shape pair and their outlines morph. A group, a table and a picture pair
  with their own kind only: with a shape under the same name, and a picture with a shape filled with an image,
  the outgoing element fades over the first half and the incoming one over the second. Two groups and two tables
  cross-fade in their place.
- One plain name on two kinds joins nothing: the elements go on to the later rules, a picture to the picture of its
  image and an ellipse to the ellipse of its colour.
- Lines: a width and a dash cross-fade in place, and grow with a box that grows (「Lines」); a picture's line
  cross-fades and scales with the picture.
- Text moves with its shape; the words of a line that is wrapped anew go to their places one by one (「Parts」).
- Pictures: a crop moves evenly; a mirrored picture is squeezed through no width at all; a recolouring and an
  image filling its shape in another way cross-fade.
- Effects: shadows cross-fade; a glow on one side only fades.

### Parts

`parts.py` asks what becomes of the parts of one element: its text where some of it stays, its mirroring, and
what is drawn under and over an outline that changes. The deck is the VRT case `playback-morph-parts`.

- A shadow, a glow and a reflection stay under the outline all the way, and the text stays over it. The shadows of
  a box that grows cross-fade. The glow of a rectangle that becomes an ellipse goes round the outline between the
  two.
- Two sets of the same dashes around a box that grows cross-fade. The line of a mirrored picture is squeezed flat
  with the picture.
- Where the outline itself changes (a red rectangle of 4 pt into a blue ellipse of 16 pt) one line is drawn, its
  width and its colour between the two. Only on one outline in both boxes do two lines cross-fade, and each at
  its own width only while the box keeps its size (「Kinds」, 「Lines」).
- A shape mirrored on one of the two slides turns over in space, half a turn about the middle line of its box,
  seen by a camera 1.5 slide heights in front of the slide's middle: mirrored left to right its right side comes
  nearer, mirrored top to bottom its lower side. Mirrored on the outgoing slide it turns back the way it came,
  the other side nearer: the corners of `!!back` lie within 1.8 units of 960 from that and up to 24 from a turn
  the same way. Mirrored both ways it turns about the level line first and then
  about the upright one: the corners of the triangle `!!both` lie within a median of 1.5 units of 960 from that,
  within 9 from the next best order. It is turned in the plane, moved and stretched on top of that. Its shadow
  turns with it, its text does not. `mirrors.py` mirrors nine triangles on the outgoing slide or on both, each
  way into another: with each slide's half turn about each line taken from 0 or 180 degrees to the other's, the
  corners lie within a median of 1.9 to 3.0 units of 960, and 10 to 33 from every other order or way round.
- A mirrored group is squeezed flat: its boxes stand at `1 - 2p` of their distance from the middle line, without
  perspective, as a mirrored picture does.

- By object, two texts of the same characters go word by word, whatever their face, size, colour, bullets or
  direction: each word goes from its place to the other, grows from its size to the other and takes the colour
  between; in another face both drawings of it cross over at the size between. Bullets are no words: the two sets
  cross-fade with the shape. Texts that differ anywhere, by one more word or by a paragraph parted in two,
  cross-fade as a whole, each stretched into the box between, so an equal word stands there twice.
- By word the words go the same way, matched wherever they stand: `AEH KMN` into `KMN AEH` lets them cross. A
  word that a line breaks on one slide goes in two parts (`TV` and `W`).
- A text that turns, by its direction (`vert`) or with its box, turns as one body about its middle, which goes in
  a straight line: over a turn of 90 degrees the text cut out of the first frame and turned lies on every later
  one, its middle within 0.7 pt of the line.
- A text only one of the two shapes holds keeps its place and its size; it fades out over the first third of the
  way or in over the last, as an element without a pair.

### Lines

`lines.py` asks how wide a line is while its box changes its size.

- Around a closed outline the line keeps its share of the box, between the share on the one slide and on the
  other, across the box for its upright edges and down it for the level ones: from 4 pt around 80 by 50 into
  16 pt around 240 by 150 it lies within 0.25 pt of that, and the outer edge of a line of 8 pt around a box of 80
  by 160 that becomes 320 by 80 within 0.3 pt.
- In a box that changes its proportions the inner edge of the line is drawn twice, once as far in as the one line
  carried into the box reaches and once as far as the other, the two cross-fading, and not alike on opposite
  sides. The outer edge is one.
- A line that comes or goes is a ring as wide as its share grows from nothing, and its colour goes from the fill's
  to the line's.
- Equal dashes on both slides are drawn twice in that ring, each grown with the box, and cross-fade.

### Boxes without a side

`flat.py` morphs lines and shapes whose box has no height or no width on one of the two slides.

- Half the height (or the width) of a line that leans from a level (or an upright) one is
  `H·p + (d - w/2)·p(1 - p)`: `H` is that half on the other slide, `d` how far the middle of the box goes that
  way, `w` the width of the line on the slide where it is level. The middle goes straight. The seven lines of
  「uprights」 and 「levels」 agree within 0.3 pt in every frame: with `d` of 0, 80, 90 and 160 pt, up and down,
  lines of 2, 8 and 16 pt, and a line that leans more than its box is wide. A line on its way back takes the same
  course.
- A level line that becomes an upright one follows it in both directions, each for itself.
- A filled rectangle that opens from a box without a height is drawn with smears far outside of it. They are not
  followed: the rectangle opens in its box.

### Casts

`casts.py` turns a rectangle into an ellipse under eight pairs of effects.

- A glow, an outer shadow, a reflection, a soft edge and an inner shadow follow the outline between the two, and
  what the two slides cast from it cross-fades, also where the two effects differ in colour or place. A glow only
  one slide has fades in around that outline. The shadow of a line without a fill does the same.
- At some corners the shadow and the reflection of either slide stand a little off that outline, and a second
  lobe of the reflection shows below the first.

### Outlines

`outlines.py` morphs six boxes from outline to outline on each slide, 2 s a morph, dark on light, so the
edge of a box is the outline at that moment. `counts` holds regular polygons of 3 to 130 corners, `contours`
outlines of several figures, open ones and presets of several paths.

- The lines and curves of both outlines pair in their order from the first point on, whichever corner is
  nearest. An outline of `n` of them gives each a share of 60 steps: the `i`-th starts at step
  `floor(60 i / n)`, and past 60 those that start at one step share it evenly. Each is cut where one of the
  other outline ends, a curve at equal parameters.
- The closing line is one of them only where the last point is not the first; a line of no length that the
  file states counts too.
- An outline left open shares the first 39 steps among its lines, whether one, two, three or six, and the way
  back to the first point takes the other 21. Its line is drawn as far as its last point; where the other
  outline is closed, the line over the way back fades in or out with that drawing.
- With these the edges lie within 0.02 % to 0.1 % of the box from the frames.
- One figure around one that goes the other way round is a shape with a hole, whichever the file states first:
  the outer figures pair, and the holes. Two holes, figures beside each other and an inner figure that goes the
  same way round do not move at all: the two drawings cross-fade, also between two shapes of the same number of
  figures.
- A preset of several paths (can, cube, bevel) cross-fades, also into itself with another adjustment.
- Where one shape has a hole and the other none, the outer figures move while the drawing without the hole and
  the one with it cross-fade, and the hole moves evenly from a smaller place to its own. That place has the form
  of the outline without the hole and lies about its middle. It is about 0.45 of a triangle and of a rectangle,
  whatever the hole's own size and place, and 0.1 or less of a rectangle with one corner cut, of an octagon and
  of an ellipse. Its edges are blurred and folded. What decides its size was not found.
