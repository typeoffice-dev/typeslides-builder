# Effects and words probe

What the effects of a shape and of a group do to the words, and what a shadow is cast from beside
another effect. `make_deck.py` writes `effects-and-words.pptx` (75 slides) and `cases.json`, the name
of each slide. `make_letter_shadows.py` writes `letter-shadows.pptx` (54 slides) and what each of them
states: the shadows of letters of 10 to 160 pt. `read_letter_shadows.py` reads them from the PDF
PowerPoint saves of it; `letter-shadows-readings.json` holds what it read of PowerPoint 16.114's.
`make_leaning_shadows.py` writes `leaning-shadows.pptx`, `leaning-reflections.pptx` and `leaning.json`, what each
of their slides states: shadows and reflections of letters and of a shape, scaled, skewed and moved. A shadow
without a blur is a path in the PDF PowerPoint saves, so its corners tell its place to a thousandth of a point.

```bash
python3 make_deck.py <out>
python3 -I make_letter_shadows.py <out>
python3 -I read_letter_shadows.py <out>/letter-shadows.json <letter-shadows.pdf> letter-shadows-readings.json
python3 -I make_leaning_shadows.py <out>
```

What PowerPoint 16.114 draws:

- The glow, the soft edges, the blur, the inner shadow and the overlay of a shape (`a:effectLst`)
  are its face's, the fill with the line. The words over it are drawn plain. A shape with neither a
  fill nor a line therefore shows its words alone, and the glow of an outlined one goes round the line.
- An `a:effectDag` is drawn over the face and the words together: its glow goes round both.
- An outer shadow and a reflection are cast from the face as the other effects leave it, and from
  the plain words. The shadow of a face with a glow is larger by the glow, that of a face with soft
  edges or a blur as soft as the face, and a line of 3 pt that soft edges of 10 pt take away casts none.
  A preset shadow is cast from the face without its glow and its soft edges, and from the words.
- Words with a glow or a shadow of their own cast the shadow of the shape with it.
- The outer shadow of letters with a glow is cast from the letters over the glow, as that of a face is
  (`text-effects/run-shadows` of the feature deck).
- The shadows of letters lie nearer than they state, and are less soft, the smaller the largest letters of
  their line are, whatever the size of the run. They go by the rise h of the line: how far its baseline lies
  under the top of a line 1.2 em high of those letters, `1.2 S - round(S (1.2 - a))` in points, `a` what the
  face puts of the 1.2 em over the baseline. An outer shadow of a distance or a blur d is drawn with 0 up
  to 0.4 pt and with `0.4 + (d - 0.4) (h / 72) ^ 0.7` pt past them (letters of 8 to 160 pt, alone and beside
  larger ones of five other faces, within 0.01 pt), an inner one with `d h / 108`. The direction changes
  nothing. A shape's shadows lie as far as they state.
- An outer shadow is scaled (`sx`, `sy`) and skewed (`kx`, `ky`) about the point `algn` names, the middle of
  the lower side where it names none, of the box of what casts it. That of letters is the box of their
  line: as wide as the words of the line, the spaces at its end left out, and from the top of the line 1.2 em
  of its largest letters down, whatever the spacing of its lines. With that point at the origin and y down, (x, y) lands at
  `(sx x + tan(kx) y, tan(ky) x + sy y)`; then the blur, which the scale leaves as it is, and the distance follow.
  An underline and a strike lean with the letters. `sx="0"` with `sy="0"` draws no shadow, and
  `rotWithShape` changes nothing for letters: their shadow turns with the body, and with vertical text.
- A reflection is scaled and skewed by the same map. That of letters is taken about the box of the run,
  0.6 em wider than its letters on both sides, and turned over at the baseline.
- A glow and an inner shadow under a half transparent fill show through the whole of it. Soft edges
  take away as much of one as of an opaque fill and leave its middle as it is.
- The glow, the soft edges and the blur of a group are drawn over all that it holds, its words among
  them: a glow goes round the words, and soft edges take away words without a fill under them, with
  their shadow and their reflection. Under soft edges and under a blur the words of all the children
  are then drawn once more, plain, over the group, those of a child that lies under another among them.
