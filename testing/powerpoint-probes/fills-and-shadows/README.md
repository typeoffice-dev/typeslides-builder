# Text fills, preset shadows and fill overlays probe

Settles what PowerPoint for macOS draws for three things `typeslides-render` once reported as
left out or approximated: text filled with a pattern, a picture or a group fill; a preset shadow
that scales or shears beside a scaled or skewed outer shadow; a fill overlay that paints nothing.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [--ours <dir>]
```

`make_decks.py` (python-pptx, lxml and Pillow) writes four decks, one slide per case, on a
10 x 7.5 in slide:

- `text-fills`: Arial Bold `H`s at 120 pt (100 pt in `text-picture-centred-tile`) filled through
  `a:rPr` with `lgCheck` in red on blue, with `lgCheck` stating one colour or none, with a picture
  stretched or tiled, or with `a:grpFill` inside groups filled solid, with a gradient or with a
  pattern, a group filled only by its outer group, an unfilled group, and no group. The picture is
  coded: red is its x and green its y over 256 x 256 px (64 x 64 px when tiled), so a pixel of ink
  tells where in the picture it came from.
- `preset-shadows`: a red 200 x 150 px rectangle with a blue `shdw3`, `shdw4`, `shdw9` or
  `shdw10` beside a green outer shadow scaled to 60 % about the top left, skewed 20 degrees, or
  plain.
- `fill-overlays`: a red (or white) 200 x 150 px rectangle under `a:fillOverlay` with a group
  fill (in a group filled green or with a gradient, and in no group), no fill, `lgCheck` stating
  one colour or none, and a picture fill with no blip; and rectangles filled with `lgCheck`
  stating one colour or none.
- `overlay-dangling`: an overlay and a run whose picture fill names a relationship the slide does
  not hold, in a deck of its own since PowerPoint might ask to repair it (it did not).

`read.py` writes `readings.json`: for a pattern-filled text box the `lgCheck` phase that best
explains its red and blue ink and the share it explains; for a stretched picture the box the
coded picture was laid over, fitted from the ink line by line and per half line (`width` and
`height` are per picture pixel, so the box is 256 times them); for a tiled picture the tile's
origin modulo the tile, line by line; for every case the colours drawn near it. With `--ours`
it also counts the pixels where `typeslides render`'s PNG of the same slide differs; the committed
readings are PowerPoint's alone.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, PNGs by pdftocairo 25.12.0.

- A stretched picture in text is laid over the line's box, the box a gradient takes
  (`typeslides-render` `text/gradient.rs`): from the line's first character (105.3 px, the box at
  96 px and its 9.6 px inset), as wide as the line's words (1.81 x 256 = 463 px, four `H`s of
  0.722 em at 160 px), 1.2 of the size tall (0.75 x 256 = 192 px) from the line's top (100.8 px).
  A wrapped run lays it once per line (the second line 230 px wide from 292.8 px), and two runs on
  one line, or a picture run after a black one, share the one box.
- A tiled picture in text starts its tiles at that box's top left corner on every line: the
  origin modulo 64 was (42, 37) on 120 pt lines, and on 100 pt centred lines 160 px apart
  (55, 37) and (24, 5), each line's own left edge and top.
- A pattern in text lies on the slide's grid: three boxes 2.5 pt apart all drew phase (0, 0) on
  the slide, explaining every pure red and blue pixel.
- A pattern stating no foreground draws it black and one stating no background draws it white, in
  text and on a shape alike.
- A run filled with `a:grpFill` draws nothing in every group case and outside any group. A run
  whose picture names no file draws no glyphs either; PowerPoint draws its missing-picture cross.
- A sheared or scaling preset shadow beside a scaled or skewed outer shadow is drawn as it is
  alone (`shdw3` beside the scaled shadow drew the same 7778 blue pixels as alone), and the outer
  shadow is drawn over it (`shdw10` under the skewed green shadow).
- A fill overlay with a group fill, no fill, a pattern stating one colour or none, or a picture
  with no blip or naming no file draws nothing: the red box stays 255 or 254 red, a white one 254
  white.

`typeslides-render` pins each of these: `text/fill_tests.rs`,
`a_sheared_preset_beside_a_scaled_outer_shadow_keeps_its_shear_under_it` in
`effects/tests/list.rs`, and `a_pattern_stating_no_colour_draws_black_on_white` and
`a_fill_overlay_painting_nothing_is_drawn_as_nothing_and_reported_as_nothing` in
`slide/tests.rs`. Against these renders, `typeslides render` draws the shadow slides to within 940 pixels
(450 past 64 levels, one-pixel rows along the copies' edges) and the overlay slides to within 0
pixels past 64 levels. The text slides differ by more: `typeslides render` draws Arial in the app font
set's substitute while PowerPoint draws Arial itself, and PowerPoint's PDF resamples pattern cells
that `typecore-raster` draws crisp, as on the feature deck's `fills/patterns`.
