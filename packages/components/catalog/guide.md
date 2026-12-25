# TypeSlides authoring guide

## Rules

- [lint-import-scope] Import only from `@typeslides/components` and the deck's own modules.
- [lint-statement-subset] Write imports, literal constants, top-level `data("data/a.xlsx")` constants and function components that return JSX; export the slide component as the default.
- [lint-expression-subset] Write literals, names bound to literals, `.map` over a literal list returning JSX, spreads of literal objects, ternaries on literals, and data reads with literal arguments (`a.cell("B3", { format: "#,##0" })`, `{...a.table("A1:D5")}`, `a.rows("A1:C9").map((r) => ...)` with `r.text("Share")`).
- [lint-map-key] Give every element a `.map` makes a `key`.
- [unit-missing] Write every length, text size, angle and percent with its unit: "2.5cm", "18pt", "30deg", "50%".
- [unit-invalid] Use only the units a prop takes: lengths in cm, mm, in, pt or px.
- [hex-theme] Name a theme color by its slot, `{ scheme: "accent1" }`, not by its hex value.
- [frame-in-box] Size an element inside a `Box` with `width` and `height`, never `frame`.
- [lint-library-first] Use the library component that gives the tree you need: `Title`, not a `Shape` with a title placeholder.
- [lint-convenience-first] Write the convenience prop where there is one: `frame`, not `spPr.xfrm`.
- [layout-unknown] Put every slide on a slide layout id the deck defines.
- [placeholder-unpaired] Give a placeholder the `type` and `idx` of a placeholder its slide layout has.
- [key-duplicate] Give each element of a slide, each layout of a master and each master of a deck its own `key`.
- [reference-dangling] Point an effect's `target` and `trigger`, a connector's ends and an `anchor` at the key of an element on the same slide, and a `SlideRef`'s `to` at a slide key.
- [child-not-allowed] Put a child only where its parent takes it.
- [library-invalid] Keep a library component's own rules: rows no longer than the table's columns.
- [footnote-unplaced] Show each `Footnote` in its slide's `Footnotes` or a `SourceList`.
- [layout-overflow] Keep text within its box: shorten it or give the box room.

## Index

### structure

- Box: A container that places its children by flex or grid, written as a group only when `group` is set.
- CustomShow: A custom show: a named list of slides, by key.
- HandoutMaster: The handout master: its theme and its shapes.
- Layout: A slide layout: its placeholders and shapes, which the slides that name it follow.
- Master: A slide master: its theme, its layouts and its shapes.
- Notes: A slide's notes page: its paragraphs go into the body placeholder.
- NotesMaster: The notes master: its theme and its shapes.
- Presentation: The deck: masters, slides, sections, settings.
- PresentationProperties: A presentation's show settings and its recent colours.
- Section: A named run of slides.
- Slide: A slide: the layout it follows, its shapes, its effects, its notes and its comments.
- Theme: A theme: the color scheme, font scheme and format scheme of a master.
- ThemeOverride: Colors, fonts and formats a layout, slide or chart takes instead of its master's theme.
- Variant: Children kept only in some document variants.
- ViewProperties: A presentation's views and its snap grid.

### text

- Agenda: The deck's sections, the current one in bold.
- Br: A line break inside a paragraph.
- CenteredTitle: The centred title of a title slide.
- DateTime: The date, in the date placeholder: a date field of `format`, or the children given.
- Field: A field PowerPoint fills in: a slide number or a date.
- Footer: The footer text, in the footer placeholder.
- Footnote: A footnote's raised number; Footnotes and SourceList show its text.
- Footnotes: The footnotes of its slide.
- KeyMessage (design: band, subtle): The slide's takeaway, set apart from the evidence.
- KpiTile (design: basic, headline): A figure tile: what it measures, the figure and its change.
- P: A paragraph of text: its runs, line breaks and fields, and its paragraph props.
- Placeholder: A shape that fills the placeholder `type` (and `idx`) of its slide's layout.
- Quote (design: block): A quote and who said or wrote it.
- R: A run of text with one set of character props.
- SlideNumber: The slide number, in its placeholder: a slide number field, or the children given.
- SlideRef: Another slide's number and title, linked to it.
- SourceList: Every footnote of the deck.
- SourceNote: A source line under a chart, table or figure.
- Subtitle: The subtitle of a title slide.
- TextBox: A text box: a rectangle that holds text, at a frame.
- Title: The slide's title, in its layout's title placeholder.

### list

- BulletList: A bulleted list of items, with sub-items one level deeper.

### table

- DataTable: A table of text cells by rows, with merged ranges.
- Table: A table: its grid of column widths and its rows, in a graphic frame.
- TableCell: One cell of a table row: its paragraphs, its props and the cells it spans.
- TableColumn: One column of a table grid: its width.
- TableRow: One row of a table: its height and its cells.

### chart

- AreaChart: An area chart of series over categories, standard or stacked.
- BarChart: A bar or column chart of series over categories.
- LineChart: A line chart of series over categories.
- PieChart: A pie or doughnut chart of one series.
- RadarChart: A radar chart of series over categories, one spoke per category.
- ScatterChart: A scatter chart: each series' values plotted over the numeric categories as x.

### media

- Narration: A slide's recorded narration.
- OleObject: An embedded file of another application (a workbook, a document), shown as its preview picture.
- Sound: A sound placed on a slide.

### shape

- Callout: A remark pointing at one part of a picture or chart.
- Connector: A line or connector, which can join two shapes by key.
- GraphicFrame: A graphic frame: a table, a chart, a diagram or an OLE object at a frame.
- Group: A group of shapes that move and scale together.
- NumberBadge (design: circle, ring): A number marking a step or an item.
- Picture: A picture, a video or an audio clip from a file in the deck folder.
- Shape: A preset or custom geometry with its fill, line and text.
- Swatch: A color shown with its name and value.

### animation

- Animate: A slide's effects, played in the order written.
- Appear: The target appears at once.
- Fade: The target fades in.
- FadeOut: The target fades out.
- FillColor: The target's fill changes to another colour.
- FloatIn: The target fades in while rising a little.
- FlyIn: The target flies in from an edge of the slide.
- FontColor: The target's text changes to another colour.
- GrowShrink: The target grows or shrinks, once or through several sizes.
- LineColor: The target's outline changes to another colour.
- MotionPath: The target moves along a path.
- Spin: The target turns around its centre.
- Split: The target opens from its vertical centre line.
- Transparency: The target becomes see-through until the slide ends, or for its duration.
- Wipe: The target is wiped in from a side.
- Zoom: The target grows from its centre.

### comment

- Comment: A comment on a slide: its author, when it was made, where it sits, its text and its replies.

### diagram

- Cycle: A closed sequence: stages that repeat, the last joined to the first.
- Hierarchy: Above and below: a whole broken into parts by level.
- HubSpoke: A center and what it connects to.
- Lanes: Membership and order: items by lane and step.
- ProcessSteps (design: chevron): Steps in order, read left to right.
- Pyramid (design: tapered): A ranking: levels from few at the top to many at the base.
- Quadrant: Two axes in contrast: the four cells of a two-by-two grid.
- SmartArt: A SmartArt diagram of items, which PowerPoint lays out by its layout and fills with its colors.
- Venn: Overlap: two or three sets and what they share.

## Types

`+item` and `+container`: the layout props an element placed by a `Box` and a `Box` take.

`+effect`: { target: string; start?: EffectStart; duration?: number; delay?: number; repeat?: number | "untilNextClick" | "untilSlideEnd"; trigger?: string | { media: string; bookmark: string }; autoReverse?: boolean; rewind?: boolean; accel?: Percent; decel?: Percent; speed?: Percent }.

`+build`: { build?: "object" | "paragraph" | "word" | "letter"; gap?: number | Percent }.

- Box: { group?: boolean; area?: AreaSpec } +item +container
- CustomShow: { name: string; slides: string[] }
- HandoutMaster: { cSld?: Omit<CommonSlideDataProps, "spTree">; clrMap?: PHandoutMasterProps["clrMap"] } +props of `p:CT_HandoutMaster`
- Layout: { id: string; cSld?: Omit<CommonSlideDataProps, "spTree"> } +props of `p:CT_SlideLayout` +container
- Master: { id: string; cSld?: Omit<CommonSlideDataProps, "spTree">; clrMap?: SlideMasterProps["clrMap"] } +props of `p:CT_SlideMaster` +container
- Notes: { cSld?: Omit<CommonSlideDataProps, "spTree"> } +props of `p:CT_NotesSlide`
- NotesMaster: { cSld?: Omit<CommonSlideDataProps, "spTree">; clrMap?: PNotesMasterProps["clrMap"] } +props of `p:CT_NotesMaster`
- Presentation: { notesSz?: PPresentationProps["notesSz"]; package?: Package; documentFiles?: { core?: string; extended?: string; custom?: string; thumbnail?: string }; printerSettings?: string; customXml?: ({ item: string; properties?: string })[]; preservedParts?: PreservedPart[] } +props of `p:CT_Presentation`
- PresentationProperties: the schema props of `p:CT_PresentationProperties`
- Section: { name: string }
- Slide: { layout: LayoutId; cSld?: Omit<CommonSlideDataProps, "spTree"> } +props of `p:CT_Slide` +container
- Theme: the schema props of `a:CT_OfficeStyleSheet`
- ThemeOverride: the schema props of `a:CT_BaseStylesOverride`
- Variant: { only?: VariantMatch; except?: VariantMatch }
- ViewProperties: the schema props of `p:CT_ViewProperties`
- Agenda: { highlight?: string; numbered?: boolean; pageNumbers?: boolean; size?: FontSize; color?: Color; frame?: Frame; name?: string; shape?: Residue<ShapeProps> } +item
- Br: the schema props of `a:CT_TextLineBreak`
- CenteredTitle: { frame?: Frame; geometry?: Geometry; fill?: Fill; line?: Line; name?: string; tags?: Tags; shape?: Residue<ShapeProps> } +item
- DateTime: { idx?: number; format?: string; frame?: Frame; geometry?: Geometry; fill?: Fill; line?: Line; name?: string; tags?: Tags; shape?: Residue<ShapeProps> } +item
- Field: the schema props of `a:CT_TextField`
- Footer: { idx?: number; frame?: Frame; geometry?: Geometry; fill?: Fill; line?: Line; name?: string; tags?: Tags; shape?: Residue<ShapeProps> } +item
- Footnote: { id?: string } +props of `a:CT_RegularTextRun`
- Footnotes: { size?: FontSize; color?: Color; frame?: Frame; name?: string; shape?: Residue<ShapeProps> } +item
- KeyMessage: { fill?: Fill; color?: Color; size?: FontSize; frame?: Frame; name?: string; design?: "band" | "subtle"; shape?: Residue<ShapeProps> } +item
- KpiTile: { label: string | number; value: string | number; delta?: string; trend?: "up" | "down" | "flat"; valueSize?: FontSize; design?: "basic" | "headline"; upColor?: Color; downColor?: Color } +item
- P: the schema props of `a:CT_TextParagraph`
- Placeholder: { type: PlaceholderType; idx?: number; items?: ListItem[]; frame?: Frame; geometry?: Geometry; fill?: Fill; line?: Line; name?: string; tags?: Tags; shape?: Residue<ShapeProps> } +item
- Quote: { source: string | number; size?: FontSize; design?: "block" } +item
- R: the schema props of `a:CT_RegularTextRun`
- SlideNumber: { idx?: number; frame?: Frame; geometry?: Geometry; fill?: Fill; line?: Line; name?: string; tags?: Tags; shape?: Residue<ShapeProps> } +item
- SlideRef: { to: string; format?: string } +props of `a:CT_RegularTextRun`
- SourceList: { title?: string; size?: FontSize; color?: Color; frame?: Frame; name?: string; shape?: Residue<ShapeProps> } +item
- SourceNote: { size?: FontSize; color?: Color; frame?: Frame; name?: string; design?: "basic"; shape?: Residue<ShapeProps> } +item
- Subtitle: { frame?: Frame; geometry?: Geometry; fill?: Fill; line?: Line; name?: string; tags?: Tags; shape?: Residue<ShapeProps> } +item
- TextBox: { frame?: Frame; geometry?: Geometry; fill?: Fill; line?: Line; name?: string; autofit?: "shrink" | "shape"; tags?: Tags; shape?: Residue<ShapeProps> } +item
- Title: { frame?: Frame; geometry?: Geometry; fill?: Fill; line?: Line; name?: string; tags?: Tags; shape?: Residue<ShapeProps> } +item
- BulletList: { items: ListItem[]; bullet?: Bullet; placeholder?: PlaceholderSpec; frame?: Frame; name?: string; design?: "basic"; geometry?: Geometry; fill?: Fill; line?: Line; tags?: Tags; shape?: Residue<ShapeProps> } +item
- DataTable: { rows: TableCellSpec[][]; columns: Length[]; frame?: Frame; name?: string; descr?: string; rowHeight?: Length; rowHeights?: Length[]; header?: boolean; banded?: boolean; style?: string; design?: "basic"; cells?: DataTableCells; shape?: Residue<GraphicFrameProps> } +item
- Table: the schema props of `a:CT_Table`
- TableCell: the schema props of `a:CT_TableCell`
- TableColumn: the schema props of `a:CT_TableCol`
- TableRow: the schema props of `a:CT_TableRow`
- AreaChart: { categories: (string | number)[]; series: ChartSeries[]; title?: string; frame?: Frame; name?: string; descr?: string; legend?: ChartLegend; dataLabels?: boolean; grouping?: "standard" | "stacked" | "percentStacked"; design?: "basic"; graphicFrame?: Residue<GraphicFrameProps>; shape?: Residue<CChartSpaceProps> } +item
- BarChart: { categories: (string | number)[]; series: ChartSeries[]; title?: string; frame?: Frame; name?: string; descr?: string; legend?: ChartLegend; dataLabels?: boolean; direction?: "col" | "bar"; grouping?: "clustered" | "stacked" | "percentStacked"; truncatedAxis?: boolean; design?: "basic"; graphicFrame?: Residue<GraphicFrameProps>; shape?: Residue<CChartSpaceProps> } +item
- LineChart: { categories: (string | number)[]; series: ChartSeries[]; title?: string; frame?: Frame; name?: string; descr?: string; legend?: ChartLegend; dataLabels?: boolean; markers?: boolean; smooth?: boolean; design?: "basic"; graphicFrame?: Residue<GraphicFrameProps>; shape?: Residue<CChartSpaceProps> } +item
- PieChart: { categories: (string | number)[]; series: ChartSeries[]; title?: string; frame?: Frame; name?: string; descr?: string; legend?: ChartLegend; dataLabels?: boolean; doughnut?: boolean; holeSize?: number; design?: "basic"; graphicFrame?: Residue<GraphicFrameProps>; shape?: Residue<CChartSpaceProps> } +item
- RadarChart: { categories: (string | number)[]; series: ChartSeries[]; title?: string; frame?: Frame; name?: string; descr?: string; legend?: ChartLegend; dataLabels?: boolean; filled?: boolean; markers?: boolean; design?: "basic"; graphicFrame?: Residue<GraphicFrameProps>; shape?: Residue<CChartSpaceProps> } +item
- ScatterChart: { categories: (string | number)[]; series: ChartSeries[]; title?: string; frame?: Frame; name?: string; descr?: string; legend?: ChartLegend; dataLabels?: boolean; markers?: boolean; lines?: boolean; smooth?: boolean; design?: "basic"; graphicFrame?: Residue<GraphicFrameProps>; shape?: Residue<CChartSpaceProps> } +item
- Narration: { src: string; recorded?: number; clicks?: number[]; trim?: { start?: number | string; end?: number | string }; volume?: number; muted?: boolean; frame?: Frame; length?: number | string; events?: ({ kind: "trigger" | "play" | "stop" | "pause" | "resume" | "seek" | "null"; at: number | string; target: string | number; event?: string; to?: number | string })[]; laser?: (({ at: number | string; x: Length; y: Length })[])[]; ink?: { src: string; frame: Frame }; icon?: string; name?: string; shape?: Residue<PictureProps> }
- OleObject: the schema props of `p:CT_OleObject`
- Sound: { src: string; start?: { step?: number; delay?: number }; length?: number | string; trim?: { start?: number | string; end?: number | string }; fade?: { in?: number | string; out?: number | string }; volume?: number; muted?: boolean; loop?: boolean; slides?: number; frame?: Frame; hideInShow?: boolean; bookmarks?: ({ name: string; at: number | string })[]; icon?: string; name?: string; descr?: string }
- Callout: { fill?: Fill; line?: Line; frame?: Frame; name?: string; design?: "basic"; tailSide?: Side; tailOffset?: number; rounded?: boolean; shape?: Residue<ShapeProps> } +item
- Connector: the schema props of `p:CT_Connector` +item
- GraphicFrame: the schema props of `p:CT_GraphicalObjectFrame` +item
- Group: the schema props of `p:CT_GroupShape` +item
- NumberBadge: { number: string | number; size?: Length; fill?: Fill; color?: Color; textSize?: FontSize; frame?: Frame; name?: string; design?: "circle" | "ring"; shape?: Residue<ShapeProps> } +item
- Picture: the schema props of `p:CT_Picture` +item
- Shape: the schema props of `p:CT_Shape` +item
- Swatch: { color: Color; label: string | number; value?: string; chipHeight?: Length; design?: "basic" } +item
- Animate: {  }
- Appear +effect +build
- Fade +effect +build
- FadeOut +effect +build
- FillColor: { color?: Color } +effect
- FloatIn +effect +build
- FlyIn: { from?: Side } +effect +build
- FontColor: { color?: Color } +effect +build
- GrowShrink: { size?: Percent | { width?: Percent; height?: Percent } | ({ at: Percent; size: Percent })[] } +effect +build
- LineColor: { color?: Color } +effect
- MotionPath: { path?: string; preset?: number; marks?: { points?: string; angle?: Angle; center?: { x: Percent; y: Percent } } } +effect +build
- Spin: { by?: Angle } +effect +build
- Split +effect +build
- Transparency: { amount?: Percent } +effect +build
- Wipe: { from?: Side } +effect +build
- Zoom +effect +build
- Comment: { author: string; created: string; id?: string; initials?: string; status?: "active" | "resolved" | "closed"; pos?: { x: Length; y: Length }; replies?: CommentReply[] }
- Cycle: { items: (string | number)[]; diameter: Length; nodeSize?: Length; fill?: Fill; color?: Color; textSize?: FontSize; design?: "basic" } +item
- Hierarchy: { items: ListItem[]; nodeWidth?: Length; levelGap?: Length; siblingGap?: Length; fill?: Fill; color?: Color; textSize?: FontSize; design?: "basic" } +item
- HubSpoke: { center: string | number; items: (string | number)[]; radius: Length; nodeSize?: Length; centerSize?: Length; fill?: Fill; color?: Color; textSize?: FontSize; design?: "basic" } +item
- Lanes: { lanes: (string | number)[]; steps: number | (string | number)[]; items: LaneItem[]; laneLabelWidth?: Length; fill?: Fill; color?: Color; textSize?: FontSize; design?: "basic" } +item
- ProcessSteps: { items: (string | number)[]; stepHeight: Length; fill?: Fill; color?: Color; textSize?: FontSize; design?: "chevron" } +item
- Pyramid: { items: (string | number)[]; width: Length; layerHeight: Length; taper?: Length; fill?: Fill; color?: Color; textSize?: FontSize; design?: "tapered" } +item
- Quadrant: { items: (string | number)[]; xAxis?: string; yAxis?: string; fill?: Fill; color?: Color; textSize?: FontSize; design?: "basic" } +item
- SmartArt: { frame: Frame; items: SmartArtItem[]; name?: string; morph?: string; descr?: string; decorative?: boolean; layout?: "list" | "process" | "cycle"; colors?: "accent1" | "accent2" | "accent3" | "accent4" | "accent5" | "accent6" }
- Venn: { items: (string | number)[]; size: Length; shared?: string; overlap?: number; fill?: Fill; color?: Color; textSize?: FontSize; design?: "basic" } +item
