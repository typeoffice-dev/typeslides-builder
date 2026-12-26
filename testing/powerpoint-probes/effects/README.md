# Animation effect probe

Measures the time nodes PowerPoint for macOS writes for its preset effects, which the library's
`Animate` and effect components write in turn.

```bash
osascript measure.applescript <in.pptx> <out.pptx>
python3 -I extract.py <out.pptx>
```

`measure.applescript` adds effects through PowerPoint's own `add effect` command: fly in and wipe
from each side, appear, fade with and after the previous effect, a one-second fade, zoom, split,
float in and an exit fade. It needs a deck of five slides whose slides 3 and 4 hold three shapes
(the quarterly deck has that shape), and both paths inside PowerPoint's container
(`~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/`), which need no file-access grant.
`extract.py` prints each slide's timing with shape IDs written as the shape's place in its tree
(`#1`, `#2`, ...), so decks compare as text.

`exits.applescript <in.pptx> <out.pptx> <name of in> <name of out>` gives each shape of the deck of
`testing/vrt/playback/make_deck.py --exits` an exit of PowerPoint's own; the saved deck is the VRT case
`playback-exits`, with the name of the person who saved it taken out (`../binary-ppt/clean.py`).

What the measurement settled:

- A click starts a group (`delay="indefinite"`); inside it, each start time is a group, and an
  effect after the previous one starts a new group at the end of the last. An effect with the
  previous one joins the last group.
- Time nodes are numbered in document order from the root.
- An exit that moves, sizes or squeezes its shape starts from the shape as it stands: its values
  name `ppt_x`, `ppt_y`, `ppt_w` and `ppt_h` without `#` (`ppt_x` to `0-ppt_w/2` for a fly out to the
  left), in the values of a `p:tavLst` or in brackets in `from`, `to` and `by`. Of the thirty-five
  exits, peek out alone moves by names with `#`, and bounce out has one value that mixes both
  (`ppt_x` to `#ppt_x+0.25`).
- The build list holds a shape that has text (`p:bldP`, with `animBg="1"` when it has a fill)
  and a graphic frame (`p:bldGraphic` built as one); a shape without text, a picture and a group
  are not listed and their effects take no `grpId`. The list runs in shape tree order.

`expected-motion.xml` is PowerPoint's own save of the `motion` slide of
`testing/decks/quarterly`, which uses every effect, start and direction the library writes. The
deck test requires TypeSlides's timing for that slide to equal it. To refresh it after a library
change, export the deck with `typeslides export`, save it through PowerPoint into its container, and
write the slide's line of `extract.py` output to the file.
