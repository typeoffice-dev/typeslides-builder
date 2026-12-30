# Theme overrides probe

Which theme PowerPoint takes a style reference in when a slide, a layout or a chart has a theme
override, how it lays the pictures of themes and table styles, what a placeholder takes of the style
of the placeholder above it, what words drawn over a chart inherit, and what it does with links and
pictures that lead nowhere.

```bash
python3 -I make_decks.py <dir> [<case>...]
```

Without a case all of them are written. A deck is made of
`package-files/binary/powerpoint/backgrounds.pptx` with its slides replaced. `chart-extended` adds
overrides to `corpus/decks/first-product/chartex-waterfall.pptx`, and the comment links are added to
`corpus/decks/powerpoint/comments-modern.pptx`. All three are under `testing`. The colours tell which theme was
taken: the accents of the master's theme are red, of a slide's override green, of a layout's blue and
of a chart's yellow. The fonts and the pictures of the schemes differ in the same way.

| Case | Decks | What they hold |
| --- | --- | --- |
| `scope` | `scope` | Slides with an override of their own on layouts with and without one: all three schemes or the colours alone, `bgRef` on the slide or the layout, the master's colour map beside an override. Master, layout and slide shapes refer to the three fills of the theme |
| `held` | `held`, `held-master` | Placeholders that take the style of the layout's (`held`) or the master's (`held-master`) placeholder, beside their own fill, style or list style |
| `order` | `order`, `order-master` | A layout's own properties against its style and a slide's style, with shapes and picture placeholders; a master's styled body placeholder against a layout's properties and style |
| `chart` | `chart`, `chart-pictures`, `chart-extended` | Charts with and without an override on slides with and without one, each scheme alone, a colour map of the chart, shapes drawn over a chart, styles 18 and 34. The formats fill with gradients (`chart`) or pictures (`chart-pictures`). `chart-extended` gives every extended chart an override |
| `table` | `table` | Table styles with a tiled or stretched picture behind the table, in rows, columns or the whole table; `a:fillRef` in a style, with and without a slide override; a style stated in the table, fills of the table and of its cells |
| `depth` | `depth` | Theme effect styles with a shadow, a scene and a bevel, beside a shape's own `a:effectLst`, `a:scene3d` and `a:sp3d`; a picture, a connector, and placeholders over a layout's |
| `apart` | `apart` | Effect styles that state one half of a 3-D format each, or both with `phClr`; placeholders whose layout styles differ; the same shapes in a group with a scene and in one without |
| `lines` | `lines` | Lines that state a fill and no width, dashes and widths alone, under style references of the shape and of the layout, among them a dotted round-capped line of the layout |
| `tiles` | `tiles` | Pictures tiled over tables of uneven cells: whole table, regions, cells of their own, right to left |
| `over-charts` | `over-charts` | Shapes over a chart with and without `cdr:style`, words with and without a colour, under a chart override and a chart colour map |
| `words` | `words` | Three charts, each with nine shapes over it: words that state nothing, with a `cdr:style`, a list style, a level, a size or a bullet of their own. The master's `p:otherStyle`, the presentation's `p:defaultTextStyle` and the second chart's `c:txPr` state a look of their own each, the third chart has a theme override; two shapes of the slide stand beside each chart |
| `words-breaks` | `words-breaks-default`, `words-breaks-none` | A chart with long words in two narrow shapes and kerning pairs in two wide ones, each without and with a `cdr:style`, in 20 pt Calibri; the presentation with and without its `p:defaultTextStyle` |
| `titles` | `titles` | Chart, axis, automatic and cell titles with and without `a:defRPr`, in chart styles none, 34 and 42, with and without a slide override |
| `keys` | `keys` | Legend keys under chart styles 10, 18, 26 and 42, pie, doughnut and area charts, series with a fill of their own, and 28 pt legends |
| `links` | `links`, `links-comments`, `links-comment-none`, `links-gone`, `links-empty`, `links-no-id`, `links-shape-no-id` | Links without `r:id`, with and without an action, on a slide; links of a modern comment to an address and to a slide, with relationships and without; a slide for each link whose `r:id` names no relationship or is empty (`-gone`, `-empty`), on runs and shapes, for the click and the pointer |
| `lost` | `lost-theme`, `lost-override`, `lost-override-rel`, `lost-table`, `lost-table-rel` | A theme, a theme override or the table styles naming a picture file the package lacks (`-rel`: the part's relationships are gone). The theme and override decks are made of a deck in which several slides are related to one override part |

## Results (PowerPoint 16.114 for Mac, 2026-12-30)

Read from the PDF PowerPoint exports, drawn at 96 dpi, and from the file it saves again.

### `scope`

- Colours, fonts and formats each come by themselves from the nearest override that states that
  scheme: the slide's, else the layout's, else the master's theme.
- This holds for everything the slide shows: its own shapes, the layout's and the master's shapes
  (their fonts too), its placeholders, and the background wherever the `bgRef` stands (slide, layout
  or master). The picture of a format comes from the part the format scheme comes from.
- `a:masterClrMapping` beside an override changes nothing.
- An override part may belong to one slide or layout only. A deck whose slides share one is repaired,
  and the second slide loses it.
- The fill of format 2 (background 1002) is tiled and that of format 3 (1003) stretched with a
  duotone from black to `phClr`, as the fills state, with the colour of the reference in the duotone.
  A stretched background covers the whole slide.

### `held`

- A placeholder takes the style of the placeholder it pairs with, in all four references: line, fill,
  effect, and font with its colour.
- A style stated nearer takes the place of the whole one above. Index 0 states nothing at all.
- Levels stack as wholes, from the lowest: master style, master properties, layout style, layout
  properties, slide style, slide properties.
- In text, the layout's `a:fontRef` stands below the layout's list style and above the master's.

### `order`

- The slide's own style wins over the layout's own properties: over a yellow fill and a grey line in
  the layout's `p:spPr`, a `p:style` of accent 2 and accent 6 on the slide is drawn green and cyan.
  With a style of index 0 nothing is drawn.
- A line property not stated nearer (dash, width) stays from further up.
- Pictures (`p:pic`) in styled picture placeholders take line and effects the same way.
- The layout's style wins over the master's own `a:noFill`.

### `chart`

- A chart's override replaces, scheme by scheme (colours, fonts, formats), the theme the slide gives.
  The chart's `c:clrMapOvr` applies on top.
- Shapes drawn over the chart keep the slide's theme for fills, lines and effects. Their text without
  a colour or font of its own, in shapes with a `cdr:style`, takes the override's text colour and
  font.
- The override of an extended chart is applied the same way (colours, fonts).

### `table`

- `a:tblBg` is one picture under the whole table, tiled or stretched over the table's box.
- A stretched row or column fill is laid in each cell. Tiles are aligned as under `tiles`.
- Pictures of a style in the deck's list come from the relationships of `tableStyles.xml`, those of an
  `a:tableStyle` stated in the table from the slide's.
- `a:fillRef` in a table style is the theme fill of the nearest override. In `a:tblBg` it is
  stretched over the table.

### `depth`

- `a:scene3d` and `a:sp3d` are taken from effect styles too (the order is under `apart`).
- Index 0 of `a:effectRef` hides the layout's effects and leaves its scene and 3-D format. An own
  `a:effectLst` replaces the effects alone.
- An empty `<a:sp3d/>` in a scene gives a lit face without a bevel. An `a:sp3d` without any scene is
  drawn flat.
- A shape with neither a fill nor a line is its words alone, which cast the shadow themselves.
- Pictures and connectors take the style's bevel and light too.

### `apart`

- `a:scene3d` and `a:sp3d` each come by themselves from the nearest of: the node's `p:spPr`, the
  effect style its own `a:effectRef` names, the layout placeholder's `p:spPr`, the effect style that
  one's reference names, the master placeholder's `p:spPr`, the effect style of its reference. An
  effect style that states one half lets the other half come from the next stage.
- `phClr` in `a:extrusionClr` and `a:contourClr` is the colour of the reference.
- In a group with a scene, the group's scene applies with the shape's (inherited) 3-D format. In a
  group without one, shapes are drawn as outside it.
- A contour (`contourW` 50800) under a turned camera follows every edge of the solid (front, sides,
  silhouette) and is 5.3 px wide at 96 dpi.

### `lines`

- A dash of no length under a round or square cap is a dot.
- `a:lnRef idx="0"` beside a line that states a fill and no width gives the layout's width.

### `tiles`

- Every cell aligns its tile by its own size but from the table's top left corner:
  origin = table corner + alignment × (cell size − tile size) + `tx`/`ty`.
- The same holds for a style's whole table, its regions and a cell's own fill, and in a right-to-left
  table (from the table's left edge).

### `over-charts`

- Words that state no colour in a shape without `cdr:style` are black (000000), not `tx1`.
- With a `cdr:style` they take the colour of its font reference from the chart's override.
- Colours the words state follow the chart's override and its `c:clrMapOvr` (accent 1 mapped to
  accent 5 is drawn 007700).
- Fills and lines keep the slide's theme, untouched by the chart's colour map.

### `words`

- Words over a chart take no text style of the master, the presentation or the chart. Stating
  nothing, they are 11 pt, regular, black, aligned left, in the minor face of the chart's override,
  else of the slide's theme. Level 2 stands 36 pt in.
- A `cdr:style` gives them the colour of its font reference. A font reference without a colour leaves
  them black.
- A list style of the shape and the words' own properties apply over that (12 pt bold centred;
  14 pt), and a bullet and its indent as stated.
- The major and the minor face are the same in this deck, so the face a reference with `idx="major"`
  gives is not told.
- Latin words stay whole, with or without a `cdr:style` and whether the presentation states a default
  text style or not: at 20 pt in a shape 0.19 of the chart wide, "documentation of unmistakable
  characteristics" is drawn as "documentati", "on of", "unmistakable", "characteristic", "s" in all four
  shapes. A word is divided only where it is wider than a line.
- They are not kerned: at 20 pt Calibri, AVAVAVAV, ToToToTo and WAWAWAWA are 91.96, 81.04 and 117.47 pt
  wide, the sums of the advances (91.68, 81.17, 117.46), where the font's kerning would make them 85.39,
  74.06 and 111.48.

### `titles`

- A typed title or axis title whose paragraph states `a:defRPr` without a colour, the automatic title
  (the series' name) and a title read from a cell (with or without a `c:txPr`) are drawn bold in the
  theme's minor face, at 1.2 times the chart's size, in the chart's text colour.
- That colour is `tx1` of the theme in force (the slide's or the chart's override), and white (`bg1`)
  under styles 41 to 48.
- A typed title without paragraph defaults stays 18 pt Arial, regular, black, under dark styles too.

### `keys`

- A legend key is drawn in the fill of its series or point: the chart style's gradient or picture
  stretched over the key, an own stretched picture likewise, an own tiled picture from the key's top
  left corner at its own size, an own gradient.
- Styles 18 and 26 fill the slices of a pie and a doughnut and the areas of an area chart with the
  theme's third fill, as they fill columns; a picture is stretched over each slice's (or the area's)
  own bounding box. Other chart kinds, the outlines of row 5 and the effects are
  not measured.
- An own tiled picture in a bar is tiled at the picture's own size from the bar's top left corner.

### `links`

- `links`: a slide jump (`action="ppaction://hlinksldjump"`) without `r:id` makes PowerPoint ask to
  repair. It is saved as `r:id=""` without its action.
- A link that states neither an `r:id` nor an action opens without a question and is saved with
  `r:id=""` and `action="ppaction://noaction"`, in a run and on a shape, its tooltip dropped
  (`links-no-id`, `links-shape-no-id`). One with `r:id=""` and no action is treated likewise
  (`links-empty`).
- `links-gone`: a link whose `r:id` names no relationship makes PowerPoint ask to repair and say that
  it removed unreadable content. Every link stays, with `r:id=""` and its own action and tooltip:
  `hlinksldjump`, `hlinkfile`, `hlinkpres` and `hlinkshowjump` alike, in a run and on a shape, for
  the click and for the pointer (`a:hlinkHover`, `a:hlinkMouseOver`).
- A link with `r:id=""` and `invalidUrl="http://"` is kept, and PowerPoint relates it to an external
  target `NULL`.
- `links-comment-none`: a modern comment's links without `r:id` open without a question and are saved
  with `r:id=""`.
- `links-comments`: a comment's link to a slide opens without a question and is saved with `r:id=""`,
  the slide relationship dropped. The external link is kept.

### `lost`

- `lost-theme`: PowerPoint asks to repair. The fill stays an `a:blipFill` whose blip names nothing,
  and the theme's `.rels` is gone.
- `lost-table`, `lost-table-rel`: the deck opens without a question. The fills stay, with blips
  without `r:embed`. An `a:tableStyle` stated in a table is moved into the deck's list.
- `lost-override`, `lost-override-rel`: no reading is recorded.
