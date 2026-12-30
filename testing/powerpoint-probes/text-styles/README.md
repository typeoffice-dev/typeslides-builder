# Text styles probe

Which text style the words of a shape, a table cell, a title or body, a notes page, a SmartArt and a
locked canvas end in, where the master and the presentation state one, state little of one, state an
empty one or leave the element out.

```bash
python3 -I make_decks.py <dir> [<case>...]
```

Without a case all of them are written. The notes decks and those with a SmartArt are made of
`corpus/decks/tika/testPPT_diagramData.pptx`, the others of `package-files/binary/powerpoint/backgrounds.pptx`
with its slides replaced, both under `testing`. The styles have looks of their own: the master's other
style is italic, right-aligned, accent 2 and Courier New; the default text style is bold, underlined,
centred, accent 3 and Impact; the notes style is italic, justified, accent 1 and Verdana. Sizes differ
level by level, and `tx1` of the theme is green (00AA00).

| Case | Decks | What they hold |
| --- | --- | --- |
| `other` | `other-full`, `other-some`, `other-bare`, `other-none` | Text boxes and shapes that are no placeholder (on the slide, grouped, on the layout and the master), levels 2 and 3, a shape with a font reference, a table cell, and `dt`, `ftr`, `sldNum` placeholders, under a default text style that states all, some, `a:defPPr` alone or is left out |
| `cell` | `cell-full`, `cell-none`, `cell-some`, `cell-empty` | Tables with no style, `No Style, No Grid` and `Medium Style 2`, beside a shape, under an other style that states all, is left out, states italic alone or is empty |
| `styled` | `styled-full`, `styled-none` | Table styles with no text style, bold alone, a colour alone and an unknown ID; long words in a narrow cell and shape |
| `breaks` | `breaks-other`, `breaks-default`, `breaks-neither` | `latinLnBrk` stated by the other style, the default text style or neither, each the other way round |
| `words` | `words-default`, `words-no-default`, `words-no-other`, `words-neither` | A title, a body, a shape and a cell with long words and with kerning pairs, where the styles state a size, a colour and a font alone, with the default text style and the other style there or left out |
| `titles` | `titles-size`, `titles-empty`, `titles-none` | The master's title and body styles stating 30 pt alone, empty or left out |
| `notes` | `notes` | A notes page and the notes master, with a shape of their own each, under a notes style, a default text style and an other style that state a look each |
| `notes-stated` | `notes-some`, `notes-empty`, `notes-none` | A notes style that states italic alone, is empty or is left out |
| `diagram` | `diagram-stated`, `diagram-none` | A SmartArt with long words and no drawing part, so that PowerPoint lays it out, where the default text style and the other style state a look each and let words break, and where both are left out |
| `canvas` | `canvas-stated`, `canvas-none` | Shapes of a locked canvas under the same two pairs of styles: words that state nothing, levels 1 to 3, long words and kerning pairs |

## Results (PowerPoint 16.114 for Mac, 2026-12-30)

Read from the PDF PowerPoint exports and from the file it saves again. Notes pages are read from the size,
face, bold, italic and alignment PowerPoint reports for their words. PowerPoint's interface was Korean;
the `latinLnBrk="1"` of the built-in levels may depend on it, and only this was measured.

### Shapes and small placeholders

- Shapes that are no placeholder (text box, grouped, on the slide, the layout and the master) and the
  placeholders `dt`, `ftr`, `sldNum` take the presentation's `p:defaultTextStyle` and nothing of the
  master's `p:otherStyle`. The shape's font reference gives face and colour over it.
- A stated style is the whole style, `a:defPPr` alone included: what it leaves out is 18 pt, Arial,
  black (not `tx1`), aligned left, without a margin at any level, without kerning, with Latin words kept
  whole (a word is broken only where it is wider than its line).
- A missing `p:defaultTextStyle` is nine levels with `marL` 457200·(n−1), 18 pt, `kern="1200"`, `tx1`,
  the theme's minor fonts and `latinLnBrk="1"` (words break at any character). PowerPoint writes these
  levels when it saves.

### Table cells

- Cells take the master's `p:otherStyle` and nothing of the default text style: size, slant, alignment,
  margin and word breaks. The colour is `tx1` and the face the theme's minor font over what the other
  style states, whatever the table style (none, one without a text style, an unknown ID, `No Style, No
  Grid`, `Medium Style 2`). A table style's own bold and colour come over that.
- A stated other style is the whole style, an empty one included: 18 pt, aligned left, without a margin,
  in the minor font and `tx1`.
- A missing other style is the same nine levels as a missing default text style, and PowerPoint writes
  them when it saves.
- `latinLnBrk` of the default text style counts for shapes alone, that of the other style for cells
  alone.

### Titles and bodies

- The master's title and body styles follow the same rule. Stating 30 pt alone, they give 30 pt Arial,
  black, without a bullet, and body level 2 at 18 pt. Empty, they give 18 pt. Missing, they give the
  built-in 44 pt title and the bulleted body of 28 pt and 24 pt.
- A presentation without a default text style changes nothing of titles and bodies, kerning included:
  `AVAVAVAV`, `ToToToTo` and `WAWAWAWA` in 20 pt Calibri measure 92.0, 81.0 and 117.4 pt with and
  without it, beside plain advances of the font that sum to 91.7, 81.2 and 117.5 pt.

### Notes pages

- The notes body and the slide image take `p:notesStyle`; header, date, footer, slide number and shapes
  take `p:defaultTextStyle` for face, bold and slant. Size and alignment stated by the notes master's own
  placeholders (12 pt here) stand over it.
- A stated notes style is the whole style: empty or stating italic alone, it gives 18 pt.
- A missing notes style is nine levels of 12 pt in the minor font, which PowerPoint writes when it saves.

### SmartArts and locked canvases

- The words of a SmartArt take nothing of the default text style or the other style. PowerPoint laid
  the two decks out alike: 18 pt, white and in Calibri as the quick style says, centred as the layout
  says, neither bold nor underlined nor slanted, with every Latin word whole though both styles let
  words break.
- The words of a locked canvas take nothing of either too, and were drawn alike in the two decks. What
  states nothing is 18 pt, Arial, black (not `tx1`), aligned left, without a margin at levels 1 to 3,
  with Latin words whole and without kerning: `AVAVAVAV` at 20 pt measures 105 pt, beside plain
  advances of 107 pt and kerned ones of 96 pt.
