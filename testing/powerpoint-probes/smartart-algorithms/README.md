# SmartArt algorithm probe

Records the drawing (`dsp:drawing`) PowerPoint for macOS saves for layout definitions written
for one SmartArt algorithm or parameter each, so the layout engine in
`crates/typecore-layout/src/smartart/` can be replayed against it shape by shape
(`crates/typeslides-doc/tests/smartart_replay.rs`).

```bash
TYPESLIDES_CLI=<path to typeslides> TYPECORE_FONTS=<app font set> ./run.sh \
  ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [all|builtin|bisect|grow|grow2|fit|fitm|fitw|fitv|fitu|fitx|fitx2|ruw|rdes|consts]
```

`run.sh` takes the PowerPoint lock itself and closes the deck on every way out
(`../lib/powerpoint.sh`).

- `cases.py` holds the cases: a root layout node written from ECMA-376 Part 1 §21.4 for the
  probe, a data tree (items, sub-items, assistants) and a graphic frame each; a case may name
  a color definition (`[meth, colors, hueDir]`). None is a copy of a definition PowerPoint
  ships.
- `make_decks.py` writes a deck folder with one `SmartArt` slide per case and `cases.json`.
- `rewrite.py` swaps each exported diagram's data model, layout definition and color
  definition for the case's own and drops its drawing, so PowerPoint lays the diagram out from
  the definitions alone.
- `extract.py` writes one JSON file per case into `readings/`: the case and every `dsp:sp` of
  the drawing PowerPoint saved, with the presentation point it was made for (`presName`),
  preset or custom path, offset, extent, rotation, flips, adjust values, text rectangle,
  insets, anchor, paragraphs, fill, line and style references.
- `accepted.py` prints, per case, whether PowerPoint kept the case's layout definition or
  replaced it with its default layout.

The `builtin` set lays out PowerPoint's own layout definitions. Their readings carry those
definitions, so `run.sh` writes them to `TYPESLIDES_SMARTART_READINGS`, which must be outside the
repository; the replay test reads them from `TYPESLIDES_SMARTART_BUILTIN` and skips without it.

Results, PowerPoint 16.114 for Mac (147 cases in `readings/`):

- PowerPoint refuses a layout definition, and lays the diagram out with its default layout
  (a snake of rectangles), when two layout nodes share a name anywhere in the definition, or
  when a string parameter (`pyraLvlNode`, `pyraAcctBkgdNode`, `pyraAcctTxNode`) names a layout
  node the definition does not declare.
- `forEach step="2"` over five points makes three nodes; a `forEach` that refers to another
  by `ref` repeats it recursively.
- A definition whose `uniqueId` another part already carries is renamed `<id>#1` on save.
- The `grow` and `grow2` sets (`readings-grow`, `readings-grow2`) hold one text node that may
  grow (`rule type="h" val="INF"`) per case, with no margins or with margins of 0.3 of the
  font size, at 10 to 31 pt, from one to twelve paragraphs, and as one paragraph that wraps.
  A text node no constraint gives a height starts 100 mm tall; one that must grow does not
  take the height its text needs but what a search finds: the text is tried at the start
  height, then at twice, four times and so on until it fits, and the last interval is halved
  five times; the smallest height that fit is kept. Every grown height of the 128 cases is
  the start height times a multiple of 1/32 of that interval.
- The `fit` set (`readings-fit`, 272 cases) holds a text node of a given height (10 to 60 mm)
  whose font steps down from 65 pt to fit one to eight paragraphs, with bullets from the first
  level shown or the second, and with the node's own point shown or not. The font each case
  ends at pins the fit measure. A node that fits at no size down to its 5 pt rule ends at 5 pt
  and stands 1023/1024 as tall. A run of this many slides can pass
  the 300 s of the save script (AppleEvent -1712) after PowerPoint has written the copy;
  `extract.py` then reads the saved copy by hand.
- The `fitm` set (`readings-fitm`, 138 cases) is the `fit` set with margins that follow the font:
  the left margin is half the font size and the right margin refers to the left one. The right
  margin each node is saved with is half the size the fit ended at before it was rounded, and
  every such size lies on the grid `5 + 60 * k / 64` pt: the fit tries the start size, then halves
  the interval between the start and the rule's value until it is a point wide, measuring each
  probe at its size rounded to a whole point. The text is written at the final size rounded to
  a whole point, the left margin follows that rounded size and the right one the size before it.
- The `fitw`, `fitv` and `fitu` sets (112, 70 and 70 cases) hold bulleted paragraphs in boxes of
  a given width, with margins that follow the font size (0.2, 0.05, 0.1 and 0.05 of it): `fitw`
  steps the width by 2 mm at four heights, `fitv` by a fifth of a millimetre in a box so tall that
  only the width binds, `fitu` the same with the secondary font size equal to the primary one. The
  font each box ends at pins where a word fits beside the bullet's indent.
- The `consts` set (`readings-consts`, 60 cases) brackets three constants. `growcap` holds one text
  node 885, 890, 1770 and 1780 mm tall that must grow to 200 or 320 lines of 31 pt text. The growth
  has no bound of 3556 mm: the 890 mm node of 320 lines grows to 4561.25 mm. The flow scales every
  grown node into the frame, its text kept at 31 pt; the text then fits the node at no size, and
  the node stands 1023/1024 of the height the search scaled it to. `arc` holds one, two and three nodes on cycles of 90, 180, 270 and
  -120 degrees in the base, wide and tall frames: the search for the arc's radius starts from
  `2w + 2h` for two nodes and `w + h` for three, each case laying out as the engine does only with
  its own start. `ring` holds rings of three and five nodes whose curved connectors take the route
  `curve` or `longCurve` with a head at the start, the end, both or neither: two heads draw
  `leftRightCircularArrow` a head's length in from each end; one head draws `leftCircularArrow` when
  the route is `longCurve` xor the head is at the start, else `circularArrow`, and a head at the start
  turns both angles by 0.06 radian.
- The `rdes` set (4 cases) holds a row of `comp` composites as wide as the row, each with a column of
  a space and a drawn box whose heights the row's list writes for all descendants as shares of a
  `comp`'s height or width: the heights follow the unscaled width, the column scales both when
  they do not fit, and the pair is centred together.
- The `ruw` set (18 cases) holds a text node that starts narrower than its text needs, its width
  a share of a width its parent pushes (`userW`), with its own rules in different orders and
  factors (`w` with `fact`, `primFontSz`).
- The `fitx` set (`readings-fitx`, 220 cases) holds the word "Check" alone at 17, 23 and 41 pt in a
  box without margins whose width runs from 400 EMU less to 300 EMU more than the word's advances,
  10 EMU apart: PowerPoint fits the word from 10 to 19 EMU more at 17 pt, from 1 to 10 EMU less at
  23 pt and from 60 to 70 EMU less at 41 pt. Its `over` cases hold text that fits at no size: a
  node without rules, one beside a node that fits, one in a flow from the left and one inside a
  composite of the flow each stand 1023/1024 of their size along the flow; a node with rules on
  its width or height stands (1023/1024)^2, a rule on its height leaving the height as it was.
- The `fitx2` set (`readings-fitx2`, 164 cases) holds "Check" at 19 pt in a box and an ellipse,
  without margins and with margins of 0.3 of the font size, the text's room from 160 EMU less to
  60 EMU more than its advances: it fits from 70 to 80 EMU less in all four. With the `fitx`
  thresholds this pins the comparison: each character's advance rounded to the nearest 1/200 pt,
  the room rounded to the nearest 1/200 pt, and no other step from 1/4 to 1/4096 pt fits them.
  "Measure" (whose `re` is kerned) fits 160 EMU narrower than its unkerned advances at 17, 23 and
  41 pt. A node whose rule on its width ends short of its text stands (1023/1024)^2 along the flow
  with its sibling, from the top and from the left; a growing heading held by its own bound below
  its text stands at the bound times (1023/1024)^2.
