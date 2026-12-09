# Autofit probe

Settles how PowerPoint for macOS refits a free text box: shrink text on overflow
(`a:normAutofit`, the `fontScale` and `lnSpcReduction` it saves) and resize shape to fit text
(`a:spAutoFit`, the frame it saves), and what a stored `lnSpcReduction` does to line spacing.

```bash
./run.sh <out-dir> [first|steps|nowrap|verts|lattice|styled]   # saves opened.pptx and edited.pptx
./spacing.sh <out-dir>                                  # saves the spacing set as PDF
```

Both scripts take the PowerPoint lock themselves and close their decks on every way out
(`../lib/powerpoint.sh`). `make_decks.py` writes one deck per set, each slide one free text
box (its own `a:xfrm`, no placeholder) named by `cases.json`. `run.sh` has PowerPoint save the
deck as it opened it and again after `save.applescript` set every box's text to itself, a text
change PowerPoint refits after; `read.py` writes each box's frame and autofit attributes as
written, as opened and as edited into `readings.tsv`. `spacing.sh` saves the spacing set as PDF
and `read_spacing.py` writes each slide's line tops from `pdftotext -bbox` into `spacing.tsv`.

The committed readings are PowerPoint 16.114's: `readings.tsv` (set `first`),
`readings-steps.tsv` (`steps`), `readings-nowrap.tsv`, `readings-verts.tsv`,
`readings-lattice.tsv`, `readings-styled.tsv` and `spacing.tsv`. The text crate's `powerpoint_autofit` test replays
every box through `typecore_text::autofit`; the doc crate's `free_autofit` test builds the
same boxes from the component tree.

Results:

- Opening and saving refits nothing: a box overflowing with no `fontScale` keeps none, and a
  30 pt box holding two lines keeps 30 pt. PowerPoint refits after a text change only.
- Shrinking from full size visits (100, 10) (92.5, 10) (92.5, 20) (85, 10) (85, 20) (77.5, 20)
  (70, 20) and so on by 7.5 to (25, 20), the floor (`fontScale`, `lnSpcReduction` in percent).
  A stored (55, 20) on text that fits grows back to (100, 0) and both attributes go. Rotation,
  the anchor, the four CJK scripts and vertical text (against the box's width) shrink the same.
  A stored `fontScale` off the steps climbs from where it is (90 % on two lines grows to 97.5 %,
  61.234 % to 98.734 %); a stored `lnSpcReduction` of 15 % is kept on overflowing text and at
  full size.
- A box resizing to its text is left alone while its extent across the lines is at least the
  text and insets need and at most 5 % over it; otherwise it becomes the need times
  `1 + 5/512`: two 18 pt lines need 640,080 EMU and get 646,331. A box that does not wrap
  takes the same rule along its line, the line's width rounded up to whole EMU (one 18 pt "A"
  needs 131,763 EMU).
- The start moves by none, half (rounded toward zero) or all of the growth: per anchor across
  the lines (top, middle, bottom; mirrored for `vert`, `eaVert` and `wordArtVertRtl`, whose
  columns stand from the right), per the first paragraph's alignment along them (mirrored for
  `vert270`). A rotated box grows about its centre.
- A stored `lnSpcReduction` is taken off a percent line spacing (four 18 pt lines at 150 % step
  32.64 pt, at 150 % less 20 % 28.0 pt) and leaves an exact spacing alone (30 pt lines step
  30 pt with and without it).
- Lines in PowerPoint's built-in body style (set `styled`: 90 % line spacing, 10 pt before each
  paragraph, a hanging bullet) shrink and resize by the same rules with the spacing before
  unscaled: nine 18 pt lines in the 288 by 108 pt box reach the floor (25, 20), eight too, seven
  stop at (32.5, 20); two lines in the 216 pt box grow to 719,171 EMU, one line to 341,632.
- Two lengths come from outside autofit: PowerPoint draws Calibri's `fi` ligature ("Autofit"
  is 0.175 pt short of its advances), and stacks `wordArtVert` text into cells the layout's
  measurement does not; the probe's CJK columns stand in a system face, as its theme names no
  East Asian face.
