# Timing-tree probe

Measures what PowerPoint 16.114 for macOS writes and keeps for the parts of a timing tree past the
effects themselves: after effects, repeats, end conditions, the shapes of tree it opens, and chart
builds.

```bash
python3 -I make_probe.py <container>/base.pptx
osascript measure.applescript <container>/base.pptx <container>/animated.pptx
osascript charts.applescript <container>/base.pptx <container>/charts.pptx
python3 -I ../effects/extract.py <container>/animated.pptx
python3 -I make_probe.py --shapes <container>/shapes
../open/run.sh <container>/shapes/shape-<name>.pptx
```

`<container>` is a folder inside PowerPoint's container
(`~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>`). Run the
AppleScripts under `/tmp/typeoffice-powerpoint.lock`; the open probe takes the lock itself.

## What PowerPoint writes

`measure.applescript` adds effects with PowerPoint's own `add effect` and sets their timing:

- 「애니메이션 후 숨기기」 (after effect hide) is a `p:subTnLst` of the effect holding a `p:set` of
  `style.visibility` to `hidden`, its time node `dur="1" fill="hold" display="0"
  masterRel="sameClick" afterEffect="1"`, starting at the effect's end (`evt="end"`, `p:tn` the
  effect's id).
- 「어둡게」 (after effect dim) is a `p:animClr` of `ppt_c` in the same place with
  `masterRel="nextClick"` and no start condition.
- A repeat count of 3 is `repeatCount="3000"` and a repeat duration of 2.5 s `repeatDur="2500"`,
  both on the effect's `p:par`, not on its behaviours.
- 「되감기」 (rewind) is `fill="remove"` on the effect's `p:par`.

`charts.applescript` asks for chart builds through `animation settings`; PowerPoint 16.114 refuses
`chart unit effect` on every chart (`add effect ... level chart by series` too), so the chart build
decks of `testing/vrt/cases/playback-graphics` are written by hand to the schema
(`a:bldChart`, `p:graphicEl`/`a:chart`) and their movie confirms PowerPoint plays them.

## What PowerPoint keeps

`--shapes` writes one deck per timing-tree shape. Each was opened with the open probe and the deck
PowerPoint then held was saved and read back:

| Deck | Click holds | PowerPoint 16.114 |
| --- | --- | --- |
| `shape-control` | a start group holding an effect | keeps the timing |
| `shape-effect-in-click` | an effect straight in the click | keeps the timing |
| `shape-effect-without-preset` | an effect `p:par` stating no preset | keeps the timing |
| `shape-excl-beside-main` | a normal click; a `p:excl` beside the main sequence | keeps the timing |
| `shape-par-holds-effect` | a `p:par` holding the effect inside the group | asks to repair the deck (the prompt was seen; the repaired copy was not read back) |
| `shape-par-in-effect` | a `p:par` alone inside the effect | repairs the deck and drops `p:timing` |
| `shape-seq-in-effect` | a `p:seq` alone inside the effect | repairs the deck and drops `p:timing` |
| `shape-excl-in-effect` | a `p:excl` alone inside the effect | repairs the deck and drops `p:timing` |
| `shape-excl-holds-effect` | a `p:excl` holding the effect | repairs the deck and drops `p:timing` |

Each that is repaired has a node in an effect's place, the fifth level from the root, that is no behaviour and has
none among its children, which [MS-OI29500] 2.1.1181 c rules out. An effect holding a behaviour and a `p:seq` opens
as written (`../time-dials`, `waits.py`).

`p:endSync` and `p:endCondLst` on an effect's `p:par`, and `p:endCondLst` and `tmFilter` on a
behaviour, are kept. `typeslides_model::timing::repaired_by_powerpoint` states the rule; the deck
writer refuses such a timing and the playback reports it.

## What PowerPoint plays

Movies PowerPoint 16.114 exported (`../playback/run.sh`) of decks `testing/vrt/playback/make_deck.py`
writes, read still by still:

- Chart builds: the decks of `testing/vrt/cases/playback-graphics` show what each kind builds
  (`docs/design/playback.md`, 「차트와 다이어그램의 빌드」). Two kinds show nothing more after their first
  step and are left out of that case, since the reference tool needs a still state between two
  clicks: an area chart built by category keeps its areas drawn from the slide's start and
  shows its axes at the background step; a surface chart built by series shows the whole
  surface at the first series' step.
- SmartArt builds: PowerPoint keeps `p:graphicEl`/`a:dgm` builds when it saves a deck
  (`bldDgm` `one` and `lvlAtOnce`, `a:dgm@id` the data model's node), but its movie export
  draws the whole diagram at rest from the slide's start, with no element hidden or
  animated, for a TypeSlides-authored list and for a native `orgChart1` diagram alike. A fade
  of the whole graphic frame plays. `make_deck.py --diagrams <export of
  playback/diagrams/deck.tsx>` writes the deck.
- Three more builds were read from the same movies and left out of the case for the same reason
  (the reference tool miscounts their still states): a column chart whose background is not
  built shows its axes, gridlines and legend from the slide's start; a line chart built by series
  element shows the first point's marker alone and each later point with the segment into it; a
  pie of pie built by category shows its "other" slice with the background; an area chart built by
  series shows each series' area at its step (the encoder's refresh of its large areas kept the
  frames moving by 3 to 5 levels for a second after each step); a scatter chart built by series
  element shows each marker with the segment into it, as a line chart does (its movie's frames
  kept moving by 4 levels for seconds on one export and not on another).
- Extended charts (`cx:chart`): a `p:graphicEl`/`a:chart` target on an extended chart's frame
  makes PowerPoint 16.114 ask to repair the deck, with or without a `p:bldGraphic`/`a:bldChart`
  build list (`make_deck.py --chartex` over the `testing/corpus/decks/first-product` extended
  chart decks); an effect on the whole frame opens and plays. The form PowerPoint writes for an
  extended chart built by series or category is not known; the render keys an extended chart's
  points as a chart's (`RenderOptions::graphic_parts`), so a build in that form plays once it is.
