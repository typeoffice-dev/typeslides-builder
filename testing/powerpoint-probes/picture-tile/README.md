# Picture tile probe

Settles how PowerPoint for macOS tiles a picture (`p:pic` whose `p:blipFill` holds `a:tile`)
against how it tiles a shape's picture fill, and how a picture file's stated resolution sets the
tile's size.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_deck.py` (python-pptx, lxml and Pillow) writes one slide per case: a 4 x 3 in frame at
(1 in, 1 in) tiled with the probe picture of `quadrants.py`, 40 x 20 px in four coloured
quadrants. The `pic-` and `sp-` cases come in pairs, the same `a:tile` on a picture and on a
rectangle's `a:blipFill`; the `res-` cases tile the picture at 100 % from files stating other
resolutions: a PNG's `pHYs` pixels per metre, a JPEG's JFIF density per inch or per
centimetre, or an uncompressed RGB TIFF's `XResolution`, `YResolution` and `ResolutionUnit`
(each tag stated or left out). `read.py` writes `readings.json`: each page's tiling pattern from the PDF (its step
in the picture's pixels and its matrix), the tile's size in 96 dpi pixels, the resolution the
pattern draws the picture at (72 / the matrix's scale), and the colour runs along a row and a
column of the frame in the 96 dpi PNG.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, PNGs by pdftocairo 25.12.0; the run
took 28 s in PowerPoint (the `pic-` and `sp-` cases were also drawn in an earlier run of 29 s
with the same result).

- Every `pic-` case drew the same pixels as its `sp-` case (0 pixels differ in the PNGs): a
  picture tiles by the picture fill's tile rule.
- A PNG's resolution is the whole number of dots per inch nearest its pixels per metre: 3779 and
  3780 tile at 96 dpi, 2834 and 2835 at 72, 3937 and 3938 at 100, 4000 at 102, 5905 at 150 and
  11811 at 300.
- A JPEG's density per inch is used as it is (96, 150), and a density per centimetre is not
  rounded: 37 and 38 tile at 93.98 and 96.52 dpi.
- A TIFF's resolution per inch is used as it is (72, 96, 150, 300, and 94.49 and 96.6 unrounded),
  and so is one in no unit (`ResolutionUnit` 1: 300) or with the unit left out (150). One per
  centimetre is converted to the whole number of dots per inch nearest: 37 and 37.8 tile at 94
  and 96 dpi. `XResolution` alone (150) tiles at 150 dpi down as well as across, and
  `YResolution` alone across as well as down: 150 and 192 per inch tile at 150 and 192 dpi, 150
  with the unit left out at 150, and 37.8 per centimetre at 96. 96 across and 192 down tile 40
  by 10 px, and a TIFF stating neither tag tiles at 144 dpi, unit or no unit. The whole deck,
  these cases with the earlier ones (which drew alike), was drawn again in one run of 109 s,
  PowerPoint and the reference tool's build together, and with the `YResolution`-alone cases in
  a run of 65 s that read every other case alike.

Not measured: a `pHYs` whose pixels per metre round to 0 dpi (under 20).

`typeslides-render` draws every `pic-` and `sp-` case and the 96 dpi `res-` case with 0 pixels
different from PowerPoint's PNG (through `typecore-svg` and rsvg-convert, at the same 96 dpi),
and lays the other `res-` cases at the same tile size (the `YResolution`-alone cases were not
drawn; the resolution `tiff_header` reads for them is pinned below); their pixels differ only where the two
rasterisers resample a picture drawn at a scale other than 1 (at most 103 levels in one channel,
on the edges inside the picture). The tests `a_picture_tiles_as_a_shapes_picture_fill_does`
(`crates/typeslides-render/src/picture/tests/mod.rs`),
`a_png_lays_at_the_whole_dots_per_inch_nearest_its_pixels_per_metre` and
`a_jpeg_density_per_centimetre_is_kept_unrounded` (`crates/typecore-render/src/picture_data.rs`)
and `a_tiff_lays_at_the_resolution_powerpoint_tiles_it_at`
(`crates/typecore-image/src/tiff_webp_tests.rs`) pin these readings.
