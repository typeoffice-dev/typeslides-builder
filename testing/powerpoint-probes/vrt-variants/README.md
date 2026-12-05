# VRT fixture variants probe

Settles the drawing rules the VRT against PowerPoint (`testing/vrt`, `--against powerpoint`)
found open: each deck is a VRT fixture with one setting changed, drawn by PowerPoint and read
back from its PDF and its 96 dpi PNG.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes the decks from the fixtures under `testing/fixtures/` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds them (`FIXTURES_COMMIT`); `run.sh` has PowerPoint draw them
through `testing/reference render` and `read.py` (PyMuPDF and Pillow) writes `readings.json`.

| Probe | Decks | What is read |
| --- | --- | --- |
| `legend-order` | `writer/05_charts.pptx`'s bar chart as a bar and a column chart, clustered and stacked, its legend at each of `b`, `r`, `t`, `l` | the order the legend names the two series in |
| `user-shapes` | `chart-user-shapes.pptx` with its chart naming its drawing in `c:userShapes`, and without | whether the callout's `FFF2CC` fill is drawn |
| `no-geometry` | `picture-geometry.pptx` with a filled, outlined `p:sp` stating no geometry beside the `p:pic` stating none | whether the shape's fill, its text and the picture are drawn |
| `colour-transforms` | base colours under each transform and transform pair of `make_decks.py` | the fill of each rectangle |
| `bullet-font` | `auto-numbering.pptx` slide 2 with `buFont` `Courier New`, none and `+mn-lt` on its numbers, and with character bullets under `+mj-lt` and `Courier New` | the face each bullet is drawn in |
| `alpha-outset` | `source-pixel-effects.pptx` with its outset rectangle filled by a red to green gradient | the colours across the grown rectangle |
| `three-d` | `writer/26_shadows_3d.pptx` slide 2's cube as a `rect`, without its backdrop, under `orthographicFront`, without its camera turn, without its bevel | the dark pixels of the extrusion's sides |
| `three-d-presets` | presets with and without shaded paths under that cube's scene | the dark pixels of each preset's sides |
| `label-parts` | `writer/05_charts.pptx`'s column chart with `c:dLbls` stating only `c:showVal`, nothing, only `c:showCatName`, `c:showVal` and `c:showLegendKey` off, every part; a series stating only `c:showVal` under a chart level stating every part off; the pie stating only `c:showVal` | each label's text |
| `wordart-vert-cells` | `rotated-cells.pptx` with its spanning cell and its breaking cell as `wordArtVert` and its unwrapped cell as `wordArtVertRtl` | each stacked letter's origin |
| `scripts` | `writer/03_rich_text.pptx` with runs raised and lowered by `@baseline` from 10 to 100 % | each script run's size and how far its baseline stands from its line's |

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, PNGs by pdftocairo 25.12.0; PowerPoint
was driven for 473 s.

- **Legend order**: a clustered horizontal bar chart names its series last first at every
  legend position; a stacked column chart does so in a legend at the side (`r`, `l`) and keeps
  the series order at `t` and `b`; a stacked horizontal bar and a clustered column keep it
  everywhere.
- **User shapes**: drawn only when `c:userShapes` names the drawing; a chart that only relates
  the drawing shows none of it.
- **No geometry**: a `p:sp` stating no geometry draws its text alone, without its fill or line;
  a `p:pic` stating none draws nothing.
- **Colour transforms**: `red`, `redOff`, `redMod` and their green and blue kin set, shift and
  scale the channel in linear light; `inv` inverts linear light; `gray` weights the stored bytes
  by the Rec. 709 coefficients; `comp`, `gamma` and `invGamma` act on the bytes. PowerPoint
  applies the transforms in the order written: `redMod` then `lumMod` draws `C0504D` as
  `BC1E1B`, `lumMod` then `redMod` as `A73431`.
- **Bullet font**: an automatic number is drawn in its first run's face (Arial) whatever
  `buFont` names; a character bullet takes the face `buFont` names (`+mj-lt` drew Calibri,
  `Courier New` Courier New).
- **alphaOutset**: the growth carries the element's own colours (the gradient runs from `FE0000`
  to `01FF01` across the grown rectangle), not black. PowerPoint 16.114 on macOS 26.6.2 grows it
  black (`../alpha-outset`).
- **3D**: `cube`, `can`, `bevel` and `foldedCorner` are drawn under the scene's camera without
  extrusion and bevel (0 dark pixels with or without the backdrop, the camera turn or the bevel);
  `rect`, `roundRect`, `smileyFace`, `donut`, `flowChartMagneticDisk`, `star5`, `frame` and
  `plaque` are extruded.
- **Label parts**: every part a `c:dLbls` leaves out is shown (series name, category, value,
  percent and the legend key: "Product A, Q1, 12", "Market, US, 42, 42%"), and a series' own
  `c:dLbls` does not take the parts the chart level states.
- **Scripts**: a raised or lowered run is drawn at two thirds of its size (16 pt for 24 pt). A
  raised run's baseline stands about `@baseline` of the full size above the line's (2.16, 6.96,
  12.0 and 24.0 pt for 10, 30, 50 and 100 %); a lowered run's stands 0.96, 5.04, 9.12 and
  11.04 pt below for 10, 25, 40 and 50 %.

- **Stacked cells**: a `wordArtVert` cell stacks each word's letters top to bottom in a column as
  tall as the cell, the columns running left to right (`wordArtVertRtl`: right to left), 17 pt
  apart down and across for 12 pt Calibri; a word taller than the column breaks into columns of
  the letters that fit, at least one each. The cell never grows its row, and columns past its
  right edge are cut off.

`readings.json` holds every reading. The rules that `typeslides-render`, `typeslides-text`,
`typeslides-model`, `typeslides-pptx` and `typecore-color` now follow name this folder
beside the test pinning each.
