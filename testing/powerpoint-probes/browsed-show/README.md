# The browsed show

What PowerPoint's window for a show browsed by an individual (`p:showPr` with `p:browse`) is, what it
does with the inputs of a show and how it fits the slide.

```bash
bash testing/powerpoint-probes/browsed-show/run.sh <out-dir>
```

`make_deck.py` writes three slides, each of a flat colour with a white square in every corner, the box
of the first one appearing on a click. `run.sh` writes the deck into PowerPoint's container, holds the
PowerPoint lock, and `read_show.py` starts the show with the settings the deck states, posts keys,
presses and the menu press, gives the window other sizes and goes past the end. `windows.swift` reads
the windows and their accessibility trees and presses nothing. Every reading goes into
`<out-dir>/browsed.json` with a picture of the window beside it.

## Results

PowerPoint 16.114, a window of 1600 x 900 points:

- The show runs in a window of its own titled 「PowerPoint 슬라이드 쇼 - [name]」, the slide fitted into it
  under the title bar.
- The right arrow plays the next step, a press moves on, and the left arrow goes back, as in a show over
  the whole display.
