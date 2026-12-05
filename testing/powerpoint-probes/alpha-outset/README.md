# alphaOutset on screen

Reads the colour PowerPoint gives the pixels an `a:alphaOutset` with a positive `@rad` adds
around an element, from PowerPoint's own slide show on the main display.

```bash
../slideshow/run.sh ../../feature-deck/feature-deck.pptx feature-deck-plan.json <out-dir>
python3 -I ../vrt-variants/make_decks.py <deck-dir>
../slideshow/run.sh <deck-dir>/alpha-outset.pptx gradient-plan.json <out-dir>
```

`feature-deck-plan.json` shows slide 68 (`effects/source-pixel`) alone; `gradient-plan.json` shows
the `alpha-outset` deck of `../vrt-variants` (the outset rectangle filled by a red to green
gradient). Each takes one picture two seconds into the show.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2.

- `feature-deck-68.png`: the blue rectangle and the blue ellipse of `alphaOutset rad="95250"` are
  grown in black, the shape drawn over the growth in its own blue.
- `gradient.png`: along the row through the middle of the gradient rectangle, the pixels the
  growth adds left and right of it are `000000`; inside it the gradient runs from `FF0F00` to
  `12FF00`.
- The PDF PowerPoint saves stores each grown element as an image whose added pixels are black
  under the grown soft mask (no `/Matte`), so its 96 dpi rasters show the same black growth.

The growth is black whatever the element's colours; the renderer draws the element over the
black silhouette of the grown element (`crates/typecore-render/src/effects/dag.rs`).
