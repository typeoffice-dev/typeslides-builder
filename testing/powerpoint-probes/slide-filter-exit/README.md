# Slide filter exit probe

Reads which way PowerPoint for macOS moves a shape leaving through the `slide` effect filter
(`p:animEffect transition="out" filter="slide(...)"`) and what its edges show, which the playback
draws as `docs/design/playback.md` 「효과 필터」 states.

```bash
python3 -I make_deck.py <work-dir>/sfx.pptx
../playback/run.sh <work-dir>/sfx.pptx <work-dir>/sfx.mp4
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
Each slide lasts 3.5 s and its effect runs from 0.5 s to 2.5 s into it.

## Results

PowerPoint 16.114 (build 16.114.26101123), movie export.

- A shape leaving by `slide(fromBottom)` sinks back down out of its box, the feathered band at
  the box's bottom edge; by `slide(fromLeft)` it moves back out to the left through a band at the
  box's left edge. Leaving goes out the side the same filter enters from.
- The exit at 1.0, 1.5 and 2.0 s into the effect against the entrance at 2.0, 1.5 and 1.0 s:
  19048, 12892 and 5139 pixels differ by more than 5 levels (5341, 2835 and 1297 by more than 64)
  of 2073600, the edges a frame apart: the exit is the entrance run backwards.
