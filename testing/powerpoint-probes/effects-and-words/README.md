# Effects and words probe

What the effects of a shape and of a group do to the words, and what a shadow is cast from beside
another effect. `make_deck.py` writes `effects-and-words.pptx` (75 slides) and `cases.json`, the name
of each slide. `make_letter_shadows.py` writes `letter-shadows.pptx` (54 slides) and what each of them
states: the shadows of letters of 10 to 160 pt. `read_letter_shadows.py` reads them from the PDF
PowerPoint saves of it; `letter-shadows-readings.json` holds what it read of PowerPoint 16.114's.

```bash
python3 make_deck.py <out>
python3 -I make_letter_shadows.py <out>
python3 -I read_letter_shadows.py <out>/letter-shadows.json <letter-shadows.pdf> letter-shadows-readings.json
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
- The shadows of letters lie nearer than they state, and are less soft, the smaller the letters are. An
  outer one draws the first 0.4 pt of its distance and of its blur as they stand and the rest times
  (size / 77 pt) ^ 0.7; an inner one draws both times size / 115.4 pt. Neither depends on the face or on
  the direction. A shape's shadows lie as far as they state.
- A glow and an inner shadow under a half transparent fill show through the whole of it. Soft edges
  take away as much of one as of an opaque fill and leave its middle as it is.
- The glow, the soft edges and the blur of a group are drawn over all that it holds, its words among
  them: a glow goes round the words, and soft edges take away words without a fill under them, with
  their shadow and their reflection. Under soft edges and under a blur the words of all the children
  are then drawn once more, plain, over the group, those of a child that lies under another among them.
