# Wipe over shapes with no width or no height

Settles which box PowerPoint reveals when a wipe entrance plays over a straight line (a shape whose
box has no height or no width) and over a point (no width and no height). The playback crate stretches
the texture a wipe reveals through over that box (`typeslides-playback/src/apply.rs`, `reveal_box`).

```bash
python3 -I make_deck.py <work-dir>/wipe-lines.pptx
../playback/run.sh <work-dir>/wipe-lines.pptx <work-dir>/wipe-lines.mp4
python3 -I read_movie.py <work-dir>/wipe-lines.mp4 <work-dir>/wipe-lines.json
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`make_deck.py` writes 25 slides over `latin-bullets.pptx`'s masters, each with its own light background
and one black shape wiped in by one click (`presetID` 22, 2 s): a horizontal line 400 pt long, a
vertical line 300 pt long and a point, each with a 10 pt stroke, wiped from the left, the right, the
top and the bottom, and a 400 x 200 pt box wiped from the left as the control; then, over the horizontal and the vertical line, the other filters that stretch a texture over the box (dissolve, random bars, split, wheel with one spoke) and the wipe leaving from the left and from the bottom. `read_movie.py` names
each frame's slide by its background pixel and prints how the box that the dark pixels cover grows.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.

- The horizontal line ends covering x 280 to 679 and y 265 to 274: its length and its 10 pt stroke
  centred on the line. A wipe from the left grows the box along x from 280 (one row of 10 pt at a
  time across the whole thickness) to 679 over 1.75 s, from the right the mirror. A wipe from the top
  grows it across y, 265 to 274, a row at a time, the whole length shown at once; from the bottom the
  mirror (the first row shown is 274).
- The vertical line is the same turned: x 475 to 484 and y 120 to 419; a wipe from the top or the
  bottom grows it along y (300 pt), from the left or the right across x (10 pt).
- The point (no width, no height) never shows a pixel, at the end of the effect either: nothing is
  drawn by a stroke with no length.
- The control box grows along x from 280 to 679 at the same pace.

The box a wipe reveals through is the ink's: the line's length and its stroke's thickness, half of
the thickness to each side of the line. A shape with no extent on an axis is revealed across the
stroke, not across the geometry's zero.

### The other texture-mask filters and the exit

Over the 10 pt lines, dissolve, random bars, split (`barn(inVertical)`) and wheel(1) each end on the
same ink box as the wipe (x 280 to 679, y 265 to 274 for the horizontal line, x 475 to 484, y 120 to
419 for the vertical one), and each fills it by its own pattern inside that box: random bars a whole
bar row at a time across the thickness (y 273 first on the horizontal line), split from the two ends
inwards along the length, wheel out from the middle, dissolve by scattered pixels. The wipe leaving
(from the left or the bottom) starts on the whole ink box and ends with none of it. No pixel of any
of them lies outside the ink box, so the stroke-thickness box of `reveal_box` holds for every
filter measured and for the exit.
