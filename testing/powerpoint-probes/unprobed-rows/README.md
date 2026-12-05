# Unprobed rows probe

Settles what PowerPoint draws for the schema rows the coverage render column listed as not drawn
and no earlier probe asked about: the extension rows of the a15, ask, alf, aif, p232, p15, c14 and
c16 namespaces, OLE objects and ActiveX controls, axes crossing an axis of the other pair, string
cache counts, a series' `c:bubble3D`, a table style's background effects, the fill effect of an
effect container, and the extended chart readings T16e and T16h left open. Each deck is written
over the masters of `writer/05_charts.pptx` as commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e`
holds it, the extended charts over `testing/corpus/decks/first-product/chartex-waterfall.pptx`.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [<deck>...]
./run.sh --save ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> <deck>...
```

`make_decks.py` writes the decks and `cases.json` (what each slide states) from the parts in
`parts.py` and the charts in `chart_decks.py`; `run.sh` has PowerPoint draw the named decks
through `testing/reference render` (`$REFERENCE` names a built binary to use instead of
`cargo run`), one deck per lock hold, and `read.py` (PyMuPDF, NumPy and Pillow) writes
`readings.json`. A `same-*` deck's first slide leaves the row out and every later slide states
it: slides that `alike` lists together are pixel for pixel the same. Draw a deck that may stop
at a repair prompt alone; `--save` is for a deck that opens clean, since a save of one that
prompts leaves the prompt up.

The extension URIs written with each element are `{C807C97D-BFC1-408E-A445-0C87EB9F89A2}`
`ask:lineSketchStyleProps`, `{51228E76-BA90-4043-B771-695A4F85340A}` `alf:liveFeedProps`,
`{53484399-7A02-498B-ADA4-41CD10E50FAC}` `aif:imageFormula`, the four a15 ones MS-ODRAWXML
gives, `{56F484CC-4922-43CF-B6FB-B326C6A72FC8}` `p232:phTypeExt` and
`{FD5EFAAD-0ECE-453E-9831-46B23BE46B34}` `p15:chartTrackingRefBased`. The chart-space flags are
written under each chart extension URI no published source names
(`chart_decks.CANDIDATE_URIS`). `../ext-uris` saved each element through PowerPoint 16.114 under
its URI and under an invented one: PowerPoint wrote `ask:lineSketchStyleProps` and
`p232:phTypeExt` again in its own form under these URIs, and kept the other elements, the chart
tracking flag among them, like everything under the invented URI, as written.

| Deck | What it states | What is read |
| --- | --- | --- |
| `same-ext-*` | a picture, a group, a shape and a picture placeholder, then one of a15 `signatureLine`, `objectPr`, `backgroundPr`, `nonVisualGroupProps`, `aif:imageFormula`, `alf:liveFeedProps`, `p232:phTypeExt` | alike |
| `same-bgpr-*` | `a15:backgroundPr` in a picture's `cNvPicPr`, a shape's `cNvPr` and a slide's `p:bgPr` | alike |
| `pair-tracking-a`, `-b` | one chart in a presentation without and with `p15:chartTrackingRefBased` | `pairs` |
| `sketch`, `sketch2` | a rectangle's outline under `ask:lineSketchStyleProps` of each type, seed and stored geometry, filled and not, dashed | alike |
| `same-chart-*` | a column chart, then `c14:sketchOptions`, `c16:literalDataChart`, `c16:pivotOptions16` under the unnamed URIs (all at once, and one per deck), `c14:pivotOptions` showing every drop zone | alike |
| `charts` | columns and a line on two axis pairs whose `c:crossAx` name the other pair's axes, a date axis alike; string caches counting 3, 5 and 7 of 5 points; two-level categories counting 5 and 7, and with their formula elsewhere | `charts`: axis lines, outer labels, dividers |
| `bubble-3d` | bubbles without and with a series' and a point's `c:bubble3D`, in four colours, under a line and at 50% alpha | the 300 ppi pictures |
| `bubble-match` | an ellipse the largest bubble's size domed by a circle bevel as deep as its radius, under every rig with every material | `bubble-match`: the five nearest |
| `effects` | a table style's `a:tblBg` effect list, effect reference and effect container, a table's own fill and effects over them; an effect container's `a:fill` of each kind; a group's shadow over a shape's own; a patterned outline and fill at two offsets; Hebrew numbers in a left-to-right and a right-to-left paragraph | `effects`: pattern transitions, Hebrew glyphs |
| `chartex` | a column's own fill against a format override; box and whisker labels with inner points shown and with their own `cx:numFmt`; a column's labels with their own `cx:numFmt`; outlier dots in a frame of two sizes and under a 3 pt line | `chartex`: dots, labels |
| `ole`, `ole-embedded`, `ole-no-rid` | an embedded compound-file object (from `libreoffice/tablescale.pptx`) with its preview | (repair prompt) |
| `ole-package`, `ole-package-spid` | an embedded workbook with its preview under each attribute; with a `spid` | alike |
| `ole-link` | an object linked to a missing file, `updateAutomatic` 1 and 0 | alike |
| `controls*` | an ActiveX control's preview against the same picture alone, under each attribute, with and without `spid` | alike |

## Results

PowerPoint 16.114 for Mac, macOS 26.1, PNGs by pdftocairo at 96 dpi; between 3 and 16 s a deck in
PowerPoint.

- **Drawing nothing**: `signatureLine`, `objectPr`, `isLegacyGroup`, `imageFormula`, `liveFeedProps`,
  `phTypeExt` (cameo and unknown), `chartTrackingRefBased`, `backgroundPr` in a `cNvPicPr` or a
  `p:bgPr`, `c14:sketchOptions` and `c14:pivotOptions`, a string cache's `c:ptCount`, a multi-level
  reference's formula. `c16:literalDataChart` and `c16:pivotOptions16` draw nothing under each URI
  alone and stop at the repair prompt under all of them at once, so PowerPoint reads one of them.
- **Repair prompts**: `backgroundPr` in any `cNvPr`; an OLE object or a control whose `spid` names
  no VML shape; the corpus's think-cell compound file embedded without its VML choice.
- **OLE and controls**: an embedded workbook's preview is drawn at the frame alike under
  `showAsIcon`, doubled `imgW` and `imgH`, another name or `progId`, none of them, and every
  `followColorScheme`; a linked object's alike under `updateAutomatic` 1 and 0, with no prompt. A
  control draws its preview as the same picture alone in the tree would.
- **Sketched outlines** (each shape stating the rectangle preset in `spPr`): with nothing stored the
  shape draws nothing at all, fill included; with a geometry stored (a triangle `custGeom`, an
  ellipse `prstGeom`) fill and outline follow it plainly in the shape's box, dashes too; seed, style
  and place change nothing; `lineSketchNone` draws the shape's own geometry even with a geometry
  stored. A custom geometry in `spPr` draws the sketched path instead (`../sketched-outlines`).
- **Axes crossing the other pair**: a category axis crossing at 10 whose `c:crossAx` names the
  secondary value axis (0 to 80) stands at 10 on that axis, its labels with it, while its columns
  grow from 10 on their own axis (0 to 40); a date axis the same. A secondary value axis crossing at
  `max` stands left when the category axis it crosses runs `maxMin`, right when its `c:crossAx` names
  the primary category axis (`minMax`).
- **Multi-level count**: two-level categories counting 7 of 5 points draw the same columns, the last
  outer label centred over points 3 to 7 (at the plot's right edge, 672.88 pt) and no divider at
  that edge.
- **3D bubbles**: pictures; the dome under `threePt` from the top in `warmMatte` matches the bubble
  within 0.96 levels on average, the next nearest (`plastic`) 5.27 off.
- **Table style background effects**: an `a:effect` list's shadow and the theme effect style an
  `a:effectRef` names (drawn in its own colour) stand behind the table; an `a:effect` container
  leaves the table undrawn; the table's own fill wins over `a:tblBg`'s, and its own effect list takes
  the style's place.
- **Fill effect**: the shape is drawn in the fill (solid, gradient, pattern, picture stretched)
  over its own shape, alike after a shadow in a `tree`; `a:noFill` and `a:grpFill` draw nothing.
- **Group and own effects**: both drawn, each shadow cast from the shape's body.
- **Patterns**: a patterned outline and a pattern fill tile from the slide's grid (transitions at
  the same slide places under shapes at 36 and 400.75 pt).
- **Hebrew numbers**: 23 is `את-` and 45 `אתת-` in reading order: `ת`, `א`, `-` left to right in a
  left-to-right paragraph, `-`, `ת`, `א` in a right-to-left one; 400 is `ח-`.
- **Extended charts**: a series' own fill wins over its format override; a box and whisker chart
  labels its inner points but those at its whiskers' ends (26 labels over the two boxes); a label's
  own `cx:numFmt` applies on boxes and columns; a dot is 2.88 or 3.12 pt across on the 0.24 pt grid,
  in a frame half the size and under a 3 pt line alike.
