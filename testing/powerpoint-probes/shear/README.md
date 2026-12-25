# Shear probe

Reads how PowerPoint for macOS leans what an effect gives an `xshear` or a `yshear`: by how much and to
which side, about which point, and in which order with the turn, the size and the scale of the shape.
`docs/design/playback.md` states the rule the playback takes from it.

```bash
python3 -I make_deck.py <work-dir>/shear.pptx
../playback/run.sh <work-dir>/shear.pptx <work-dir>/shear.mp4
python3 -I read.py <work-dir>/shear.mp4
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
Each slide holds a box 240 by 120 px at (360, 210); its effect starts 500 ms after the slide, runs for
one second and stays. `read.py` needs numpy, ffmpeg and ffprobe.

## Results

PowerPoint 16.114 (build 16.114.26101123). In slide pixels (1280 by 720) the box is 320 by 160 about
(640, 360).

- A point that stands `(x, y)` from the shape's centre goes to `(x + xshear * y, y + yshear * x)`, both
  leans taken at once. `y` grows downwards, so an `xshear` above 0 takes the lower edge to the right: at
  0.5 the box's top edge runs from 440 to 760 and its bottom edge from 520 to 840.
- The size and the scale change along the shape's own sides first, then the shape's own turn, then the
  lean along the slide's axes, then the turn an effect gives it.
- A group leans as one about its own centre, and a text leans with its shape.
- The value runs from start to end at one speed.
