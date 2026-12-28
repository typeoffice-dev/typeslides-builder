# Feature deck against PowerPoint: findings

What the VRT's PowerPoint mode found on `feature-deck.pptx` and its two variant decks, slide by
slide, against the old cases that carried the same content (`MIGRATION.tsv`, `section-results/`).
Each slide's tolerance in `testing/vrt/powerpoint-slides.tsv` is the count measured here.

## Method

- References: PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2, `pdftocairo` 26.08.0,
  rendered by `testing/reference render`, one session per deck. Another session renders every slide
  byte for byte the same (noise 0, `testing/vrt/powerpoint/noise.tsv`), except 29 slides of
  `charts` and `chart-axes`: PowerPoint sets the titles and the lines of a chart a fraction of a
  pixel apart from one session to the next, in up to 3804 pixels of a slide, 45 of them strong.
  Every tolerance lies above its slide's noise.
- Each deck slide's differing and strong counts are split into the title and look-at band (above
  1.5 in on layout `check`, above 0.53 in on `check-tall`) and the content area below it. A slide
  lifted from a fixture moves by whole pixels, so its content-area counts are compared with the old
  case's counts for the fixture slides it carries, summed where it carries more than one.
- A slide is examined when its content area differs in more than 1.25 times the old pixels plus
  1500, or more than 1.25 times the old strong pixels plus 300, when strong pixels in clusters of
  60 or more grow by more than 150 over the old slides', or when it is new coverage.

## Outcome

| Outcome | Slides |
| --- | --- |
| Content area within the rule above of its old case | 200 of the feature deck's 203, and both variant slides |
| New coverage, examined | `text/scripts`, `drawing/diagram-cache` |
| Over the rule, examined | `masters/dark-master` (layout `Dark Check` has no band, so its title counts as content; the pixels are glyph edges, 19 strong) |
| Strong clusters grown, examined | `drawing/diagram-cache` |

Slides whose strong count moved by tens to a few hundred pixels either way (for example
`text/underlines-latin` 272 against 24, `text/autonumber-schemes` 53 against 1225) differ in glyph
edges. On the slides whose strong count grew most (`text/underlines-latin`,
`text/autonumber-schemes`, `text/line-spacing-points`, `text/right-margin`, `text/synthetic-bold`,
`tables/styles`, `tables/styles-2`, `layouts/education-facts`, `layouts/education-quiz`), the ink
centroid of every strong-pixel cluster agrees with PowerPoint's within 0.25 px (median 0.03 to
0.14 px per slide); the strong pixels fall on stems anti-aliased at another sub-pixel phase after
the move.

## Findings

### F1. Kerning follows the face (renderer, fixed)

`text/scripts`, the ja-JP line 「文字を並べて置きます」 in Noto Sans CJK KR at 12, 18 and 28 pt,
with `kern="1200"` from the deck's text styles. PowerPoint's PDF places every glyph one em apart
(28 pt: 668.2, 696.2, 724.2 for べ, て, 置), although the face's `GPOS` `kern` feature holds -40 units
per 1000 for べ followed by て. PowerPoint kerns a run at or above the size `kern` names with the
face's TrueType `kern` table whenever the face has one, and with the `GPOS` `kern` feature only in a
face that is not East Asian; the run's language changes nothing
(`testing/powerpoint-probes/text-metrics`, `Kerning`). Noto Sans CJK KR has no `kern` table and
carries CJK code pages, so its kana and its Latin letters stand unkerned. The renderer shapes by
that rule (`FontFace::kerns`, `crates/typecore-font/src/opentype/face.rs`), and the probe's
glyph origins in Calibri, Arial, Verdana, Malgun Gothic, Meiryo, Yu Gothic, Noto Sans and both Noto
CJK faces stand within 0.24 pt of PowerPoint's, each glyph's step within 0.12 pt
(`crates/typeslides-text/tests/text_metrics_probe`).

### F2. Lines set in two faces stand at the share of both (renderer, fixed)

`text/scripts`, single-spaced lines in runs naming Calibri and Noto Sans CJK KR. PowerPoint draws
each baseline on the whole point below the block's top nearest to where the line boxes put it, and
its PDF states the position on a grid of 0.24 pt from the page's foot; the 12 pt column's steps of
13.92, 15.12 and 13.92 pt are whole-point steps of 14, 15 and 14 seen through that grid. The lines
from the Korean one on stand at the share a line takes from its faces: the faces its glyphs are
drawn in and the Latin face of the mark that ends it, each splitting its single line by its
ascent and descent, the line taking the largest part above and the largest part below
(`testing/powerpoint-probes/text-metrics`, `Mixed faces`; Calibri with Noto Sans CJK KR 0.94146).
The renderer sets every line by that rule (`line_ascender_ratio`,
`crates/typecore-font/src/line_metrics.rs`, over the faces `segment_ascender_ratio` collects in
`crates/typecore-text/src/text_block/mod.rs`), and every whole-point-size baseline of the probe
stands within 0.12 pt of PowerPoint's (`crates/typeslides-text/tests/text_metrics_probe`).

### F3. Node text of a SmartArt PowerPoint saved (renderer, fixed)

`drawing/diagram-cache` (new PowerPoint coverage): a process SmartArt of three nodes, the second
with two sub-items, whose data model, definitions and `dsp:drawing` are the ones PowerPoint
16.113.4 saved for it (`testing/powerpoint-probes/diagram-cache`), so both renders draw the same
cached layout. The nodes set their text at 49 pt (sub-items 38 pt) with `lnSpc` 90 %, `spcAft` 35 %
and `spcFirstLastPara="0"`; 「Plan」 and 「Ship」 are held at the middle, 「Build」 with 「Draft」 and
「Review」 at the top.

A body held at the middle or the foot sets its lines by the rule `testing/powerpoint-probes/anchored-spacing`
measured in text boxes (504 baselines, each within the PDF's grid): its first line is the same box
a body held at the top sets, and its block ends at the last line's single descent (with
`spcFirstLastPara`, at the last line's box and its space after).

A SmartArt's node text sets each line by its face's own line, where a text box sets it at 1.2 of
the size (`testing/powerpoint-probes/smartart-lines`: 1652 baselines in fourteen faces): the
larger of the face's single-line extent and its `hhea` line, the single-line descent below the
baseline, or in an East Asian face 1.3 times the extent; its spacing percents are taken of that
line. Calibri's line is 1.2207 of the size, so the node text stands lower than the same body in a
text box, by whole points that grow down the node (`testing/powerpoint-probes/smartart-text`). The
renderer sets a diagram's text by that line (`BodyProperties::face_lines`), and the slide's
remaining strong pixels are the nodes' and arrows' edges and the title band.

### F4. Chart titles and tick labels take the room their face gives (renderer, fixed)

`charts/stacked-column` to `charts/label-parts` and `chart-axes/gridlines-titled-column` (the
SlideGlance 1 writer charts) draw their axis titles in 18 pt Arial with the axes deleted. PowerPoint
sizes a title's box by the larger of the face's single-line extent and its `hhea` line with its
gap (Arial's 1.15 em), plus 1.5 pt above and below, stands the plot 11 pt in from every edge of the
frame, and puts the plot's top and foot by the tick labels' single-line extent and ascent
(TypeCORE's `testing/powerpoint-probes/chart-plot-area`, every rule within 0.05 px over nine faces). The
renderer lays charts out by those rules (`crates/typeslides-render/src/chart/layout`), and the
writer chart's plot and title boxes stand where the probe read PowerPoint's
(`crates/typeslides-render/src/chart/layout/tests/probe.rs`). Under the deck's theme the value
gridlines are 0.75 pt wide (the writer theme's are 0.5 pt), so a plot misplaced by a fraction of a
pixel moves whole rows of strong pixels.

Where a bar's foot meets the plot's foot, a bar whose fill is a gradient or which carries an
effect differs from the reference by a row of strong pixels. PowerPoint draws the gradient
(`chart-effects/gradients-2`) and the effect pictures (the inner shadow of
`chart-effects/series-column`, the soft edges of `chart-effects/soft-edge-column`) clipped to the
plot area, and its PDF writes that clip rounded down to 0.24 pt: at 605.12 px where the plot's
foot, and the solid bar fills, stand at 605.33 (TypeCORE's `testing/powerpoint-probes/chart-plot-area`,
`effect-charts`). The renderer ends them at the plot's foot itself. No series of these slides states an
outline. The same PDF draws the axis lines and tick marks after the bars and the gridlines
before them, and the renderer draws them in that order.

## Observations settled

- SlideGlance 1 writer chart axes without `c:delete`: PowerPoint draws no tick labels and no axis
  lines on them either (`charts/stacked-column`, rendered side by side); ours agrees, and the
  legend overlapping the 「Quarter」 axis title is drawn the same in both.
- The outer shadow on the green data point of `chart-effects/scope-column` (`outerShdw`
  `dist="127000" dir="2700000"`) is not visible in PowerPoint's render either: the orange column
  drawn after it covers its offset to the right, and no pixel below the axis under it is darker
  than 250 in either render.
