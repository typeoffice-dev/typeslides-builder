# The blends of a fill overlay

What an `a:fillOverlay` makes of the fill under it, for its five values of `@blend`. `make_deck.py`
writes `overlay-blends.pptx` (34 slides): 22 fills, 16 greys, three colours and three half transparent
fills over white, under four solid overlays and two gradients for each blend; then the same fills in
ellipses and in boxes whose opacity rises from nothing to 100 %, under red of 50 %, for `over` and
`mult`. `read.py` reads the colours out of PowerPoint's pictures of the slides (960 by 720 px) and
writes `readings.json`.

Run from the repository's root, for a new output directory `<out>` outside the repository:

```
python3 -I testing/powerpoint-probes/overlay-blends/make_deck.py <out>
cd testing/powerpoint-probes/overlay-blends
python3 -I read.py <out>/cases.json <PowerPoint's pictures slide-N.png> readings.json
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
