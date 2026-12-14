# Morph content probe

Reads what PowerPoint for macOS does in a morph by object with what the rules of
`docs/design/playback.md` 「모핑」 compare beyond names and geometry: fills that are gradients, and
pictures that only their image can pair.

```bash
python3 -I fills.py <work-dir>/fills.pptx
python3 -I pictures.py <work-dir>/pictures.pptx
python3 -I groups.py <work-dir>/groups.pptx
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
