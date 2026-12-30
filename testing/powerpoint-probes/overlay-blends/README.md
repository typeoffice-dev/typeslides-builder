# Fill overlays, and how far a gradient runs

What an `a:fillOverlay` makes of the fill under it, for its five values of `@blend`. `make_deck.py`
writes `overlay-blends.pptx` (34 slides): 22 fills, 16 greys, three colours and three half transparent
fills over white, under four solid overlays and two gradients for each blend; then the same fills in
ellipses and in boxes whose opacity rises from nothing to 100 %, under red of 50 %, for `over` and
`mult`. `read.py` reads the colours out of PowerPoint's pictures of the slides (960 by 720 px) and
writes `readings.json`.

`make_run_deck.py` writes `overlay-runs.pptx`, `letter-runs.pptx` and `tile-runs.pptx`: gradients of hard bands,
as a shape's own fill, as an overlay and in letters, for each kind of path, start, direction and tile. `read_runs.py` compares
PowerPoint's pages (96 dpi) with the rules under "How far a gradient runs" and writes `runs.json`; it needs
numpy and Pillow.

Run from the repository's root, for a new output directory `<out>` outside the repository:

```
python3 -I testing/powerpoint-probes/overlay-blends/make_deck.py <out>
cd testing/powerpoint-probes/overlay-blends
python3 -I read.py <out>/cases.json <PowerPoint's pictures slide-N.png> readings.json
python3 -I make_run_deck.py <out>
python3 read_runs.py <PowerPoint's pages p-NN.png of overlay-runs.pptx> runs.json
```

## Results

PowerPoint 16.114 for Mac, macOS 26.6.2. `A` and `a` are the opacities of the fill and of the overlay, `f`
and `o` a channel of their colours from 0 to 1, `p = A f` and `s = a o`.

- The result has the opacity `a + A - a A`: an overlay lies at its own opacity over the whole
  silhouette, whatever the opacity of the fill.
- `mult`, `screen`, `darken` and `lighten` are the blend modes of those names. A channel of the result
  times its opacity is `s (1 - A) + p (1 - a) + a A B(f, o)`, with `f o`, `f + o - f o`, the smaller
  and the larger of the two for `B`.
- `over` is a rule of its own for each channel: `2 p (1 - a + s) + s (1 - A)` where `p` is under a half,
  `2 p - 1 + 2 s (1 - p)` elsewhere, and the opacity of the result at most. An opaque grey of `808080`
  leaves an opaque fill as it is, and red of 50 % turns `777777` into `EE7777` and `888888` into
  `881010`.
- A gradient overlay follows the same rules with its own colour at each point, and so does a fill whose
  opacity changes along it: `over` changes its rule at the place where `p` reaches a half.
- Largest differences from these rules: 2 of 255 levels on opaque fills and 4 on half transparent ones
  under solid overlays; under gradients 7, and 2.7 rms over a box.
- At the edge of an ellipse PowerPoint's pictures hold one pixel darker than the colour inside, in
  every blend. TypeSlides gives such a pixel the colour inside it at the share the outline covers.

## How far a gradient runs

PowerPoint 16.114 for Mac, macOS 26.6.2; differences as the root mean square over a box, in levels of 255 on
bands of full colours, where a pixel's shift of a band counts 5 to 20.

- **Where a path starts.** At the part of the box its `a:fillToRect` leaves. A circle starts at the point the
  insets share the box at: `l / (l + r)` across, `t / (t + b)` down, and at the left or the top side where
  both of an axis are nothing. A path without an `a:fillToRect` starts in the middle.
- **`rect`** holds the first stop over all of that part and runs from each of its sides to the box's. Insets
  of nothing leave the whole box, which takes the first stop throughout.
- **`shape`** lays the shape's outline into boxes between that part and the whole box: rings of an ellipse in
  an ellipse, of a triangle in a triangle. In a rectangle it is `rect`.
- **`a:tileRect`** is the box a path ends on, and nothing is tiled: a circle ends on the circle round it,
  `rect` on its sides, in shapes, overlays and letters alike, while the start stays stated of the shape's box.
  `@flip` changes nothing. Past a circle lies the last stop. So the corner presets (`l="-100000"
  t="-100000"` beside a start at the top left corner) run from the corner to the one across. Past `rect` lies the last
  stop too, and past a side the start reaches the first, in tall boxes; in square and wide ones PowerPoint's PDF
  leaves part of that bare, and in letters it paints it in a stop between where the tile lies inside the line's
  box or starts at its corner. TypeSlides follows the tall boxes everywhere. No preset states such a tile, smaller
  than the shape.
- **Stops at one place.** A shape's own linear and circular fills change colour there without a blend. `rect`
  and `shape`, and every gradient of an overlay, draw the first of them and blend from it to the next place.
- **An overlay's circle** ends on the circle round the box wherever it starts. A shape's own ends on that
  circle too, but grows to 1 pt past a start that lies outside it. From a start outside, the overlay takes at
  each point the nearer of the two circles through it (`ends`, 1.1 to 5.8; `grows` is 55 and more there). SVG
  and PDF draw a gradient whose start lies in its end circle only: TypeSlides ends on the smallest circle that
  holds the start and meets the far side of the circle round the box, the same colours along the line through
  the start and the middle. Beside that line they differ, by 25.6 rms at most here (a square with the start 0.8
  of its height under it).
- **An overlay's linear gradient** runs as a fill's does, at the same angle and scaled alike.
- **In letters** the box is the line's (1.2 of the size high, as wide as the words). `rect` and `shape` are both
  the rectangle above. A circle whose insets leave a point is a fill's, with its hard changes; one whose insets
  leave a part of the box runs from the circle through that part's corners to the one through the box's, and
  draws the first of stops at one place alone.
