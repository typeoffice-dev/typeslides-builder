# Unstated line width probe

Settles the width PowerPoint draws a line at when its `a:ln` states no `w`.

```bash
./run.sh [<copy-dir>]
```

`make_deck.py` writes `lines.pptx` over the masters of `testing/fixtures/writer/05_charts.pptx` as
commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`../probe_deck.py`): one slide per case,
an unfilled rectangle, a straight connector or a 96 pt `H` in a text box whose run carries an
outline, each stroked solid black with no `w`, `w="0"`, `w="9525"` or `w="12700"`. `run.sh` has
PowerPoint save the deck as PDF under the PowerPoint lock, and `read.py` (PyMuPDF) writes
`readings.json`: the widths of the black paths each page strokes and of the words it strokes, in
points of the page.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2.

| Case | no `w` | `w="0"` | `w="9525"` | `w="12700"` |
| --- | --- | --- | --- | --- |
| rectangle | 0.75 pt | not stroked | 0.75 pt | 1 pt |
| connector | 0.75 pt | not stroked | 0.75 pt | 1 pt |
| words' outline | 1 pt | 1 pt | 1 pt | 1 pt |

- A shape's or a connector's line that states no width is drawn at 0.75 pt (the PDF sets
  `9525 w` in the shape's EMU space), the width the format pane shows for it.
- A line of width 0 is not stroked in the PDF. A picture, and the window, show it one pixel wide
  (`../text-outline-width`).
- The words' outline is a whole number of points in the PDF, at least one, so all four cases are 1 pt;
  `../text-outline-width` reads its width from pictures.
