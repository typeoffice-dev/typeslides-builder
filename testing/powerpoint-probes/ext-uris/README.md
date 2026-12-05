# Extension URIs probe

Asks whether PowerPoint reads each extension element the `unprobed-rows` decks and TypeCORE's `undrawn-parts` decks
write, under the extension URI those decks give it.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir> [<deck>...]
```

`make_decks.py` writes two decks per element (and `tracking-chart`, a chart and no presentation
extension) over the masters of `writer/05_charts.pptx` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it: the element under its URI (`<case>-named`) and
under `{5347A0E1-0000-4000-8000-00000000C0DE}`, a URI no schema names (`<case>-control`). `run.sh`
has PowerPoint open each deck and save a copy, one deck per hold of the PowerPoint lock, and
`read.py` writes `readings.json`: whether the saved slide still holds the element and under which
URI.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, 2026-11-16.

PowerPoint keeps an element under an invented URI as written, adding `xmlns=""` to it. An element
it reads it writes again in its own form.

| Element | URI | Saved under its URI | Saved under the invented URI |
| --- | --- | --- | --- |
| `ask:lineSketchStyleProps` (freehand, a stored triangle) | `{C807C97D-BFC1-408E-A445-0C87EB9F89A2}` | gone: the shape's geometry became the stored triangle | kept as written |
| `p232:phTypeExt` (cameo) | `{56F484CC-4922-43CF-B6FB-B326C6A72FC8}` | written again without `xmlns=""` | kept as written |
| `alf:liveFeedProps` | `{51228E76-BA90-4043-B771-695A4F85340A}` | kept as written | kept as written |
| `aif:imageFormula` | `{53484399-7A02-498B-ADA4-41CD10E50FAC}` | kept as written | kept as written |
| `a14:isCanvas` (in a locked canvas) | `{42C33886-CC25-47F2-ACA8-312CCD89CECE}` | kept as written | kept as written |
| `p15:chartTrackingRefBased` (in the presentation) | `{FD5EFAAD-0ECE-453E-9831-46B23BE46B34}` | kept as written | kept as written |

So PowerPoint reads the sketch style and the placeholder type extension under these URIs. For the
live feed, the image formula, the canvas flag and the chart tracking flag its save does not tell
their URI from an unknown one; a deck holding a chart and no presentation extension
(`tracking-chart`) was saved with `p15:sldGuideLst` alone, so PowerPoint does not write the
tracking flag of its own accord either.
