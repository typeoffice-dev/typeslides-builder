# Not-drawn rows probe

Settles what PowerPoint draws for the schema rows the coverage render column lists as not drawn
(`testing/coverage/coverage.md`, 「Rows the renderer does not draw」 and 「Tokens no code
names」): each deck asks about one group of rows, written over the masters of
`writer/05_charts.pptx` as commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it
(`FIXTURES_COMMIT`).

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [<deck>...]
```

`make_decks.py` writes the decks and `cases.json` (what each slide states), leaving out
`same-bubble-3d` unless given `--stopping`, since PowerPoint 16.114 stops at a repair prompt on
it; `run.sh` has PowerPoint
draw them through `testing/reference render` (`$REFERENCE` names a built binary to use instead of
`cargo run`), one deck per lock hold, and `read.py` (PyMuPDF and Pillow) writes `readings.json`.
A `same-*` deck's first slide leaves the row out and every later slide states it: slides that
`alike` lists together are pixel for pixel the same, so PowerPoint draws nothing for the row.

| Deck | What it states | What is read |
| --- | --- | --- |
| `autonum` | one slide per `a:ST_TextAutonumberScheme` token, paragraphs each starting a list at 1 to 1000 (`startAt`) | the label of each number, from the PDF's text |
| `autonum2` | the letter schemes from 1 to 100 and at 150 to 32767; the numeral schemes at 100 to 32767 | the same |
| `lines` | a line chart with the group's `c:marker` and `c:smooth` stated or not, over series stating or not their own | which slides draw alike |
| `catax` | a column and a bar chart with `c:lblAlgn` `l`, `ctr`, `r`, `c:lblOffset` 0 to 1000 and `c:axPos` against the side the axis crosses at | the tick labels' boxes, the axis line |
| `lbloffset` | `c:lblOffset` 0 to 1000 at 10 and 24 pt, and on a bar chart | the axis line and the labels |
| `boxes` | a chart title, legend, axis title, display units label and trendline label, each filled and outlined | each fill colour's box |
| `same-placeholder*` | a placeholder's `sz`, `orient` and `hasCustomPrompt`, inheriting from a layout, alone, and empty | alike |
| `hlink`, `hlink2` | a linked run with and without its own colour, `ahyp:hlinkClr` `tx` and `hlink`, `u="none"` and `u="dbl"`, a link to the next slide, a mouse-over link | the words' colours and underline |
| `pattern` | `lgCheck` patterns missing the foreground, the background or both, on the slide background, table cells, an outline, and the table's own fill | the colours in each region |
| `same-adjust-handles` | a custom geometry's `a:ahLst` (`a:ahXY`, `a:ahPolar`) | alike |
| `same-font-hints`, `same-missing-face-hints` | `panose`, `pitchFamily` and `charset` on an installed face and on a face the machine lacks | alike |
| `same-field-ppr` | a field's own `a:pPr` | alike |
| `same-default-paragraph` | a text box list style's `a:defPPr` | alike |
| `same-background-effects` | a background's `a:effectLst` and `a:effectDag` holding an outer shadow | alike |
| `same-blip-dpi` | a tiled picture fill's `dpi` | alike |
| `same-chart-*` | a series and a category formula, `c:pivotFmts`, `c:plotVisOnly`, a category axis's `c:auto`, a cache's `c:ptCount` above its points, a point's `formatCode`, `c14:invertSolidFillFmt` over negative bars, a chart space's `c:clrMapOvr` | alike |
| `same-bubble-3d` | a bubble chart group's and a series' `c:bubble3D` | alike |
| `same-picture-effects` | a picture whose blip carries `a14:imgProps` with an artistic blur, brightness and contrast, saturation and background removal over a picture layer of another colour | alike |
| `same-background-dag` | a slide background over a yellow master stating `a:effectDag`, empty or holding a shadow, and `a:effectLst` | alike |
| `same-table-effects` | a table whose `a:tblPr` states an outer shadow in `a:effectLst` and in `a:effectDag` | alike |
| `pair-rtl-a`, `pair-rtl-b` | the same slide in a presentation without and with `rtl="1"` | `pairs` |
| `same-shape-dag` | a filled shape stating an empty `a:effectDag`, one holding a shadow in a `sib` and a `tree` container, and an `a:effectLst` shadow | alike |
| `same-group-effects` | a group of two shapes stating an outer shadow in `a:effectLst` and in `a:effectDag` | alike |
| `same-linked-svg` | a picture whose blip embeds a PNG, and the same with an `asvg:svgBlip` linking a missing SVG | alike |

## Results

PowerPoint 16.114 for Mac, macOS 26.1, PNGs by pdftocairo at 96 dpi; the first batch of ten decks
took 262 s in PowerPoint and the second of sixteen 242 s.

- **Numbering**: the labels are in `crates/typecore-text/src/paragraph_room/numbering.rs`
  with the rule each scheme follows. Letters repeat past the alphabet (`z.`, `aa.`, `bb.`), the
  count wrapping after 780 for a left-to-right alphabet and after 392 for an Arabic or Hebrew
  one; Hebrew adds a `ת` per alphabet; Thai repeats its last letter once more past the first
  alphabet; the Wingdings circled numbers run 1 to 10 and start again, drawn in Wingdings.
- **Line charts**: the group's `c:marker` and `c:smooth` change nothing (slides 1 to 5 and 7
  alike); a series stating no `c:smooth` is smoothed, and no `c:marker` draws the automatic
  markers in the accent colours.
- **Category axis**: `c:axPos` changes nothing (the axis stands where the other axis crosses
  it). `c:lblAlgn` aligns each label in its category's slot: `l` to the slot's start, `r` to its
  end; on a horizontal bar chart, whose category axis runs up, `l` sets the label's line at
  the slot's foot and `r` at its top. `c:lblOffset` moves the axis line away from labels that
  stay at the foot of the frame, by 0.3 of the label size for every 100: 10, 12, 14, 18 and
  30 px between the line and the top of 10 pt labels at 0, 50, 100, 200 and 500, 22, 27, 32,
  41, 71 and 119 px for 24 pt labels at those and 1000.
- **Placeholders**: `sz`, `orient` and `hasCustomPrompt` change nothing drawn.
- **Hyperlinks**: a linked run is drawn in the colour map's `hlink` and underlined once, its own
  colour and stated underline left out, for a click link, a link to the next slide and a
  mouse-over link alike; `ahyp:hlinkClr val="tx"` keeps the run's own colour (black where it
  states none) and `val="hlink"` changes nothing.
- **Patterns**: on the background, table cells, an outline and a table's own fill, a pattern
  missing its foreground draws it black and one missing its background draws it white, as on
  shapes and text. A table's own fill (`a:tblPr`) is drawn under its cells.
- **Chart boxes**: the fills and outlines of the chart title, the legend, an axis title, the
  display units label and a trendline label are drawn, each around its text.
- **Batch three and four** (13:07 to 13:20): a category formula, `c14:invertSolidFillFmt` and the
  presentation's `rtl` change nothing; a picture's `a14:imgProps` changes nothing whatever its
  effects, PowerPoint drawing the blip; a background stating `a:effectDag` draws nothing, the
  master's background included; a table stating `a:effectDag` draws nothing, and one stating
  an `a:effectLst` outer shadow casts it behind the table. `same-chart-colour-map` was
  first lost to a timed-out export (the reference tool then deleted its copy while PowerPoint
  was still opening it, which left PowerPoint hung); taken again alone with the fixed tool, a
  chart space's `c:clrMapOvr` maps the chart's theme colours: bars filled `accent1` and
  `accent2` drew in `accent3` and `accent4` (`colour-map`). A bubble chart group stating
  `c:bubble3D`, 0 or 1, stops at a repair prompt; a series stating it opens and draws its
  bubbles differently from one stating none (`bubble-3d`).
- **Batch five**: an empty effect container on a shape changes nothing, and one holding a shadow
  draws the shadow alone, the shape left out, as `crates/typecore-render/src/effects/dag.rs`
  draws it. A group's outer shadow is cast behind each of its shapes, and its effect container
  is drawn over each as over a shape. A blip whose SVG original is linked to a missing file
  shows PowerPoint's "picture cannot be displayed" frame (그림을 표시할 수 없습니다), not its
  embedded PNG.
- **Drawing nothing**: adjust handles, face hints (installed or missing face), a field's
  `a:pPr`, a list style's `a:defPPr`, a background's `a:effectLst`, a picture fill's `dpi`, a
  series formula, pivot formats, `c:plotVisOnly`, `c:auto`. A background's `a:effectDag` and a
  cache's `c:ptCount` above its points, and a point's `formatCode`, change what is drawn.
