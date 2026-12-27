# Feature deck outline

`testing/feature-deck` is one sectioned deck written in TSX with `@typeslides/components` and
built by `typeslides export`. Each slide names the feature it checks in its title and says in a look-at line
what a reader should check. `MIGRATION.tsv` maps every VRT case to the slide that carries it or to
the deck kept for it; this file is the deck's design and slide list. The fixtures the slides were
lifted from are deleted; commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds them.

## Deck

| Item | Decision | Why |
| --- | --- | --- |
| Slide size | 12192000 x 6858000 EMU (13.333 x 7.5 in), written as `"12192000emu"` and `"6858000emu"` | PowerPoint's default and the extended chart decks' size; `"13.333in"` writes 12191695. No case depends on its old deck's size: every tolerance is measured again against PowerPoint's render of this deck in stage 3 |
| Theme colours | the Office scheme the writer decks carry (dk2 44546A, accent1 4472C4 ... accent6 70AD47) | `fills/theme-colours` checks the scheme colours; the editor-saved fixtures' 2007 scheme changes no other check, since every case is re-measured |
| Theme fonts | major and minor Calibri; East Asian runs name Noto Sans CJK KR | the faces PowerPoint drew the old cases in, counted over every `fonts.txt` of the references: Calibri (regular, bold, italic), Arial, Cambria Math, Malgun Gothic, Noto Sans CJK KR 2.004, and never Calibri Light; the VRT faces rule (`testing/vrt/README.md`, 「The faces」) finds each by the PostScript name PowerPoint embedded, so the deck adds no face of its own |
| Theme format scheme | the fill, line, effect and background fill style lists of the editor-saved fixtures' Office theme, imported with `typeslides import` from `testing/fixtures/background-reference.pptx` | `fills/background-reference-*` draws `p:bgRef` 1001 and 1002 through `bgFillStyleLst` and idx 2 through `fillStyleLst` |
| Presentation | `strictFirstAndLastChars` left at its default (1); a `defaultTextStyle` stating `latinLnBrk="0"` on every level | `typeslides export` writes no default text style and no master `otherStyle`; PowerPoint then breaks a Latin word inside a text box (`testing/powerpoint-probes/ppt-findings`, latin breaks), which would move the text of every slide |
| Masters | `feature`: title and look-at placeholders only, layouts `check` and `check-tall`; `light`: white background and a 2E4057 bottom stripe 0.3 in tall at y 7.2 in, layout `light-check`; `dark`: background 1B2838 with a white title and look-at line, layout `dark-check`; `light` and `dark` are used by `masters/*` only. Every master states the editor-saved master text styles with the title at 28 pt, left aligned, and the first body level at 14 pt without a bullet | a deck holds several `Master` components; the shapes of `writer-13` and the stripe of `writer-features` slide 7 stay off every other slide |
| Layout `check` | title at y 0.30 in (0.80 in tall, 28 pt), look-at body placeholder at y 1.10 in (0.40 in tall, 14 pt), content area x 0.50 to 12.83 in, y 1.60 to 7.20 in | one position for the title and the look-at line on every slide |
| Layout `check-tall` | in master `feature`: title at y 0.03 in (0.30 in tall, 18 pt), look-at body placeholder at y 0.33 in (0.20 in tall, 11 pt), both without top and bottom insets; content area x 0.50 to 12.83 in, y 56 px to the slide bottom (`CONTENT_TALL`) | a fixture frame taller than layout `check`'s 537 px content area (`charts/user-shapes` 640 px, `extended-charts/*` 624 px) keeps its size: content is moved, never scaled |
| Notes | only `text/sections-notes` and `text/sections-notes-2` carry notes | notes pages are not compared |
| Sections | the section list below, in that order, one `Section` each | A2 |

### Files

```
testing/feature-deck/
  deck/                      the deck folder `typeslides export` reads
    deck.tsx                 Presentation, the three masters, one Section per entry of `sections`
    theme.ts                 the theme values above, the default text style, the editor-saved master text styles
    check.tsx                CheckSlide({ id, title, lookAt, layout?, textColor?, children }), PX, CONTENT, CONTENT_TALL, moved()
    section.ts               DeckSection: a section's name and its slides
    masters/feature.tsx  masters/light.tsx  masters/dark.tsx  masters/placeholders.tsx
    sections/<section>.tsx   one per section: imports its slide files and lists them in order
    sections/<section>/<slide>.tsx   one file per slide, default export, key "<section>/<slide>"
    media/                   pictures the slides name, as <section>-<name>
  variants/<name>/deck.tsx   a variant deck: kinsoku-standard, no-default-text-style; built only by build.py,
                             which stages it with copies of theme.ts, check.tsx and masters/
  variants/<name>/<name>.pptx   the built variant, committed (A3)
  feature-deck.pptx          the built deck, committed (A3)
  slides.tsv                 section, slide key, slide number, written by build.py from the sources
  build.py                   build: export the deck and write slides.tsv; check: the drift check (A3)
  lift.py                    print a fixture slide's elements as JSX, moved by whole pixels
  compare.py                 compare a deck slide with its fixture slide, pixel by pixel
  migration_check.py         check that MIGRATION.tsv names every fixture slide and every deck slide (A1)
  path_check.py              find repository paths named in code and documents that resolve nowhere (A6);
                             path_check.allow lists the made-up paths tests feed the code they test
  fixtures.py                the commit holding the deleted fixtures, read by compare.py and lift.py
  slides.rs                  the deck's path and a slide by key, for the crate tests that read the deck
  section-results/<section>.tsv   each slide's comparison and its result
  README.md  SECTION-GUIDE.md  MIGRATION.tsv  OUTLINE.md  timing.md
```

The deck sits in `deck/` and each section in its own `sections/<section>.tsx`, so the agents
building sections in parallel edit disjoint files: `deck.tsx` imports every section file already
and leaves out a section whose slide list is empty. `SECTION-GUIDE.md` is the recipe.

### How a slide is made

1. `typeslides import <fixture> <scratch>` writes the fixture as TSX: the 94 VRT decks import and build
   again. `testing/fixtures/equations.pptx` reports one fraction without a denominator, which the
   import pads; a chart's user shapes drawing, chart style and colours come through as the
   `CdrDrawing`, `ChartStyle` and `ColorStyle` children of `Chart`.
2. The old slide's elements go into the slide file under `CheckSlide` (`lift.py` prints them); the
   old slide's own title box is dropped where the deck title says the same.
3. The content is moved into the content area, never scaled: a group's scale leaves font sizes as
   they are and changes the text layout. Content too large for one slide is split into two slides
   with the same id and a `-2` suffix, and `MIGRATION.tsv` names both. Every move is a whole number
   of pixels at 96 dpi (9525 EMU), so `compare.py` can prove each moved shape draws the same
   pixels as in the fixture.
4. Props the import wrote as raw schema objects (`spPr={{ ... }}`) are rewritten as the convenience
   props (`geometry`, `fill`, `line`, `frame`) where one exists, so a reader of the TSX sees the
   feature; the rest stays as written.

### Keys, not numbers

VRT cases name slides by key. A slide key such as `text/runs` exports and renders (checked with
`typeslides export` and `typeslides render`), but the package does not carry it, so a stage 2 script writes
`slides.tsv` (section, key, slide number) from the order of `deck.tsx` and its section files, and
the stage 3 cases select slides through it; inserting a slide renumbers no tolerance row.

### The drift check (A3)

A fresh `typeslides export testing/feature-deck <out> --saved-at 2026-01-01T00:00:00Z` (the time `build.py` gives)
must equal the committed `feature-deck.pptx` byte for byte. A 10-slide deck of absolutely placed shapes exported to the same bytes with and without
`TYPECORE_FONTS`; a `Box` layout places its children from measured text, so the check runs with
`TYPECORE_FONTS` set to the app font set TypeCORE's `scripts/fetch-fonts.py` fetches, the one the VRT uses.

## Kept decks

| Deck | Why it cannot be a slide of this deck |
| --- | --- |
| `testing/feature-deck/variants/kinsoku-standard` (TSX, replaces `testing/fixtures/kinsoku-standard.pptx`) | `strictFirstAndLastChars="0"` is a presentation attribute; the slides of the two kinsoku fixtures are byte-identical |
| `testing/feature-deck/variants/no-default-text-style` (TSX, new) | the Latin break inside a word that `writer-27`, `-30`, `-31`, `-32` and `-34` show comes from the presentation having no default text style; this deck states one, so a deck without one carries that inheritance (one slide, the text box of `writer-27` slide 3) |
| `testing/fixtures/embedded-objects.pptx` | PowerPoint stops at an embedded-content dialog (OLE frames, a video frame), which would block every slide's render |
| `testing/fixtures/content-parts.pptx` | an ActiveX control raises the same dialog; the content part is added to this deck without the control (`drawing/diagram-cache`) |
| `testing/consistency/decks/*` | cross-platform model consistency inputs, not VRT feature checks |
| `testing/corpus/decks/first-product/chartex-*` | corpus decks with other readers; their VRT cases move to `extended-charts/*`, the files stay |

No case is kept for the slide size: nothing in a case depends on its deck's size. No fixture embeds
fonts.

## Checks beside the PowerPoint mode

What PowerPoint gives no render of is checked by the VRT's other modes (`testing/vrt/README.md`):

- the `typecore-svg` backend: `--against svg` draws every slide of the feature deck and its
  variant decks through `typecore-svg` and `rsvg-convert` beside `typecore-raster`, each
  slide held to the counts measured on it (`testing/vrt/svg.tsv`);
- notes text pages: the same mode draws the notes pages of `text/sections-notes` and
  `text/sections-notes-2` (`render_notes_text`) through both backends;
- `content-parts`, `ole-preview` and `media-poster`: PowerPoint stops at an embedded-content
  dialog on their decks, so `--against snapshot` pins each slide to the render of it committed
  under `testing/vrt/snapshots/`, a regression pin rather than an oracle.

## Sections

The `Absorbs` column is generated from `MIGRATION.tsv`; `new coverage` marks a slide no old case
maps to. Scripts: Latin, Hang (Korean), Hans (Simplified Chinese), Hant (Traditional Chinese), Jpan
(Japanese).

### text: Text and scripts

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `text/scripts` | Scripts set side by side | each script's baseline, size and line height against the others | new coverage | TextBox, P, R (lang, font ea) | Latin, Hang, Hans, Hant, Jpan |
| `text/runs` | Run formatting | bold, italic, colour, glow, highlight, and raised and lowered runs at two thirds of their size | `writer-01_hello_world`, `writer-03_rich_text` | TextBox, R (rPr effectLst, baseline), TextTabStop | Latin |
| `text/runs-2` | Highlights and underlines on runs | the highlight behind its words and each underline style under its run | `writer-features` | TextBox, R (highlight, underline) | Latin |
| `text/underlines-latin` | Underline types in Latin | each dotted, dashed and wavy underline under its run, heavy and double ones included | `underlines` | Shape, R underline | Latin |
| `text/underlines-cjk` | Underline types in CJK | the underline under Hangul, Japanese, Simplified and Traditional Chinese runs against the Latin one | `underlines` | Shape, R underline | Latin, Hang, Hans, Hant, Jpan |
| `text/autonumber-levels` | Numbered lists by level | each level's number scheme and indent, restarts and a plain paragraph ending the list | `auto-numbering` | Shape, P (bullet autoNumber, level) | Latin |
| `text/autonumber-schemes` | Number schemes | numbers wider than their indent and the numbers at half-inch tab stops | `auto-numbering` | Shape, P bullet autoNumber | Latin |
| `text/picture-bullets` | Picture bullets | picture bullets beside their lines at full and half size, the 2 by 2 picture as one colour | `picture-bullet` | Shape, TextBlipBullet | Latin |
| `text/anchor-centre` | Body centred across its frame | the second body centred as a block (anchorCtr), its lines still left aligned | `anchor-ctr` | Shape (txBody bodyPr) | Latin |
| `text/line-spacing-points` | Exact point line spacing | the distance between baselines at percent, 36 pt and 12 pt spacing | `point-line-spacing` | Shape, TextSpacingPoint | Latin |
| `text/right-margin` | Paragraph right margins | where each paragraph wraps with and without a right margin, left and right aligned | `right-margin` | Shape, P (pPr marR) | Latin |
| `text/synthetic-bold` | Synthetic bold | bold runs in a family with no bold face widened by a stroke, beside a real bold face | `synthetic-bold` | Shape, R bold | Latin |
| `text/font-chain` | Unregistered family | runs naming a family nobody registered, drawn in the last-resort faces, and mixed runs split by face | `font-chain` | Shape, R font | Latin |
| `text/kinsoku-strict` | Kinsoku, strict | the small kana held off the start of a line | `kinsoku-strict-holds-the-small-kana` | Shape, P | Latin, Jpan |
| `text/vertical` | Vertical bodies | eaVert, vert and vert270 columns, upright CJK glyphs and turned Latin ones | `vertical-text` | Shape (bodyPr vert) | Latin, Hang, Hans, Hant, Jpan |
| `text/vertical-pitch` | Upright columns at 18 pt | the column pitch of Japanese, Korean, Simplified and Traditional Chinese at 18 pt | `vertical-pitch` | Shape (bodyPr vert eaVert) | Latin, Hang, Hans, Hant, Jpan |
| `text/vertical-pitch-2` | Upright columns at 24 pt | the column pitch of Japanese, Korean, Simplified and Traditional Chinese at 24 pt | `vertical-pitch` | Shape (bodyPr vert eaVert) | Latin, Hang, Hans, Hant, Jpan |
| `text/latin-break` | Latin words at the line end | the upper card (latinLnBrk 1) breaks inside a word, the lower (latinLnBrk 0) keeps every word whole; the same in the mixed boxes | `writer-27_hyperlinks`, `writer-30_pitch_deck`, `writer-31_report`, `writer-32_educational`, `writer-34_creative_portfolio` | TextBox, P (pPr latinLnBrk) | Latin, Hang |
| `text/breaks-direction-tabs` | Soft breaks, direction, tab stops | line breaks inside one paragraph, turned bodies (vert, vert270) and text at tab positions | `writer-features` | Shape, Br, TextTabStop | Latin |
| `text/grid` | A grid of text boxes | each cell's fill, corners and centred text | `writer-09_grid_layout` | TextBox | Latin |
| `text/grid-nested` | Nested grids of text boxes | each track's fill, corners and centred text under the banner | `writer-14_grid_advanced` | TextBox | Latin |
| `text/hyperlinks` | Linked runs and shapes | the six linked buttons and the plain line below them, drawn as they are on the dark background | `writer-27_hyperlinks` | Shape, R href, Hyperlink | Latin |
| `text/sections-notes` | Slides with notes | the slide drawn as it is with notes attached; the notes page is not compared | `writer-10_sections_slides_and_notes` | Slide, Notes | Latin |
| `text/sections-notes-2` | A second slide with notes | the slide drawn as it is with notes attached; the notes page is not compared | `writer-10_sections_slides_and_notes` | Slide, Notes | Latin |
| `text/wordart-arch` | Arched WordArt | textArchUp and textArchDown, centred, left and narrow, against their frames | `wordart-arch` | Shape (bodyPr prstTxWarp) | Latin |

How the text slides carry their cases:

- `text/runs` holds writer-03's runs and writer-01's heading; writer-features slide 1 (highlights
  and the underline styles) is `text/runs-2`, since the two do not fit one content area.
- `text/underlines-cjk` is `underlines` slide 1 and `text/underlines-latin` slide 2; slide 2's two
  columns of thirteen boxes are set as three columns whose frames overlap in their empty right
  parts.
- `text/vertical-pitch` is the 18 pt row of `vertical-pitch` and `text/vertical-pitch-2` the 24 pt
  row. On the 13.333 in slide the zh-TW column, which starts past the edge of the 10 in fixture
  slide, is drawn whole.
- `text/latin-break` carries the inside-a-word break of writer-27, -30, -31, -32 and -34 with
  writer-31 slide 2's summary card, once stating `latinLnBrk` 1 (the fixture's break) and once 0,
  and a Latin and Korean paragraph both ways. The other decks' broken boxes are on their
  `layouts/*` slides, where the deck's default text style keeps words whole.
- `text/hyperlinks` keeps writer-27's slide background (0D1B2A) and draws its title and look-at
  line in white (`CheckSlide` `textColor`); its jump to slide 3 lands on `text/latin-break`.
- `text/sections-notes` holds the centred lines of writer-10 slides 1 to 3 and slide 1's notes;
  `text/sections-notes-2` holds slide 4's line and its notes, since four 1.5 in boxes do not fit.
- `section-results/text.tsv` records each slide's comparison with its fixture slide.

### text-effects: Text effects

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `text-effects/run-shadows` | Run shadows | outer and inner shadows of runs, and a shape's shadow taking its words | `text-shadows` | Shape, R (rPr effectLst) | Latin |
| `text-effects/underline-styles` | Underline styles | the underline styles of the writer deck | `writer-25_text_effects` | TextBox, R underline | Latin |
| `text-effects/outlined-glyphs` | Outlined and glowing glyphs | glyph outlines, glows, a highlight and letter spacing | `writer-25_text_effects` | TextBox, R (rPr ln, effectLst) | Latin |
| `text-effects/glow-outline` | Glow and outline | a glowing heading and outlined text | `writer-features` | TextBox, R (rPr effectLst, ln) | Latin |
| `text-effects/gradient-runs` | Gradient runs | gradients laid over the lines, a bullet and an underline following them | `text-gradient` | Shape, R (rPr gradFill) | Latin |

### math: Equations

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `math/omml-structures` | Equation structures | fractions, scripts, radicals, n-ary and delimiters | `equations` | Shape, OMath, F, Rad, Nary, D, M | Latin |
| `math/equation-wrap` | Equations at the body width | where the long equation breaks | `equation-wrap` | Shape, OMathPara, OMath | Latin |
| `math/latex-equations` | Display equations | glyph advances rounded to 1/8 pt | `writer-11_equations` | Shape, OMath | Latin |
| `math/inline-equations` | Inline equations | an equation inside a sentence | `writer-11_equations` | Shape, OMath | Latin |

### shapes: Shapes and outlines

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `shapes/presets` | Preset shapes | solid and gradient fills, outer and inner shadows, a rotated triangle and a linked ellipse | `writer-02_shapes` | Shape geometry, fill, gradient fill, hyperlink, OuterShadowEffect, InnerShadowEffect | Latin |
| `shapes/showcase` | Preset geometry | each preset's outline with its name below, upArrow included | `writer-21_shapes_showcase` | Shape geometry | Latin |
| `shapes/custom-geometry` | Custom geometry | a star, an arrow and a chevron drawn from custom paths on a grey background | `writer-19_custom_geometry` | Shape (spPr custGeom), CustomGeometry, Path | Latin |
| `shapes/path-fill-modes` | Path fill modes | paths filled none, lighten, lightenLess, darken and darkenLess, and one shape holding a normal, a darken and a none path | `path-fill-modes` | Shape, Path fill | Latin |
| `shapes/connectors` | Connectors | straight, bent and curved connectors glued to the sides of the four boxes | `writer-15_connectors` | Connector, stCxn, endCxn | Latin |
| `shapes/custom-dashes` | Custom dashes and HSL colours | dash phases on straight and curved outlines, an empty dash list, hsl fills, outline and gradient, clamped saturation | `custom-dash-hsl` | Shape, DashStop, HslColor | Latin |
| `shapes/inset-lines` | Inset lines | a centred stroke (left) beside an inset one (right) on a rectangle and a rounded rectangle | `inset-stroke` | Shape (ln algn) | Latin |
| `shapes/inset-lines-2` | Inset lines on dashes and picture fills | a centred stroke (left) beside an inset one (right) on a dashed ellipse and on a 2 by 2 picture fill drawn as one colour | `inset-stroke` | Shape (ln algn, prstDash), fill picture | Latin |
| `shapes/rotated` | A rotated shape | the shape and its words turned together, beside an outline, a dashed outline and a hidden shape that is not drawn | `writer-12_new_features` | Shape frame rotation, hidden shape | Latin |
| `shapes/link-rotating-shadow` | Linked shape, rotating shadow | a web link and a slide jump on two buttons; the blue rectangle's shadow turns with it, the green one's does not | `writer-features` | Shape, hyperlink, slide jump, OuterShadowEffect rotWithShape | Latin |

### fills: Fills, colour and backgrounds

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `fills/patterns` | Pattern fills | each preset pattern's cells | `writer-16_pattern_fills` | Shape fill pattern | Latin |
| `fills/gradients-linear` | Linear gradients | stops, angles and dither | `writer-17_gradients` | Shape fill gradient | Latin |
| `fills/gradients-path` | Path gradients | circle and rectangle path gradients | `writer-17_gradients` | Shape fill gradient path | Latin |
| `fills/theme-colours` | Theme colours | each scheme colour and its transforms | `writer-22_theme_colors` | Shape fill scheme | Latin |
| `fills/colour-transforms` | Colour transforms | redMod, inv and gray on linear light, as PowerPoint draws them | `drawingml` | Shape (spPr solidFill transforms) | Latin |
| `fills/rotation` | Fills in turned shapes | fills and pictures that stay upright, tiled gradients and pictures | `fill-rotation` | Shape, Picture (blipFill tile, rotWithShape) | Latin |
| `fills/background-solid` | Solid background | the slide background behind the title | `writer-08_backgrounds` | Slide bg | Latin |
| `fills/background-solid-2` | Solid background, sample deck | the navy slide background behind the title and the words | `writer-sample` | Slide bg | Latin |
| `fills/background-blue` | Solid blue background | the solid 4472C4 background behind the black words | `writer-08_backgrounds` | Slide bg | Latin |
| `fills/background-picture` | Picture background | a picture stretched to the slide | `writer-08_backgrounds` | Slide bg blipFill | Latin |
| `fills/background-picture-2` | Picture background without stretch | a picture background whose fill states neither stretch nor tile | `writer-features` | Slide bg blipFill | Latin |
| `fills/background-warm` | Warm background | the warm FFF2CC background behind the words | `writer-08_backgrounds` | Slide bg | Latin |
| `fills/background-reference-1` | Background by reference 1 | p:bgRef idx 1001 through the theme's first background fill | `background-reference` | Slide bgRef, Theme bgFillStyleLst | Latin |
| `fills/background-reference-2` | Background by reference 2 | p:bgRef idx 1002, a gradient | `background-reference` | Slide bgRef | Latin |
| `fills/background-reference-3` | Background by reference 3 | p:bgRef idx 2, the theme's second fill style (not a background fill), in accent3 | `background-reference` | Slide bgRef | Latin |

### effects: Shape effects and 3-D

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `effects/outer-shadows` | Outer shadows | blur, distance and direction of each shadow, the inner shadow, reflection and glow | `writer-26_shadows_3d` | Shape (spPr effectLst) | Latin |
| `effects/shadow-transform` | Scaled and skewed shadows | shadows of a shape and a picture | `shadow-transform` | Shape, Picture, OuterShadowEffect | Latin |
| `effects/soft-edges-shapes` | Soft edges | soft edges on shapes | `soft-edges` | Shape, SoftEdgesEffect | Latin |
| `effects/soft-edges-mixed` | Soft edges on several kinds | soft edges with other effects | `soft-edges` | Shape, SoftEdgesEffect | Latin |
| `effects/transform` | Transform effects | skew and scale of each axis, the words drawn again in place | `transform-effect` | Shape, TransformEffect | Latin |
| `effects/three-d` | Bevels and extrusions | bevel bands, extrusion sides under oblique cameras, a contour, a camera turn | `three-d` | Shape (spPr scene3d, sp3d) | Latin |
| `effects/cube-camera` | A cube under its camera | the cube preset drawn without extrusion | `writer-26_shadows_3d` | Shape geometry cube, Scene3D | Latin |
| `effects/bevel-pattern-glow` | Bevel, pattern, glow | a bevelled shape beside pattern, glow and plain fills | `pattern-3d-text-effects` | Shape, Bevel, GlowEffect, fill pattern | Latin |
| `effects/source-pixel` | Effects keyed on picture pixels | colour change, alpha modulation by an offset copy, fill overlays | `source-pixel-effects` | Picture, ColorChangeEffect, AlphaModulateEffect, FillOverlayEffect | Latin |

### pictures: Pictures

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `pictures/stretch-fade` | Stretched and faded pictures | a stretched picture, one with an outer shadow, one turned and linked, one at 60% opacity | `writer-06_images` | Picture, OuterShadowEffect, hyperlink, alphaModFix | Latin |
| `pictures/geometry` | Pictures cut to outlines | preset and custom outlines, turned, shadowed and cropped; the last picture states no geometry and is not drawn | `picture-geometry` | Picture geometry | Latin |
| `pictures/blip-transform` | Picture transforms | a plain picture beside four whose blip states a scale, a skew, an offset, and a scale in grey | `transform-effect` | Picture (blipFill blip effects), Preserved a:xfrm | Latin |
| `pictures/svg-viewbox` | SVG pictures | the blue SVG rectangle alone, the red parts outside its viewBox cut, on the whole frame and stretched with a 10% inset | `svg-picture-clipped-to-its-viewbox` | Picture, SVGBlip | Latin |
| `pictures/metafile` | EMF picture | the metafile's hairline pens and its frame | `vector-metafile` | Picture (EMF source) | Latin |
| `pictures/alpha-effects` | Picture alpha effects | a plain picture beside alpha bi-level, colour replacement, hue and saturation, a red tint and a half-strength blue tint | `drawingml` | Picture, AlphaBiLevelEffect | Latin |

### tables: Tables

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `tables/styles` | Table styles | a filled header row, black cell borders and a right-aligned score column with coloured figures | `writer-04_tables` | Table | Latin |
| `tables/styles-2` | Table styles with banding | banded rows, a bold first column, green and red growth figures and a dark total row on a pale page | `writer-31_report` | Table | Latin |
| `tables/styles-3` | Table styles on a dark page | a filled header row, banded dark rows and coloured planet names on a dark page | `writer-32_educational` | Table | Latin |
| `tables/styles-4` | Plain table | black cell borders on every cell and no cell fill | `writer-sample` | Table | Latin |
| `tables/styled-italic` | Styled table with italic cells | banded rows, a filled header row, a last column in bold italic red, dark blue outer edges and light blue inner lines | `drawingml` | Table, TableStyleList | Latin |
| `tables/merging` | Merged cells | a title cell merged across all four columns and a label cell merged across two rows | `writer-20_table_merging` | Table (gridSpan, rowSpan) | Latin |
| `tables/rotated-cells` | Turned cell text | a vert cell over three rows declaring 40, 60 and 80 px, vert270 cells with wrap square and none, an upright cell | `rotated-cells` | Table, TableCellProperties vert | Latin |
| `tables/centred-cells` | Cells anchored at their middle | text centred as a block (anchorCtr) in the right column and anchored at the vertical middle in the last row | `centred-cells` | Table, TableCellProperties anchor, anchorCtr | Latin |
| `tables/cell-bevel` | Cell bevel | a table style's cell bevel lighting each cell, one cell stating its own bevel | `cell-3d` | Table, TableStyleList (cell3D) | Latin |
| `tables/row-heights-links` | Row heights and cell links | per-row heights from 0.3 to 0.8 in and a linked cell in underlined blue | `writer-features` | Table, R href | Latin |

### charts: Charts: types and labels

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `charts/stacked-column` | Stacked columns | the three series stacked in each quarter, the Sales and Quarter axis titles and the legend at the bottom | `writer-chart-grouping` | Chart (c:chartSpace) | Latin |
| `charts/percent-stacked-column` | 100% stacked columns | each quarter's three series stacked to the full plot height, ten gridlines apart | `writer-chart-grouping` | Chart (c:chartSpace) | Latin |
| `charts/stacked-area` | Stacked area | the three areas stacked on each other across the four quarters, North at the bottom | `writer-chart-grouping` | Chart (c:chartSpace) | Latin |
| `charts/stacked-line` | Stacked lines | each line drawn on the sum of the series below it, with its own marker shape | `writer-chart-grouping` | Chart (c:chartSpace) | Latin |
| `charts/clustered-column-a` | Clustered columns: gap width and overlap | the gap between the quarters and the space between the three columns of each quarter | `writer-chart-grouping` | Chart (c:chartSpace) | Latin |
| `charts/clustered-column-b` | Clustered columns: colours varied by point | one series whose four columns each take the next accent colour, and the legend naming the quarters | `writer-chart-grouping` | Chart (c:chartSpace) | Latin |
| `charts/line-markers` | Line markers | the circle, square and diamond markers, their sizes and colours, on the three lines | `writer-chart-markers` | Chart (c:chartSpace) | Latin |
| `charts/line-markers-2` | Line markers in a titled report chart | the diamond and square markers on the two twelve-month lines, the chart title and the light F4F6F8 background | `writer-31_report` | Chart (c:chartSpace) | Latin |
| `charts/scatter-smooth` | Smooth scatter | the smoothed curves through each series' points, the triangle and cross markers and the vertical gridlines | `writer-chart-markers` | Chart (c:chartSpace) | Latin |
| `charts/drop-lines` | Drop lines | the grey drop lines from each category's highest point down to the category axis | `writer-chart-decoration` | Chart (c:chartSpace) | Latin |
| `charts/up-down-bars` | Up-down bars and high-low lines | the dark up-down bars between the first and last series in each quarter and the high-low lines behind them | `writer-chart-decoration` | Chart (c:chartSpace) | Latin |
| `charts/label-parts` | Data label parts | each label naming the series, the category and the value, separated by a middle dot, with its legend key | `writer-chart-decoration` | Chart (c:chartSpace) | Latin |
| `charts/column-labels` | Column chart with labels | each column's label naming the product, the quarter and the value, and the chart title | `writer-05_charts` | Chart (c:chartSpace) | Latin |
| `charts/column-labels-2` | Titled column chart without labels | the four teal columns under the chart title, with the data labels and the axes deleted | `writer-30_pitch_deck` | Chart (c:chartSpace) | Latin |
| `charts/bar-legend-order` | Bar chart legend order | Product B listed before Product A in the legend, as the bars stack from the bottom up | `writer-05_charts` | Chart (c:chartSpace) | Latin |
| `charts/pie-labels` | Titled pie chart | the four slices from twelve o'clock clockwise and the chart title; the data labels are deleted | `writer-05_charts` | Chart (c:chartSpace) | Latin |
| `charts/pie-labels-2` | Pie chart with point colours on a dark slide | the slice colours each data point states and the chart title on the 0B0C10 background, beside the side panel's heading and text | `writer-32_educational` | Chart (c:chartSpace), Shape | Latin |
| `charts/line-advanced` | Line chart with gridlines | the value gridlines, the smoothed Organic line beside the straight Paid line, and the axis titles | `writer-24_charts_advanced` | Chart (c:chartSpace) | Latin |
| `charts/doughnut` | Doughnut | the three segments from twelve o'clock, the hole size and the legend under the ring | `writer-24_charts_advanced` | Chart (c:chartSpace) | Latin |
| `charts/scatter` | Scatter with lines | the one series drawn as a smoothed line in green with blue diamond markers | `writer-24_charts_advanced` | Chart (c:chartSpace) | Latin |
| `charts/dashboard-line` | Dashboard line | the four KPI cards above the two-line trend chart, on the 1A1A2E background | `writer-33_dashboard` | Chart (c:chartSpace) | Latin |
| `charts/dashboard-pie-bar` | Dashboard pie and column | the pie and the green column chart side by side in their two cards | `writer-33_dashboard` | Chart (c:chartSpace) | Latin |
| `charts/dashboard-area` | Dashboard area | the three stacked areas under the three summary cards | `writer-33_dashboard` | Chart (c:chartSpace) | Latin |
| `charts/stock-up-down` | Stock with up-down bars | the white rising and dark falling bars between open and close, and the high-low lines through them | `stock-charts` | Chart (c:chartSpace) | Latin |
| `charts/stock-hi-low` | Stock with high-low lines | one high-low line per category from the high to the low value, with no markers | `stock-charts` | Chart (c:chartSpace) | Latin |
| `charts/user-shapes` | Shapes drawn over a chart | the rounded callout, the ellipse, the triangle, the dashed line, the table-like boxes and the picture of the user shapes drawing, placed on the chart | `chart-user-shapes` | Chart, CdrDrawing | Latin |

### chart-axes: Charts: axes, scale and layout

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `chart-axes/scale-1` | Value axis: a stated scale | the 0 to 40 scale with major gridlines every 10 and minor gridlines every 2.5 | `writer-chart-scale` | Chart (c:chartSpace) | Latin |
| `chart-axes/scale-2` | Value axis: reversed | the columns hanging from the top of the reversed 0 to 40 axis, and the category axis title moved to the top | `writer-chart-scale` | Chart (c:chartSpace) | Latin |
| `chart-axes/scale-3` | Category axis: skipped labels | the category axis stating every second tick label and tick mark, on the 0 to 40 scale | `writer-chart-scale` | Chart (c:chartSpace) | Latin |
| `chart-axes/scale-4` | Axis and label number formats | the labels naming series, category and value, with the value axis stating the $#,##0 format | `writer-chart-scale` | Chart (c:chartSpace) | Latin |
| `chart-axes/scale-5` | Axis percent format | the 0 to 0.5 scale every 0.1 and the value labels, with the axis stating 0% and the labels 0.0% | `writer-chart-scale` | Chart (c:chartSpace) | Latin |
| `chart-axes/gridlines-titled-column` | Titled column chart with gridlines | the value gridlines behind the three clustered series, the chart title and the light F4F6F8 background | `writer-31_report` | Chart (c:chartSpace) | Latin |
| `chart-axes/gridlines-column` | Major and minor gridlines, columns | the black major category gridlines between the categories and the grey minor ones through their centres | `chart-gridlines` | Chart (c:chartSpace) | Latin |
| `chart-axes/gridlines-bar` | Major and minor gridlines, bars | the same gridlines turned with the bars: black between the categories, grey through their centres | `chart-gridlines` | Chart (c:chartSpace) | Latin |
| `chart-axes/gridlines-line` | Major and minor gridlines, lines | the value gridlines every 10, the black major and grey minor category gridlines, and the points on the gridlines | `chart-gridlines` | Chart (c:chartSpace) | Latin |
| `chart-axes/ticks-in` | Tick marks in | the major tick marks inside the plot and the minor ones outside, on the category axis | `chart-tick-marks` | Chart (c:chartSpace) | Latin |
| `chart-axes/ticks-cross` | Tick marks cross | the major tick marks crossing the vertical category axis and the minor ones inside | `chart-tick-marks` | Chart (c:chartSpace) | Latin |
| `chart-axes/ticks-out` | Tick marks out, every second tick | the outside major and crossing minor ticks on every second category, the reversed categories and the value axis on the right | `chart-tick-marks` | Chart (c:chartSpace) | Latin |
| `chart-axes/fitted-combo` | Fitted layout, column and line | the line series on the columns, the value axis crossing at B and the plot fitted to the frame | `chart-fitted-layout` | Chart (c:chartSpace) | Latin |
| `chart-axes/fitted-column` | Fitted layout, columns | the two rows of category labels (A to F under North, South and East) with their dividers | `chart-fitted-layout` | Chart (c:chartSpace) | Latin |
| `chart-axes/fitted-data-table` | Fitted layout with a data table | the data table under the plot with its legend keys, values and borders | `chart-fitted-layout` | Chart (c:chartSpace) | Latin |

### chart-effects: Charts: styles and effects

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `chart-effects/style-1` | Chart style 18 | the gradient fills and grey outlines style 18 gives the three series | `chart-styles` | Chart (c:chartSpace) | Latin |
| `chart-effects/style-2` | Chart style 35 | the blue plot area, the shades of one accent colour and the chart area outline style 35 gives | `chart-styles` | Chart (c:chartSpace) | Latin |
| `chart-effects/style-3` | Chart style 42 | the black chart area, the dark plot area, the bevelled gradient columns and the white axis text of style 42 | `chart-styles` | Chart (c:chartSpace) | Latin |
| `chart-effects/series-column` | Series effects, columns | the red glow and offset shadow on the first series and the inner shadow on the second | `chart-series-effects` | Chart (c:chartSpace) | Latin |
| `chart-effects/series-line` | Series effects, lines | the soft shadow offset down and to the right of the line and its markers | `chart-series-effects` | Chart (c:chartSpace) | Latin |
| `chart-effects/series-pie` | Series effects, pie | the soft shadow offset down and to the right of the whole pie | `chart-series-effects` | Chart (c:chartSpace) | Latin |
| `chart-effects/soft-edge-column` | Soft edges on columns | the 3 pt soft edge on the first series and the 8 pt soft edge with an inner shadow on the second | `soft-edges` | Chart (c:chartSpace) | Latin |
| `chart-effects/scope-area` | Effect scope, area | the shadow of the first area behind the glowing second area, both drawn once for the whole series | `chart-effect-scope` | Chart (c:chartSpace) | Latin |
| `chart-effects/scope-doughnut` | Effect scope, doughnut | the shadow of the doughnut series falling outside the ring and inside the hole | `chart-effect-scope` | Chart (c:chartSpace) | Latin |
| `chart-effects/scope-column` | Effect scope, columns | the glow on one column of the first series, the shadow on one green point, and the leaning shadow of the second series | `chart-effect-scope` | Chart (c:chartSpace) | Latin |
| `chart-effects/gradients-1` | Series gradients, two stops | the vertical gradient from navy at the top to peach at the bottom of every column | `chart-gradients` | Chart (c:chartSpace) | Latin |
| `chart-effects/gradients-2` | Series gradients, three stops | the navy, white and red stops at the top, middle and bottom of every column | `chart-gradients` | Chart (c:chartSpace) | Latin |
| `chart-effects/gradients-3` | Series gradients, stops short of the ends | the horizontal gradient holding navy up to 20% and peach from 60% of each column's width | `chart-gradients` | Chart (c:chartSpace) | Latin |
| `chart-effects/ring-shadow` | Doughnut shadow, flipped | the unblurred shadow flipped under the ring and leaning right, cut at the chart frame's bottom | `chart-ring-area-shadows` | Chart (c:chartSpace) | Latin |
| `chart-effects/area-shadow` | Area shadow, leaning | the blurred half-height shadow leaning left behind the area's right edge | `chart-ring-area-shadows` | Chart (c:chartSpace) | Latin |
| `chart-effects/leaning-line-1` | Leaning shadow, line | the blurred half-height shadow of the line leaning from its last point | `chart-leaning-shadows` | Chart (c:chartSpace) | Latin |
| `chart-effects/leaning-line-2` | Leaning shadow, flipped line | the unblurred shadow of the line flipped downward from its last point | `chart-leaning-shadows` | Chart (c:chartSpace) | Latin |
| `chart-effects/leaning-pie` | Leaning shadow, flipped pie | the unblurred shadow flipped under the pie and leaning right, cut at the chart frame's bottom | `chart-leaning-shadows` | Chart (c:chartSpace) | Latin |

### extended-charts: Extended charts

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `extended-charts/box` | Box and whisker, exclusive quartiles | the boxes, whiskers, medians, mean marks and outlier dots of one series, quartiles computed exclusive of the median | `chartex-box` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/box-2` | Box and whisker, inclusive quartiles | the mean line joining the quarters, the inner points and the mean marks, quartiles computed inclusive of the median | `chartex-box` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/box-3` | Box and whisker, two series | the North and South boxes side by side in each quarter, their outliers and the legend | `chartex-box` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/funnel` | Funnel with value labels | the centred bars narrowing from Leads to Won, the values inside them and the category labels left of the axis line | `chartex-funnel` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/funnel-2` | Funnel with a wide gap | the gap of half a bar between the funnel bars, without labels | `chartex-funnel` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/funnel-3` | Funnel with a hidden axis | the three bars filling the plot's width once the category axis is hidden, with their values inside | `chartex-funnel` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/histogram` | Histogram, automatic bins | the four bins PowerPoint chooses by itself and their (a, b] labels | `chartex-histogram` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/histogram-2` | Histogram, five bins | the five bins the stated bin count gives and their (a, b] labels | `chartex-histogram` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/histogram-3` | Histogram, bin size with underflow and overflow | the bins 10 wide closed on the left, and the <20 and ≥60 bins at the ends | `chartex-histogram` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/histogram-4` | Histogram from categories | one column per category, counted from the repeated category names | `chartex-histogram` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/offset` | Waterfall title and legend, no offset | the title centred at the top and the legend at the right, where the corpus deck's other slides move them from | `chartex-offset` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/offset-2` | Title moved right by cx:offset | the title moved right by a fifth of the chart's width | `chartex-offset` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/offset-3` | Title moved down by cx:offset | the title moved down by a fifth of the chart's height, over the plot | `chartex-offset` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/offset-4` | Title moved left and down by cx:offset | the title moved left by a fifth of the width and down by a tenth of the height | `chartex-offset` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/offset-5` | Legend moved left by cx:offset | the legend moved left by a fifth of the chart's width | `chartex-offset` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/offset-6` | Legend moved down by cx:offset | the legend moved down by a fifth of the chart's height | `chartex-offset` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/pareto` | Pareto, automatic bins | the binned columns largest first, the cumulative line and the 0% to 100% axis at the right | `chartex-pareto` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/pareto-2` | Pareto from categories | the category columns sorted largest first, the cumulative line and the legend at the top | `chartex-pareto` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/pareto-3` | Pareto, four bins | the four bins the stated bin count gives, sorted largest first, under the cumulative line | `chartex-pareto` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/sunburst` | Sunburst, one level | the five segments from twelve o'clock clockwise with their names inside | `chartex-sunburst` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/sunburst-2` | Sunburst, two levels | the inner ring of groups, the outer ring of items and the labels naming each item and its value | `chartex-sunburst` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/sunburst-3` | Sunburst, uneven depth | the hierarchy of uneven depth: 2024 in the inner ring, then Q1, Q2 and H2, then the months under Q1 and Q2 beside Q3 and Q4, all in one colour | `chartex-sunburst` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/treemap` | Treemap, one level | the squarified tiles in size order with their names and values | `chartex-treemap` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/treemap-2` | Treemap, banner parent labels | the parent names in a banner above each group of tiles | `chartex-treemap` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/treemap-3` | Treemap, overlapping parent labels | the parent names drawn over the group's top tile, the item names, and the legend of the groups | `chartex-treemap` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/waterfall` | Waterfall with subtotals | the start and end bars as totals, the rises and falls between them, the connector lines and the labels | `chartex-waterfall` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/waterfall-2` | Waterfall crossing zero | the bars rising and falling through the zero line, with connector lines and no labels | `chartex-waterfall` | ExtendedChart, ChartStyle, ColorStyle | Latin |
| `extended-charts/waterfall-3` | Waterfall, point colour and no connectors | the red point the chart colours by hand, the Year bar as a subtotal, and no connector lines | `chartex-waterfall` | ExtendedChart, ChartStyle, ColorStyle | Latin |

### masters: Masters and layouts

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `masters/light-master` | Shapes from the master | the dark stripe at the bottom comes from the master, the text boxes above it are the slide's own, on the master's white background | `writer-13_master_slides`, `writer-features` | Master, Layout, Shape | Latin |
| `masters/dark-master` | A second master | white title and this line from the master; the text box states no colour and draws black on the dark background | `writer-13_master_slides` | Master, Layout, Shape | Latin |

### motion: Animation and transitions

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `motion/entrance` | Shapes under entrance effects | the static slide: the two labels and the two shapes drawn before any effect plays | `writer-07_animations` | Shape, Slide timing (as the fixture wrote it, spids naming shapes by key) | Latin |
| `motion/emphasis` | Shapes under emphasis effects | the static slide: the three shapes above and the six labelled cards below, drawn before any effect plays | `writer-07_animations`, `writer-23_emphasis_animations` | Shape, Slide timing (as the fixture wrote it, spids naming shapes by key) | Latin |
| `motion/sequence` | An effect sequence | the static slide: the four shapes drawn before the sequence plays | `writer-29_animation_sequences` | Shape, Slide timing (as the fixture wrote it, spids naming shapes by key) | Latin |
| `motion/colour` | Colour, word and end condition effects | the static slide: the blue box, the sentence and the green box drawn before any effect plays | (none) | Shape, Slide timing (`p:animClr`, `p:iterate`, `p:endCondLst`) | Latin |
| `motion/transition` | A slide with a transition | the static slide: the blue bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |
| `motion/transition-push` | A slide with a push transition | the static slide: the orange bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |
| `motion/transition-wipe` | A slide with a wipe transition | the static slide: the green bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |
| `motion/transition-split` | A slide with a split transition | the static slide: the gold bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |
| `motion/transition-cover` | A slide with a cover transition | the static slide: the light blue bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |
| `motion/transition-zoom` | A slide with a zoom transition | the static slide: the purple bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |
| `motion/transition-p14` | A PowerPoint 2010 transition | the static slide: the red bar, the counter and the word on the dark background; the p14:flash transition is not drawn | `writer-18_transitions` | Shape, AlternateContent, Choice, Fallback (transition) | Latin |
| `motion/transition-diamond` | A slide with a diamond transition | the static slide: the teal bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |
| `motion/transition-blinds` | A slide with a blinds transition | the static slide: the amber bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |
| `motion/transition-checker` | A slide with a checker transition | the static slide: the dark slate bar, the counter and the word on the dark background | `writer-18_transitions` | Shape, Slide transition, background | Latin |

How the motion slides carry their cases:

- Each slide carries its fixture's `p:timing` as written, the fixture's own title box dropped; a
  `spid` names the shape's key, which the build writes as the shape's ID. The `Animate` presets
  cannot express these timings (zoom with fade, bounce, teeter, blink, bold flash).
- `motion/emphasis` holds writer-07 slide 2 above writer-23 slide 1 in one timing: writer-07's
  clicks, then writer-23's, writer-23's build groups numbered after writer-07's and every time node
  numbered again in document order; each time node and build otherwise as the fixtures wrote it.
- `motion/transition` carries writer-18 slide 1 (fade), `motion/transition-p14` slide 7 and
  `motion/transition-<kind>` each other slide, in the fixture's order, each with its counter, bar,
  background and transition.
- `section-results/motion.tsv` records each slide's comparison with its fixture slide.

### layouts: Dense layouts

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `layouts/infographic` | Infographic of number cards | the four cards under the rule: each card's fill, its large number and its label centred in it | `writer-28_infographic` | Shape | Latin |
| `layouts/pitch-cover` | Cover with a dark background | the bar, the large name and the tagline, and the closing line below them, in their colours on the dark background | `writer-30_pitch_deck` | Shape, Slide background | Latin |
| `layouts/pitch-cover-2` | Cover on a white background | the large name, the subtitle and the rule below them | `writer-sample` | Shape | Latin |
| `layouts/pitch-columns` | A list of dot bullets | the heading and each dot centred on its line of text | `writer-30_pitch_deck` | Shape | Latin |
| `layouts/pitch-columns-2` | A second list of dot bullets | the heading and each dot centred on its line of text | `writer-30_pitch_deck` | Shape | Latin |
| `layouts/report-cover` | Report cover | the year above the full-width rule and the subtitle below it, on the dark background | `writer-31_report` | Shape, Slide background | Latin |
| `layouts/report-summary` | KPI summary of many boxes | the four KPI cards with their coloured top edges, figures and changes, and the summary card's paragraph | `writer-31_report` | Shape, Slide background | Latin |
| `layouts/report-actions` | Numbered action items | each row's numbered circle, its item text and its coloured tag | `writer-31_report` | Shape, Slide background | Latin |
| `layouts/education-cover` | Cover with decorations | the sun, the planets in a row, the stars and the title and subtitle beside them | `writer-32_educational` | Shape, Slide background | Latin |
| `layouts/education-facts` | Fact cards | the four callout shapes, their tails and the centred text in each | `writer-32_educational` | Shape, Slide background | Latin |
| `layouts/education-quiz` | Quiz cards | each card's coloured outline, numbered circle, question and answers | `writer-32_educational` | Shape, Slide background | Latin |
| `layouts/portfolio-cover` | Portfolio cover | the gradient band, the triangle and the card over it, and the name, rule and lines of text | `writer-34_creative_portfolio` | Shape, Slide background | Latin |
| `layouts/portfolio-about` | Picture beside a paragraph | the picture and the wrapped paragraph beside it, under the kicker and heading | `writer-34_creative_portfolio` | Shape, Picture, Slide background | Latin |
| `layouts/portfolio-skills` | Skill bars | each skill's label, its bar over the grey track and the percentage | `writer-34_creative_portfolio` | Shape, Slide background | Latin |
| `layouts/portfolio-projects` | Project cards | the four cards with their coloured top edges, titles, descriptions and tags | `writer-34_creative_portfolio` | Shape, Slide background | Latin |
| `layouts/portfolio-contact` | Contact slide | the four shapes in a row and the label and address under each | `writer-34_creative_portfolio` | Shape, Slide background | Latin |

How the layouts slides carry their cases:

- Each slide keeps every shape of its fixture slide, the fixture's heading included (the deck title
  names the layout, not the heading), on the fixture slide's effective background.
- The masters' decoration shapes (writer-31's header bar and footer, writer-34's bottom stripe) are
  not lifted: they belong to those decks' masters, and the deck's master is drawn instead.
- `layouts/pitch-cover` holds writer-30 slides 1 and 5 on their shared dark background, slide 5's
  line being the box whose Latin word broke; writer-sample's white cover is `layouts/pitch-cover-2`.
- `layouts/pitch-columns` and `-2` are writer-30 slides 2 and 3: two blocks of 787 px wide frames
  fit neither side by side nor stacked in one content area.
- `layouts/portfolio-about` is writer-34 slide 2, whose paragraph broke inside a word.
- `layouts/report-summary` and `layouts/portfolio-about` differ from their fixtures in the paragraph
  whose Latin word broke: the deck's default text style keeps the word whole (see
  `text/latin-break` and `variants/no-default-text-style`).
- `section-results/layouts.tsv` records each slide's comparison with its fixture slide.

### drawing: Diagrams and content parts

| Slide | Title | Look at | Absorbs | Components | Scripts |
| --- | --- | --- | --- | --- | --- |
| `drawing/diagram-cache` | Diagram drawn from its drawing | the SmartArt PowerPoint laid out and saved, drawn from its dsp:drawing, and nothing drawn above it where the p14:contentPart sits | new coverage | Diagram (DataModelRoot, DiagramDefinition, StyleDefinition, ColorTransform, DspDrawing), AlternateContent with a p14 content part and a Picture fallback | Latin |

- `drawing/diagram-cache` holds the ink content part of content-parts slide 1 without its ActiveX
  control (`deck/media/drawing-ink1.xml`, written as `/ppt/ink/ink1.xml` with the InkML content
  type) and a process SmartArt whose four parts and `dsp:drawing` are the ones PowerPoint saved
  (`testing/powerpoint-probes/diagram-cache`), so the cache both renders draw is PowerPoint's own
  layout.
- `section-results/drawing.tsv` records its comparison with the fixture slide.

## New coverage

- `text/scripts`: one sentence in Latin, Korean, Simplified Chinese, Traditional Chinese and
  Japanese at 12, 18 and 28 pt, so each CJK script is measured beside Latin on one slide (the CJK
  equality principle names all four; the old cases carried Hant only in `underlines` and `vertical-text`).
- `drawing/diagram-cache`: a SmartArt drawn from the `dsp:drawing` PowerPoint saved for it, and the
  `p14:contentPart` of `content-parts.pptx` without its ActiveX control, so PowerPoint renders them.
- `extended-charts/*`: the eight extended chart types written as `ExtendedChart` components; the
  PowerPoint cases ran on the corpus decks, and the TSX path that writes them had no rendered check.
- `testing/coverage/no-instance.json` adds nothing: its rows are the schema rows no schema-valid
  presentation can hold (InkML brush enumerations, revision command namespaces, the roaming part,
  types no element has), so no slide can exercise them.

A SmartArt written with the `SmartArt` component (data only, no drawing) is not added: PowerPoint
lays it out from the data and TypeSlides draws a diagram from its drawing, so the slide would
compare a laid-out diagram against an empty frame. It becomes a slide when the build writes the
drawing.
