# Ink brush probe

Settles which InkML brush properties and channels PowerPoint for Mac opens and how it draws them
(`docs/design/viewer.md` 「잉크 기능과 PowerPoint 왕복」, `typeslides-render`'s `ink.rs`,
`typecore_model::ink::write_inkml`).

```bash
./run.sh <job-dir> <out-dir> pressure tips fit fit2 tipaxes tipaxes-hl tipaxes-t tipaxes-f raster alpha tilt pen-hl hl-pen pen-t t-pen
```

`brushes.py` writes one deck per name over the ink keep probe's deck: its first slide's content
part holds traces exercising one property, beside a blue rectangle (`4472C4`). `brush_run.py`
opens each deck once, only while PowerPoint has no presentation open, and stops at a deck that ends
PowerPoint; it saves the deck as PDF, the part's own picture (`save as picture` of the last shape,
about 345 dpi, with its alpha) and a copy PowerPoint writes.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2.

- `pencil`, `full-pencil`: a pencil trace without an `F` channel ends PowerPoint as it opens the
  deck, with or without `anchorX`, `anchorY` and `scaleFactor`. PowerPoint's own pencil (Draw tab,
  「추가」 › 「연필」, one stroke drawn and saved; `drawpen.py`) is a brush of `width` 0.05 cm,
  `height` 0.3 cm and `inkEffects` `pencil` alone, no `color` for black, its trace carrying `F`, and
  its part requires `p14 aink`. TypeSlides's keep of each of the nine effects in that form
  (`keep_ink <deck> <out> 0 <effect>`) opens: the pencil draws speckled at 0.279 of a plain stroke's
  alpha; galaxy, rainbow, gold, silver, lava, ocean, rosegold and bronze draw as plain strokes in
  the brush's colour, and a copy PowerPoint writes drops their `inkEffects` (the pencil's stays). `wchan`: a trace format with a `W` channel never
  opens (the open times out, no presentation, no dialog). Neither is opened again by `run.sh`.
- `pressure`: a 1 mm pen draws `0.25 + 1.5 p` times as wide for the `F` channel's fraction `p`
  (1.786, 0.992 and 0.397 mm at 1, 0.5 and 0.125 in the PDF at 384 dpi); with `ignorePressure` it
  draws 1 mm at any `F`.
- `tilt`: `OTx` and `OTy` channels change nothing drawn; a copy PowerPoint writes keeps them.
- `alpha`, `pen-hl`, `hl-pen`, `pen-t`, `t-pen`: a stroke's `transparency` is its own alpha (a pen of
  `transparency` 200 beside an opaque pen: alpha 55 and 255); every stroke of a part holding a
  `rasterOp` `maskPen` stroke draws at alpha 128, before it or after it, opaque pens included.
  The PDF shows the same: the part's first stroke sets an alpha of 0.5 that is never reset.
- `fit`, `fit2`: `fitToCurve` draws a chain of cubic Bezier segments fitted to the points (a curve near the
  points, not the polyline through them, and not through the zigzag's lower vertices); the part's picture
  shows the chain itself. `fit2` holds a noisy sine, an L, a 24-gon circle, a sparse four-point stroke
  and a noisy sawtooth; `typeslides-render`'s `ink/curve.rs` reproduces them (picture overlap 0.915, the
  polyline 0.48).
- `tipaxes`, `tipaxes-hl`, `tipaxes-t`, `tipaxes-f`: lines of ellipse tips 0.1 x 0.5 and 0.5 x 0.1 cm, a
  rectangle tip 0.1 x 0.5 cm and a round 0.3 cm tip, horizontal and vertical (130 px per cm in the picture).
  Alone, both ellipse tips draw 0.5 cm lines with round ends (the larger side), as they do beside a
  transparent pen (`tipaxes-t`); beside a `maskPen` stroke (`tipaxes-hl`) they draw 0.1 and 0.5 cm (the
  width); with an `F` channel at full pressure (`tipaxes-f`) 0.175 and 0.875 cm (1.75 times the width).
  The rectangle tip is 0.1 wide and 0.5 high throughout.
- PowerPoint for Mac 16.114's Draw tab has no ruler and no ink replay button (the tab holds only draw,
  eraser, lasso, add, ink to text, shape and math, and trackpad drawing), so neither is measurable here.
- A copy PowerPoint writes drops the properties at their defaults (`color` `#000000`, `tip`
  `ellipse`, `rasterOp` `copyPen`), keeps `ignorePressure`, `fitToCurve`, `transparency`,
  `tip` `rectangle` and `maskPen`, and adds no fallback picture.
