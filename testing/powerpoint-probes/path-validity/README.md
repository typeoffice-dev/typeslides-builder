# Custom geometry path validity and fill rule probe

Settles what PowerPoint for macOS draws for a custom geometry (`a:custGeom`) whose path commands
break the move, draw, close order, and which fill rule it applies to paths with several
subpaths or a self-crossing outline.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes four decks from `cases.json` over a base package (`typeslides new` and `typeslides export`):
one slide per case, a blue slide holding two shapes of the case's geometry, the left one filled red
without a line, the right one lined green without a fill. `run.sh` has PowerPoint draw them through
`testing/reference render` and `read.py` writes `readings.json`: per case the red ink of the fill
(`fill_px`), the green ink of the line (`line_px`), the colour at the fill's centre, the white ink
of the word `Txt` where a case carries it, and whether anything of the geometry was drawn.

`make_decks.py` also writes the `pathattrs` deck (path attributes: `fill="none"`, `stroke="0"`, `w` and
`h` of 0 beside an invalid path), and one deck for each of a picture (`kind-pic-*`) and a connector
(`kind-cxn-*`) stating the geometry, a deck of its own because a connector with a custom geometry
makes PowerPoint ask to repair it. `hit.py` drives PowerPoint on screen (through
`../shape-editing/drive.py`, in the foreground, under the PowerPoint lock) and reads which shape a click
selects; `accept_repair.sh` accepts the repair prompt of a deck on the person's screen under the lock and saves the repaired copy; `make_presets.py` and `compare_presets.py` draw the presets with several adjust values in both
renderers and list the cells that differ.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, PNGs by pdftocairo 25.12.0; PowerPoint was
driven for 74 s.

- A path command that has no open subpath makes the geometry draw nothing, fill and line alike,
  and the geometry's other `a:path` elements with it. An open subpath is the one a move began and
  no close has ended yet. The commands that fail are a close after a close (two, three), a line, a
  cubic, a quadratic or an arc after a close, a close first, and a line, cubic, quadratic or arc
  first. A move followed by a close, two moves in a row, a path without a close, and a move after
  a close all draw. The shape's words are drawn whatever the geometry does (`words`).
- A geometry with no `a:path`, or only `a:path` elements without a command, draws nothing; no box
  stands in. A valid `a:path` beside an empty one draws (`starts`).
- Paths fill even-odd. The slide shows a hole for a subpath inside another in either direction,
  alternating rings for three nested squares, and an empty centre for a five-point star drawn in
  one stroke (`closes` `two-subpaths`; `commands` `opposite`, `nested3`, `star`).

- An invalid path is not saved by its attributes: `fill="none"`, `stroke="0"` and `w`, `h` of 0
  each left the geometry undrawn, alone or beside a valid path; a valid path with `w`, `h` of 0 drew
  (`pathattrs`).
- A picture whose custom geometry holds such a path draws nothing; a valid one is cut to it
  (`kind-pic-valid`, `kind-pic-double-close`). A connector (`p:cxnSp`) stating a custom geometry,
  valid or not, makes PowerPoint ask to repair the deck, and its repair (accepted on the job copy) left
  the slide as the repair of an unread graphic frame does: an empty title and subtitle on the first
  layout (`kind-cxn-valid`, `kind-cxn-double-close`; `kind-cxn-prst` with a preset opens as written).
  The same connector in the slide layout or the slide master asked for repair too
  (`kind-layout-cxn-custom`, `kind-master-cxn-custom`; `kind-*-cxn-prst` open as written). The repair
  of a layout made it again as a title and text layout and gave the slide a new layout with no shape;
  the repair of a master made it again with default placeholders and styles, its layouts again as title
  and text layouts, replaced its theme with PowerPoint's default (name `Office 테마`, Latin faces
  `맑은 고딕`, in the Korean interface; otherwise the same theme as the `Office Theme` of English
  decks PowerPoint made, whose Latin faces are `Aptos Display` and `Aptos`) and added a second master
  with no shape, the same text styles and a theme that is a copy of the first. The placeholders' names
  and prompts it wrote were Korean, and its date placeholder (`sz="half"`) held the field
  `<a:fld type="datetimeFigureOut">` with the day's date (`2026. 11. 2.`). A layout holding the
  connector that no slide follows opened with no question (`kind-layout-unused-cxn-custom`). A master
  holding it that no slide follows asked for repair, and the repair made that master again with five
  placeholders and its layout again, and added no second master (a package PowerPoint saved with two
  masters, the connector in the second one; `make_masters.py --in-part`). The same repair in English
  (PowerPoint restarted with `open -g -j -a "Microsoft PowerPoint" --args -AppleLanguages "(en)"`,
  with no presentation open) wrote the theme `Office Theme` with `Aptos Display` and `Aptos`, the names
  `Title Placeholder 1`, `Text Placeholder 2`, `Date Placeholder 3`, `Footer Placeholder 4`,
  `Slide Number Placeholder 5`, the layout title `Title 1`, the prompts `Click to edit Master title
  style`, `Click to edit Master text styles` and `Second level` to `Fifth level`, and the date `11/2/26`
  (`lang="en-KR"` on the field in the Korean region, which the repair does not follow). The decks of
  the unused master and the used master are `make_masters.py`'s.
- A click inside or on the line where an undrawn shape would be selects nothing, where a valid shape
  was selected on its fill and on its line and a valid shape with no fill and no line on its edge; a
  click on the words of an undrawn shape selects it. The shape stays on the slide (`hit.py`,
  `hit-readings.json`).
- Presets: the 187 presets at their default adjusts and the 41 whose path holds several subpaths at
  adjust values 0, 20000, 60000 and 100000, drawn non-zero by `typeslides-render`, differ from
  PowerPoint's render by no pixel of more than 100 levels, but 52 pixels of `flowChartMultidocument`,
  a hairline seam between its stacked faces. Nothing there tells non-zero from even-odd, so presets
  keep the non-zero rule (`make_presets.py`, `compare_presets.py`).

- A shape or a picture that states no geometry draws nothing: a `p:pic` with a blip and a frame but no
  `a:prstGeom` or `a:custGeom`, a `p:sp` with a fill and a line and no geometry, and a `p:pic` with an
  empty `<p:spPr/>` each left the slide as the blue background, where the same elements with
  `prstGeom` `rect` drew 176 400 red pixels (`geometry-pic-none`, `geometry-sp-none`,
  `geometry-pic-empty-sppr`, controls `geometry-pic-rect`, `geometry-sp-rect`). A `prstGeom` with a
  name the standard lacks (`zzUnknown`) made PowerPoint ask to repair the deck, for a picture and a
  shape alike (`geometry-pic-unknown`, `geometry-sp-unknown`). A `p:cxnSp` with no geometry made PowerPoint ask to repair the deck, and `prstGeom` `line` drew
  it (`geometry-cxn-none`, `geometry-cxn-line`). A placeholder draws the geometry it
  inherits. `typeslides-registry` therefore writes a rectangle for a shape or picture of an authored
  module that is no placeholder and states none, a line for a connector, and refuses a preset name
  the standard lacks (`write/element.rs`, `write/content.rs`, `typeslides-doc/tests/default_geometry.rs`).

`typeslides-model`'s `Definition::draws_nothing` and `typeslides-render`'s shape drawing follow
these readings (`a_command_with_no_open_subpath_makes_the_geometry_draw_nothing`,
`a_custom_geometry_with_a_command_outside_an_open_subpath_draws_no_body`,
`a_custom_geometry_fills_even_odd`).
