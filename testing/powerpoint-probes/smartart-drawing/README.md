# SmartArt drawing probe

Records the drawing (`dsp:drawing`, the diagram's persisted layout) PowerPoint for macOS saves
for a SmartArt authored through the `SmartArt` component, so the layout engine in
`crates/typecore-layout/src/smartart/` can be replayed against it shape by shape.

```bash
TYPESLIDES_CLI=<path to typeslides> TYPECORE_FONTS=<app font set> ./run.sh \
  ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [drawing|cycle|cycle-boundary]
```

`run.sh` takes the PowerPoint lock itself and closes each deck on every way out
(`../lib/powerpoint.sh`).

The second argument picks the set of cases (`drawing` when left out); each set writes its
own folder of readings: `readings/`, `readings-cycle/`, `readings-cycle-boundary/`.

`make_decks.py` writes one deck folder per layout TypeSlides defines (`list`, `process`,
`cycle`), one slide per case: 1, 2, 3, 4, 5 and 7 items, each without and with two sub-items
per item, in three graphic frames (8128000 x 5418667 EMU, PowerPoint's default SmartArt
frame; 10000000 x 2500000, wide; 3500000 x 6000000, tall). The theme's fonts are Calibri,
which the app font set matches by metrics (Carlito). `run.sh` exports each deck with
`typeslides export`, has PowerPoint open it and save a copy (`save_copy.applescript`; the work
directory is inside PowerPoint's container because the app is sandboxed), and
`extract.py` writes one JSON file per case into `readings/`: the case (layout, frame,
items) and every `dsp:sp` of its drawing with the presentation point it was made for
(`presName`, the item it shows), preset, offset, extent, rotation, text rectangle,
insets, anchor and paragraphs (level, alignment, margin, indent, size). Lengths are EMU.
The `modelId`s are the presentation points PowerPoint adds to the data model when it
saves, so they differ from run to run.

The `cycle` set (241 cases) is `cycle` diagrams only, in frames that make the nodes shrink:
the height of a 10000000-wide frame swept in 250 EMU steps for 2 items and 500 EMU steps for 3,
the width swept in 1000 EMU steps for 2 items, coarse height sweeps for 2, 3, 4 and 7 items,
and 6 to 16 items in the three frames. The `cycle-boundary` set (226 cases) sweeps in finer
steps across the heights where the first node size tried stops fitting (2, 3 and 4 items),
the height for 3 items in 50 EMU steps, and the tall frame's width for 12 items. Their items
are single letters.

The cases go past the 1, 3 and 7 items of a first plan: the extra counts and the wide and
tall frames separate the rules (which axis binds, when the cycle shrinks its nodes) that
one frame cannot.

Results, PowerPoint 16.113.4 for Mac (the `drawing` set's 108 cases, whose three saves took
about 10 s with PowerPoint in the foreground; the `cycle` set's 241 and the `cycle-boundary`
set's 226, one save each, about 33 s and 41 s for the whole run):

- PowerPoint saves a drawing part for every diagram (`ppt/diagrams/drawingN.xml`), related
  from the slide by `http://schemas.microsoft.com/office/2007/relationships/diagramDrawing`,
  and names that slide relationship in the data model:
  `<dgm:extLst><a:ext uri="http://schemas.microsoft.com/office/drawing/2008/diagram"><dsp:dataModelExt relId="rId6" minVer="http://schemas.openxmlformats.org/drawingml/2006/diagram"/></a:ext></dgm:extLst>`.
- Geometry does not depend on text: a case and its `-sub` twin have the same offsets and
  extents. Only the text size, insets, anchor and alignment differ.
- `list` and `process` shrink their children by one factor found by bisection on
  [0, 1]: the first midpoint that fits and leaves less than 0.1% of the binding length
  unused. Every factor read is a multiple of 1/8192 (`list-tall-3`: 7016/8192, where the
  largest that fits is 7021.7/8192).
- `process` scales the flow axis only: a node keeps the height its constraint gives it
  (0.6 of the unscaled width) up to the frame's height (`process-wide-1`: 2500000).
- `cycle` keeps its nodes at a quarter of the frame's width while they can stand on a
  circle without touching, shrinking them otherwise (`cycle-base-7`, every `cycle-wide`
  case with more than one item); the bounding box of the nodes is centred in the frame
  and the first node is at the top.
- How a `cycle` places its nodes (all 503 cycle readings, every box within 1 EMU):
  - The radius is found by a bisection on [0, 1] times a range: a midpoint fits when that
    radius lets the nodes' bounding box fit the frame, and the search stops at the first
    fitting midpoint within 1/1024 of the range of the fitting radius (of the whole range
    when that is wider). A range that already fits comes back 1023/1024 of itself
    (`cycle-base-7`).
  - The first range is half the frame's binding side; for 2 items, whose nodes stand on
    one vertical line, it is half the frame's width plus height (`cycle-h2-*` and
    `cycle-w2-*` show the radius moving with both).
  - When nodes a quarter of the frame's width wide would touch at that radius, the node
    size is found by a bisection on its share of that width: a size fits when the radius
    found for it exceeds the radius at which neighbours touch. A size that fits hands its
    radius on as the range of the next size tried, so later radii are never searched above
    it (`cycle-f3-*`: in steps of 50 EMU the radius stays a fixed share of the height). The
    search stops once its bracket is 1/512 of the size kept, and keeps that size and the
    radius found for it (`cycle-wide-3` stops at 1096/2048 although 1097/2048 would fit).
  - Only the frame's proportions matter: a frame and one scaled from it give the same
    drawing scaled (`cycle-w2-*` against `cycle-h2-*`).
- All nodes share one text size: the largest whole point up to 65 at which every node's
  text fits; insets are 0.3 of it. A sub-item is 0.78 of it rounded to a whole point and
  is a bullet; with sub-items the text is anchored at the top and aligned left, without
  them centred.
- The fit is not a text box's: words are measured by the font's own advances, not on the
  1/8 pt grid (`process-wide-5`: "Check" at 39 pt is 94.910 pt by the font, 94.875 pt on
  the grid, its room 94.905 pt, and the size is 38 pt), and a line is the face's
  ascent and descent apart (Calibri 2500/2048 of the size), not 1.2 of it
  (`list-wide-1-sub`: 50 pt fits at 1.2 and the size is 49 pt).
- The text rectangle (`dsp:txXfrm`) is the preset's, taken in the shape's whole-EMU box,
  each inset rounded to whole EMU (an ellipse 2032000 wide: 297579.6 becomes 297580).
- A deck that already carries a drawing is redrawn: the decks `typeslides export` writes with the
  layout engine's drawings open without a repair prompt (`../open/run.sh`), and the copies
  PowerPoint saves of them hold the same drawings as the readings, presentation point IDs
  aside.
