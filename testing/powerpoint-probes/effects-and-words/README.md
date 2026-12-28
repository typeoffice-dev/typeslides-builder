# Effects and words probe

What the effects of a shape and of a group do to the words, and what a shadow is cast from beside
another effect. `make_deck.py` writes `effects-and-words.pptx` (75 slides) and `cases.json`, the name
of each slide.

```bash
python3 make_deck.py <out>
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
- The outer shadow of letters with a glow is cast from the letters over the glow, as that of a face is.
  Their inner shadow lies nearer to the edge than it states, at about 0.3 of its distance on letters of
  40 pt, the one size measured (both on `text-effects/run-shadows` of the feature deck).
- A glow and an inner shadow under a half transparent fill show through the whole of it. Soft edges
  take away as much of one as of an opaque fill and leave its middle as it is.
- The glow, the soft edges and the blur of a group are drawn over all that it holds, its words among
  them: a glow goes round the words, and soft edges take away words without a fill under them, with
  their shadow and their reflection. Under soft edges and under a blur the words of all the children
  are then drawn once more, plain, over the group, those of a child that lies under another among them.
