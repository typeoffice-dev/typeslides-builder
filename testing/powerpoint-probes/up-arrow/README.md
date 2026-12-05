# upArrow probe

Settles the path of the `upArrow` preset, which ECMA-376's `presetShapeDefinitions.xml` leaves out
(TypeCORE's `testing/schemas/README.md`, 「Errata」), against the vertices PowerPoint for macOS draws.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`run.sh` takes the PowerPoint lock itself and closes the deck on every way out
(`../lib/powerpoint.sh`).

`make_decks.py` (python-pptx and lxml) writes `up-arrow.pptx`, one shape per slide, filled
`4472C4` with no outline, no text and no shape style:

| Case | Frame (pt) | `adj1` | `adj2` |
| --- | --- | --- | --- |
| `default` | 144 × 216 | default | default |
| `adj-25000-75000` | 144 × 216 | 25000 | 75000 |
| `adj-100000-100000` | 144 × 216 | 100000 | 100000 |
| `adj1-0` | 144 × 216 | 0 | 50000 |
| `wide-default` | 432 × 72 | default | default |
| `wide-adj2-150000` | 432 × 72 | 50000 | 150000 |
| `tall-adj2-300000` | 72 × 396 | 50000 | 300000 |
| `tall-adj2-700000` | 72 × 396 | 50000 | 700000 |
| `odd-frame` | 1234567 × 2345678 EMU at (1000001, 600007) | 33333 | 66667 |
| `control-downArrow` | 144 × 216 | default | default |
| `control-upDownArrow` | 144 × 216 | default | default |

A shape that states one adjust value states both: PowerPoint asks to repair a deck whose `upArrow`
or `downArrow` holds an `a:avLst` with `adj1` alone or `adj2` alone, and opens the same shape with
both (single-shape decks through `../open`; a `roundRect` with its one `adj` opened as well).

`save_pdf.applescript` opens the deck, finds it by name, saves it as PDF, waits until the PDF's
size holds for two seconds (PowerPoint writes it after the save command returns) and closes the
deck. `read_pdf.py` inflates each page, follows `q`, `Q`, `cm` and the fill colour, and writes the
vertices of the path filled `4472C4` to `readings.json`, in EMU from the slide's top-left corner,
with the operands as PowerPoint wrote them.

## Results

PowerPoint 16.113.4 (build 16.113.26100421) for Mac; the session took 7 s.

- The controls are drawn in the vertex order the standard writes for `downArrow` and
  `upDownArrow`, so the PDF keeps a preset's own order.
- Every `upArrow` is one closed path of seven vertices: `(l, y2)`, `(hc, t)`, `(r, y2)`, `(x2, y2)`,
  `(x2, b)`, `(x1, b)`, `(x1, y2)`, the order of the erratum's path.
- The head is `ss · a2 / 100000` tall with `a2` pinned to `100000 · h / ss`: the wide frame with
  `adj2` 150000 draws a 72 pt head (the frame's height), the tall frame with `adj2` 300000 a 216 pt
  head and with 700000 a 396 pt head. The duplicated `upDownArrow` entry's `50000 · h / ss` would
  pin them at 36, 198 and 198 pt.
- Against the erratum's formulas evaluated exactly, the largest difference is 0.0007 pt (8.9 EMU,
  the tall frame); the default, wide and 144 × 216 cases are exact. PowerPoint writes up to seven
  significant digits.

The test `the_up_arrow_lands_on_the_vertices_powerpoint_drew` in
`crates/typeslides-model/tests/geometry.rs` pins these vertices to 0.001 pt. The text rectangle
and the connection sites draw nothing in the PDF and are not measured here.
