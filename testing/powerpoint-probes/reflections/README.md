# Reflections probe

Where the copy a reflection draws stands and what its fade runs across, and what the effects of a
group are cast from. `make_deck.py` writes five decks and what each slide states: `reflections.pptx` (39 slides: filled and unfilled boxes, words at
the top, the middle and the foot, outlines, paths off the box, turns, fades in other directions,
groups), `reflected-text.pptx` (53 slides: faces, sizes and lines of words, pictures, lines, groups,
glows and shadows, and reflections stated by runs of text), `reflected-effects.pptx` (48 slides:
reflections beside each other effect, of flipped shapes, of groups, and of runs in other
directions, scales and shears), `grouped-effects.pptx` (32 slides: the effects of groups whose
children touch, turn, or state effects of their own, a shadow beside a reflection, words whose
shadow is scaled or leans, and the fades of runs in other directions) and `reflections-away.pptx`
(34 slides: reflections at a distance in every direction, scaled, turned, blurred, with words, a line
and a glow, and runs underlined, highlighted and struck through beside effects). `read.py` lists the
picture PowerPoint lays for each reflection in its PDF export, in points.

```bash
python3 make_deck.py <out>
python3 -I read.py <out>/cases.json reflections <PowerPoint's PDF of reflections.pptx>
python3 -I read.py <out>/cases.json reflected-text <PowerPoint's PDF of reflected-text.pptx>
python3 -I read.py <out>/cases.json reflected-effects <PowerPoint's PDF of reflected-effects.pptx>
python3 -I read.py <out>/cases.json grouped-effects <PowerPoint's PDF of grouped-effects.pptx>
python3 -I read.py <out>/cases.json reflections-away <PowerPoint's PDF of reflections-away.pptx>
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
- A reflection at a distance fades from the line it is turned over about, halfway between the element
  and its copy: the element's outline counts for the fade's bounds as if it reached `dist / 2` further
  down, and the bounds are laid with the copy. The fade of a copy 80 pt away therefore begins 40 pt
  before the copy, whatever `dir` says, 20 pt before one half as high, and ends 40 pt past one that is
  not turned over. Lines of words, a glow and a shadow count with where they stand: words that run
  further down than `dist / 2` under the box begin the fade at their own foot.
- The opacity multiplies the element's own.
- `rotWithShape="0"` lays the copy about what the turned element covers on the slide, and its fade
  runs down the slide.
- An element is reflected with its glow, its shadow and its soft edges. The fade then also runs across
  the outline grown by the glow's radius, and across all of that moved by the shadow's offset and
  grown by its blur's radius; the copy is still laid about the outline alone, and soft edges leave
  the fade where it is. The shadow, moved or scaled, lies over the reflection.
- A shadow is cast from an element with its glow. A shadow that is scaled, leans or is turned over
  is not cast from words: words in a shape without a fill and a line cast none, and in an outlined
  shape the outline alone casts it.
- A group is one element: its shadow, its glow, its soft edges and its reflection are drawn from all
  of its children together and lie under all of them, and a copy is laid about the bounds of the
  children with their lines, those that paint nothing among them, of the lines of their words and of
  what a turned child covers.
  `rotWithShape` goes by the turn of the group. An inner shadow of a group draws nothing.
- A child's own glow is part of what the group's shadow is cast from, its own shadow and reflection
  are not. A group in a group draws its effects over those of the group around it. The distance of a
  child's reflection, or of a group's in the group, moves its own fade alone.
- A run's own reflection (`a:rPr/a:effectLst`) is drawn line by line. With `dist` 0 it is turned
  over about the baseline and shows nothing from under it. The baseline and the foot of the line
  are 8 pt of `dist` apart: at `dist` 101600 EMU the copy begins at the line's foot, at half of it
  halfway, whatever the size of the letters. The fade runs from there across the line above. A fade
  in another direction starts at that side or corner of the run's picture and ends short of the far
  one by the same share of its way, about 0.76 of it at `dist` 0.
- The highlight of a run, its letters and the lines under and through them are drawn in this order,
  each over its own shadow, glow and reflection: the shadow of the letters falls on the highlight, and
  that of an underline on the letters. All of them are turned over about the same line, with one fade.
