# Layout text probe

Reads from the movie PowerPoint for macOS exports what a layout and a master that animate a body
placeholder paragraph by paragraph play on a slide: how many click steps the slide has, and with which
of them each of its paragraphs appears. `docs/design/playback.md` 「레이아웃과 마스터의 타이밍」 states the
rules the playback takes from it.

The placeholder of a layout holds five paragraphs, one a level, and its effects name them. Each layout
has a slide of three paragraphs of the first level (`-flat`) and one of six paragraphs of the levels 1,
2, 2, 1, 3, 1 (`-nested`). Every paragraph is one line of a known height, so the mean colour of its
band tells whether it shows. Nothing is recorded: the export shares the time a slide has left evenly
among its click steps, so the times count the steps too.

```bash
python3 -I make_deck.py <work-dir>/layout-text.pptx layouts
../playback/run.sh <work-dir>/layout-text.pptx <work-dir>/layout-text.mp4
python3 -I ../time-dials/read.py <work-dir>/layout-text.mp4 <work-dir>/layout-text.json
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`make_deck.py` writes the deck `layouts`, `builds` or `master` and, beside it, the JSON file
`read.py` takes. `read_presses.py` reads the build a press of a key brings in a show recorded by
`../slideshow/record.py`.

## Results

PowerPoint 16.114 (build 16.114.26101123), movie export, 6000 ms a slide.

The paragraphs of the slides `-nested`, by the step they appear with:

| Layout | Its five effects | Its build | Steps |
| --- | --- | --- | --- |
| `first-level` | a click, then with it | `p`, a template a level of the same types | 1 to 3; 4 and 5; 6 |
| `second-level` | two clicks, then with the second | the same | 1; 2; 3; 4 and 5; 6 |
| `all-levels` | five clicks | the same | one a paragraph |
| `templates-differ` | five clicks | templates of a click, then four with it, delayed by 300 a level | 1 to 3, the second and third 300 later; 4, and 5 600 later; 6 |
| `no-templates` | five clicks | `p` without templates | 1 to 3; 4 and 5; 6 |
| `no-build` | five clicks | none | five steps, the whole text with the first |
| `whole` | one on the placeholder | not by paragraph | one step, the whole text |

- A build by paragraph (`p:bldP` with `build="p"`) is made anew for the paragraphs of the slide, whatever
  the layout's own five effects are: each paragraph plays the effect, the node type and the delay its
  level's template states (`p:tmpl`, whose `lvl` counts from 1). A paragraph of a level without a
  template appears with the one above it (`two-paragraphs`).
- Without templates each paragraph of the first level is a click step, and the deeper ones appear with it.
- Without a build the layout's effects stay as they are, and each plays on the whole placeholder.
- An emphasis acts paragraph by paragraph as an entrance does (`colour`).
- An effect of the layout on its title keeps its place before the body's steps (`with-title`).
- The slide's own effects play after the layout's, as steps of their own (`own-beside-layout`).
- With `showMasterPhAnim="0"` nothing of the layout plays and the text stands from the start
  (`placeholders-off`).
- The build of a master plays as a layout's does (`master`).
- An effect on an empty placeholder that states `nodePh="1"`, as PowerPoint writes one added to it, is no
  step (`empty-marked`); without the mark it stays one (`empty-plain`).
