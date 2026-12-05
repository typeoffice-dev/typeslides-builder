# Caret places probe

Reads where PowerPoint stands every character of a text box, without touching the screen: the
bounds (`left bounds`, `top bounds`, `bounds width`, `bounds height`) of every line and every
character of a shape's text range, through AppleScript. `typeslides-text`'s editing operations
(`EditBody`) follow these readings, and `editing::tests::spaces`, `editing::tests::stacked` and
`editing::tests::cut` check the rules below.

```bash
swiftc -O -o target/probes/screen-windows testing/powerpoint-probes/screen-windows.swift
testing/powerpoint-probes/caret-places/run.sh \
  ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>
```

`run.sh` writes the deck (`make_deck.py`, one text box per case named by it, Arial and Malgun
Gothic at 24 pt, no insets), reads it under the PowerPoint lock (`read_places.applescript`,
which finds the deck by its name among the open presentations and closes it by that name), lists
PowerPoint's on-screen windows after it (`target/probes/screen-windows`, which a repair prompt
accessibility does not list still shows in), and writes `readings.json` (`read.py`): each case's
box, and each line and character with its offset, its length and its bounds in points from the
box's top left corner.

A handler in the reading script may not take a name PowerPoint's dictionary uses for a class:
a handler named `row` is read as the Table Suite's `row` class inside a `tell` block and the call
fails with error -1700.

| Boxes | What is read |
| --- | --- |
| `trail_*` | spaces a wrapped line ends in: one, three, forty (more than the frame holds), centred and right-aligned lines, Korean, the spaces a paragraph ends in, a `vert` body, a line that does not wrap |
| `stack_*`, `mongol_*`, `vert270_ko` | `wordArtVert` with Latin, Hangul, Han and a space in two paragraphs, an empty paragraph between two, `wordArtVert` and `wordArtVertRtl` wrapping into columns, `mongolianVert` Latin and Korean, `vert270` Korean |
| `cut_*` | four one-line paragraphs in a frame holding two, under `vertOverflow` `clip`, `ellipsis` and `overflow`, anchored at the top and the bottom, a wrapped paragraph and a `vert` body |

What PowerPoint 16.114 reads (85 s with the lock):

- Every space a line ends in takes its advance past the line's words, at a wrap and at a
  paragraph's end alike (Arial 24 pt: 6.63 pt each), and the line's bounds include them. All
  forty spaces of `trail_long` stay on the first line and reach 323.88 pt in a 150 pt frame.
  Alignment leaves them out: a centred line is centred on its words alone (`alpha beta ` starts
  at 18.88 pt, (150 - 112.25) / 2), and a right-aligned line's words end at the frame's edge with
  the space past it (150 to 156.63 pt). A `vert` body and a line that does not wrap read the same
  along their lines.
- `wordArtVert` stands each character upright down a column, the columns left to right, each
  paragraph opening a column of its own; a space takes a cell of its own in its column (31.28 pt,
  the Latin cell, between `C` and `다`), and so does the paragraph mark, so an empty paragraph
  opens a column of its own one cell wide. `wordArtVertRtl` stands
  its columns right to left from the frame's right edge (a fourth column the frame does not hold
  stands past its left edge). `mongolianVert` turns its lines down and follows them left to right,
  a space it wraps at taking its advance down the column; `vert270` reads up its columns, left to
  right.
- A clipped body is laid out whole: `clip`, `ellipsis` and `overflow` read the same bounds for
  every character, the paragraphs past the frame on the lines below it (left of a `vert` body).
  Anchored at the bottom, the whole block stands bottom-anchored, its first lines above the frame;
  those are the ranges only, the page draws the kept lines anchored (`bottom-clip`).
