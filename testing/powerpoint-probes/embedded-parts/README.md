# Effects on parts of embedded charts and legacy diagrams

Shows what PowerPoint for macOS plays of effects aimed at a part of an embedded chart object
(`p:oleChartEl`) and of a legacy diagram (`p:subSp`), which `docs/design/playback.md` 「차트와
다이어그램의 빌드」 and its coverage table state.

```bash
python3 -I make_decks.py <work-dir>
../frame-uris/open_one.sh <work-dir>/ole-chart.pptx <work-dir>
../playback/run.sh <work-dir>/ole-chart.pptx <work-dir>/ole-chart.mp4
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`ole-chart.pptx` fades in the Microsoft Graph object of a corpus deck, whole on its first slide and
part by part on the others, built by series, by category, by the points of a series and by the points
of a category; `ole-chart-list.pptx` holds the same with the build list `p:bldOleChart`.
`legacy-diagram.pptx` and `legacy-diagram-part.pptx` fade in a cycle diagram drawn as a VML group,
whole and node by node. Each effect is a click step of its own, which the export spreads over the
slide.

## Results

PowerPoint 16.114 (build 16.114.26101123).

- Every deck opens without a prompt.
- An effect on a part of the chart plays on the whole object. The first one fades it in as the effect
  on the whole object does; each one after it takes the object away and fades it in again, once for
  every part. The build list changes nothing.
- The VML drawing of the object in these decks stands at its own place beside the frame's picture, so
  a movie shows the chart twice; only the frame's fades.
- PowerPoint makes no movie of the decks with a legacy diagram: the export neither writes a frame nor
  ends.
- In its slide show, a recording of the screen, an effect on a legacy diagram fades the diagram in on its
  click. With effects on the nodes instead, the diagram stands from the slide's start and nothing plays,
  not on the node PowerPoint draws either.
