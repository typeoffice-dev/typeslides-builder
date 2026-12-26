# Reflections probe

Where the copy a reflection draws stands and what its fade runs across. `make_deck.py` writes three
decks and what each slide states: `reflections.pptx` (39 slides: filled and unfilled boxes, words at
the top, the middle and the foot, outlines, paths off the box, turns, fades in other directions,
groups), `reflected-text.pptx` (53 slides: faces, sizes and lines of words, pictures, lines, groups,
glows and shadows, and reflections stated by runs of text) and `reflected-effects.pptx` (48 slides:
reflections beside each other effect, of flipped shapes, of groups, and of runs in other
directions, scales and shears). `read.py` lists the picture PowerPoint lays for each reflection in
its PDF export, in points.

```bash
python3 make_deck.py <out>
python3 -I read.py <out>/cases.json reflections <PowerPoint's PDF of reflections.pptx>
python3 -I read.py <out>/cases.json reflected-text <PowerPoint's PDF of reflected-text.pptx>
python3 -I read.py <out>/cases.json reflected-effects <PowerPoint's PDF of reflected-effects.pptx>
```

What PowerPoint 16.114 draws, for a box `T` to `B` down the slide:

- The copy is scaled, sheared and turned over about a point of the bounds of the element's path,
  painted or not, grown by the part of its line that lies outside it: half the line of a shape or a
  connector, the whole line of a picture. A box outlined with 24 pt is mirrored 12 pt under its
  foot, a path that fills the upper half of its box at the middle of the box. A scaled or turned
  over outer shadow is laid about the same bounds.
- The fade runs from `stA` at `stPos` to `endA` at `endPos` across those bounds together with the
  lines of the element's words, level before and after. The lines reach 0.6 em past their ends,
  0.3 em over the first and 0.6 em under the last. Words of 40 pt at the top of an unfilled box
  therefore begin 12 pt before the far end of the fade, and words at its foot 24 pt before its near
  end. Blur widens the picture and leaves the fade where it is.
- The opacity multiplies the element's own.
- `rotWithShape="0"` lays the copy about what the turned element covers on the slide, and its fade
  runs down the slide.
- A glow and a shadow of the element are reflected with it, and the fade counts the glow's radius.
- A group is one element: its copy is laid about the bounds of its children with their lines.
- A run's own reflection (`a:rPr/a:effectLst`) is drawn line by line. With `dist` 0 it is turned
  over about the baseline and shows nothing from under it. The baseline and the foot of the line
  are 8 pt of `dist` apart: at `dist` 101600 EMU the copy begins at the line's foot, at half of it
  halfway, whatever the size of the letters. The fade runs from there across the line above.
