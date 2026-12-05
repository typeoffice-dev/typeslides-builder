# SmartArt definition probe

Asks whether PowerPoint for macOS draws a SmartArt from its built-in definitions when the
package's layout, quick style and colors parts name a built-in `uniqueId` and carry nothing else.

```bash
python3 make_probe.py <base.pptx> <out-dir>
```

`base.pptx` is any deck with one slide (`ppt/slides/slide1.xml`). The script writes
`smartart-default.pptx`, `smartart-process1.pptx` and `smartart-cycle2.pptx`, each with a
three-item diagram whose definitions name the built-in layout (`default`, `process1`, `cycle2`)
and hold only what the schema requires. Open each with `../open/run.sh`, and save it as PDF into
PowerPoint's container (`~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/`) to see the
drawing.

Result: all three draw as the same row of blocks. PowerPoint lays a diagram out from the
definitions in the package, not from the built-in ones the `uniqueId` names, so a deck writes
complete definitions. TypeSlides's own are in `crates/typeslides-registry/src/smartart.rs`,
and the `plan` slide of `testing/decks/quarterly` shows them drawn by PowerPoint.
