# Picture effects on fills probe

Settles whether PowerPoint for macOS draws a blip's picture effects (the effects inside `a:blip`)
on every site a picture fill takes, not only on pictures.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_deck.py` (python-pptx, lxml and Pillow) writes one slide per case: the probe picture of
`../picture-tile/quadrants.py` (40 x 20 px, 96 dpi, four coloured quadrants) with one effect in its
`a:blip` (`a:grayscl`, `a:lum bright="50000"` or `a:alphaModFix amt="50000"`) on a picture
(`pic-`), a rectangle's picture fill (`sp-`) or the slide's background (`bg-`), stretched or tiled
at 100 %. `read.py` writes `readings.json`: the colour at the middle of each quadrant (of the frame
when stretched, of the first tile when tiled) in the 96 dpi PNG, and whether all four are grey.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, PNGs by pdftocairo 25.12.0; PowerPoint
was driven for 29 s, together with `miter-limit` and `picture-tile`.

Every site draws every effect, stretched or tiled, the same as a picture does: the grey scale
turns the quadrants into 54, 132, 18 and 237 grey on all five of its sites, the brightness and the
alpha give the same colours on every site to within one level. `typeslides-render` draws the
same colours on every case to within three levels (through `typecore-svg` and rsvg-convert).
`a_shapes_and_a_backgrounds_picture_fill_take_their_blips_effects` in
`crates/typeslides-render/src/picture/tests/sources.rs` pins that a shape's and a background's
picture fill, stretched and tiled, carry the blip's filter.
